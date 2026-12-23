// SPDX-FileCopyrightText: MailCraft contributors
// SPDX-FileCopyrightText: 2026 Sebastiaan Scholtens
// SPDX-License-Identifier: MIT OR Apache-2.0
//! The control channel's key file, one rule for the app (which writes it) and the MCP bridge
//! (which reads it): `<settings>/control-key.local-<port>`. See `docs/control-protocol.md`, Keys.

#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]

use std::path::{Path, PathBuf};

/// Preview builds keep settings and credentials separate; they never import a legacy profile.
/// Set this at build time only. Ordinary builds retain their existing data compatibility.
pub const TEST_BUILD: bool = option_env!("REALMAIL_TEST_BUILD").is_some();
pub const PROFILE_NAME: &str = profile_name(TEST_BUILD, false);

const fn profile_name(preview: bool, lowercase: bool) -> &'static str {
    if preview {
        "RealMail-Test"
    } else if lowercase {
        "mailcraft"
    } else {
        "MailCraft"
    }
}

pub mod proof;
#[cfg(test)]
mod proof_tests;
#[cfg(test)]
mod tests;

/// The app's settings folder (preferences, logs, key files): macOS
/// `~/Library/Application Support/MailCraft`, Windows `%APPDATA%\MailCraft`, otherwise
/// `$XDG_CONFIG_HOME/mailcraft` or `~/.config/mailcraft`.
pub fn settings_dir() -> Option<PathBuf> {
    if cfg!(target_os = "macos") {
        std::env::var_os("HOME").map(|h| PathBuf::from(h).join("Library/Application Support").join(PROFILE_NAME))
    } else if cfg!(windows) {
        std::env::var_os("APPDATA").map(|a| PathBuf::from(a).join(PROFILE_NAME))
    } else {
        std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
            .map(|c| c.join(profile_name(TEST_BUILD, true)))
    }
}

/// `<settings>/control-key.local-<port>`: named by the port the app listens on, so a bridge that
/// connects to a port finds the key of the app on that port. (Inside Flatpak the name once held
/// the instance id, which differs for every `flatpak run`, so a bridge run as an instance of its
/// own never found the app's key, #1199.) Only one app can hold a port, so one file per port is
/// enough, and a stale file from an earlier run is replaced when the app starts.
pub fn key_path(settings: &Path, port: u16) -> PathBuf {
    settings.join(format!("control-key.local-{port}"))
}
