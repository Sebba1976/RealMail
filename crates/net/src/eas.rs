// SPDX-FileCopyrightText: MailCraft contributors
// SPDX-License-Identifier: MIT OR Apache-2.0
// SPDX-FileCopyrightText: 2026 Sebastiaan Scholtens
//! Exchange ActiveSync over the existing bounded, certificate-checked HTTPS transport.
//! The endpoint is explicitly chosen by the owner. No discovery or redirect sends credentials
//! somewhere else. Passwords and OAuth tokens are borrowed in memory and never logged.

use std::sync::atomic::{AtomicBool, Ordering};

use mailcraft_charset::base64::STANDARD;
use mailcraft_eas::{Cursor, FolderPage, SyncPage};

use crate::http::{Url, form};
use crate::{NetError, https};

/// A credential for this connection only. No serialization and no secret in Debug.
pub enum Credential<'a> {
    /// On-premises Basic authentication over TLS (plain HTTP only for loopback tests).
    Password(&'a str),
    /// An access token explicitly requested for Exchange ActiveSync, not Microsoft Graph.
    MicrosoftOAuth(&'a str),
}

impl std::fmt::Debug for Credential<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Password(_) => "Password { .. }",
            Self::MicrosoftOAuth(_) => "MicrosoftOAuth { .. }",
        })
    }
}

/// The selected server and this installation's stable device identifier. No secrets.
pub struct Settings<'a> {
    pub url: &'a str,
    pub username: &'a str,
    /// Keep the same identifier for this account across restarts; 1–32 ASCII letters/digits.
    pub device_id: &'a str,
    /// An explicitly trusted certificate fingerprint; empty for the system trust store alone.
    pub trusted: &'a str,
}

impl std::fmt::Debug for Settings<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("ActiveSync Settings { .. }")
    }
}

/// A blocking client. Run it on a background thread. A request has the transport's 30-second
/// deadline; cancellation is checked between requests. Transient failures leave the caller's
/// last acknowledged cursor intact for a later run instead of retrying indefinitely.
pub struct Client<'a> {
    settings: Settings<'a>,
    credential: Credential<'a>,
}

impl std::fmt::Debug for Client<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("ActiveSync Client { .. }")
    }
}

fn config(text: &'static str) -> NetError {
    NetError::Config(text.into())
}
fn protocol(error: mailcraft_eas::Error) -> NetError {
    NetError::Config(error.to_string().into())
}

/// Test a chosen endpoint and credential before a connection is made. OAuth tokens are confined
/// to Microsoft's exact Exchange hosts over HTTPS on the standard port. A password never goes
/// to Exchange Online, where Basic authentication is unsupported.
pub fn check(settings: &Settings<'_>, credential: &Credential<'_>) -> Result<(), NetError> {
    let url = Url::parse(settings.url)?;
    if settings.url.len() > 1000 || url.path.contains(['?', '#']) || url.path == "/" {
        return Err(config("Enter an ActiveSync endpoint URL without a query or fragment"));
    }
    if settings.username.is_empty() || settings.username.len() > 254 || settings.username.chars().any(char::is_control) {
        return Err(config("Enter a valid ActiveSync user name"));
    }
    if settings.device_id.is_empty() || settings.device_id.len() > 32 || !settings.device_id.bytes().all(|b| b.is_ascii_alphanumeric()) {
        return Err(config("The ActiveSync device ID must contain 1 to 32 ASCII letters or digits"));
    }
    if mailcraft_model::EwsServer::check_fingerprint(settings.trusted).is_err() {
        return Err(config("The trusted certificate fingerprint is invalid"));
    }
    let secret = match credential {
        Credential::Password(password) => {
            if settings.username.contains(':') {
                return Err(config("An ActiveSync Basic user name cannot contain a colon"));
            }
            if mailcraft_model::is_exchange_online(&url.host) {
                return Err(config("Exchange Online requires Microsoft OAuth / Modern Auth"));
            }
            *password
        }
        Credential::MicrosoftOAuth(token) => {
            if !(url.secure
                && matches!(url.port, 0 | 443)
                && ["outlook.office365.com", "outlook.office.com", "outlook.live.com"].iter().any(|host| url.host.eq_ignore_ascii_case(host))
                && url.path.eq_ignore_ascii_case("/Microsoft-Server-ActiveSync"))
            {
                return Err(config("A Microsoft ActiveSync access token may only be sent to Microsoft's Exchange ActiveSync endpoints"));
            }
            if !token.bytes().all(|b| b.is_ascii_graphic()) {
                return Err(config("The ActiveSync access token is invalid"));
            }
            *token
        }
    };
    if secret.is_empty() || secret.len() > 16 * 1024 || secret.chars().any(char::is_control) {
        return Err(config("An ActiveSync credential is missing or invalid"));
    }
    Ok(())
}

impl<'a> Client<'a> {
    pub fn new(settings: Settings<'a>, credential: Credential<'a>) -> Result<Self, NetError> {
        check(&settings, &credential)?;
        Ok(Self { settings, credential })
    }

    fn request(&self, command: &str, body: &[u8], cancel: &AtomicBool) -> Result<Vec<u8>, NetError> {
        if cancel.load(Ordering::Relaxed) {
            return Err(config("ActiveSync was cancelled"));
        }
        // Recheck at the point a secret leaves the process, including settings from saved files.
        check(&self.settings, &self.credential)?;
        let query = form(&[("Cmd", command), ("User", self.settings.username), ("DeviceId", self.settings.device_id), ("DeviceType", "RealMail")]);
        let address = format!("{}?{query}", self.settings.url);
        let authorization = match self.credential {
            Credential::Password(password) => format!("Basic {}", STANDARD.encode(format!("{}:{password}", self.settings.username).as_bytes())),
            Credential::MicrosoftOAuth(token) => format!("Bearer {token}"),
        };
        let fields = [
            ("Authorization", authorization.as_str()),
            ("MS-ASProtocolVersion", mailcraft_eas::VERSION),
            ("Content-Type", mailcraft_eas::CONTENT_TYPE),
        ];
        let answer = https::send(&https::Request {
            method: "POST",
            url: &address,
            fields: &fields,
            body,
            max_response: mailcraft_eas::wbxml::MAX_BYTES,
            trusted: self.settings.trusted,
        })?;
        match answer.status {
            200 => {
                if !answer.body.is_empty()
                    && !answer
                        .content_type
                        .as_deref()
                        .is_some_and(|kind| kind.split(';').next().is_some_and(|kind| kind.trim().eq_ignore_ascii_case(mailcraft_eas::CONTENT_TYPE)))
                {
                    return Err(config("The server did not return an ActiveSync WBXML response"));
                }
                Ok(answer.body)
            }
            401 => Err(NetError::Proto(mailcraft_proto::ProtoError::Auth("The ActiveSync server refused the sign-in".into()))),
            403 => Err(NetError::Forbidden("The server or organization does not allow this ActiveSync account or device".into())),
            429 | 503 | 504 => Err(NetError::Busy {
                text: "The ActiveSync server is busy; retry later".into(),
                retry_after: answer.retry_after.as_deref().and_then(|value| value.trim().parse::<u32>().ok()).map(|seconds| seconds.min(86_400)),
            }),
            449 => Err(protocol(mailcraft_eas::Error::ProvisionRequired)),
            301 | 302 | 303 | 307 | 308 | 451 => {
                Err(config("The ActiveSync server requested a redirect; confirm the correct server URL in account settings"))
            }
            _ => Err(config("The ActiveSync server returned an unsuccessful HTTP status")),
        }
    }

    /// Retrieve one complete folder delta. Persist this and its key atomically before using the
    /// new key. A failed request exposes no replacement key or partial listing.
    pub fn folder_sync(&self, key: &str, cancel: &AtomicBool) -> Result<FolderPage, NetError> {
        let body = mailcraft_eas::folder_sync_request(key).map_err(protocol)?;
        mailcraft_eas::parse_folder_sync(&self.request("FolderSync", &body, cancel)?, key).map_err(protocol)
    }

    /// Retrieve one message page without advancing the caller's cursor.
    pub fn sync_page(&self, folder: &str, key: &str, cancel: &AtomicBool) -> Result<SyncPage, NetError> {
        let body = mailcraft_eas::sync_request(folder, key).map_err(protocol)?;
        mailcraft_eas::parse_sync(&self.request("Sync", &body, cancel)?, folder, key).map_err(protocol)
    }

    /// Read through a collection, acknowledging a page only after `persist` confirms that its
    /// data and key were saved together. A lost response, refused persistence, cancellation or
    /// exhausted page budget leaves the last acknowledged cursor usable on the next run.
    /// `Ok(false)` means the bounded run has more to read; it never means the mailbox is empty.
    pub fn sync_folder(
        &self,
        cursor: &mut Cursor,
        cancel: &AtomicBool,
        persist: &mut dyn FnMut(&SyncPage) -> Result<(), NetError>,
    ) -> Result<bool, NetError> {
        for _ in 0..mailcraft_eas::MAX_PAGES {
            let page = self.sync_page(cursor.folder(), cursor.key(), cancel)?;
            let finished = !page.initialized && !page.more;
            persist(&page)?;
            cursor.acknowledge(&page).map_err(protocol)?;
            if finished {
                return Ok(true);
            }
        }
        Ok(false)
    }
}

#[cfg(test)]
#[path = "eas_tests.rs"]
mod eas_tests;
