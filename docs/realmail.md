# Real Mail

Real Mail is a fork of MailCraft by **Sebastiaan Scholtens** (`Sebba1976`). Its canonical
repository is [Sebba1976/RealMail](https://github.com/Sebba1976/RealMail), on branch `main`.
Upstream licences, notices, assets and contributor credits are retained.

## Exchange ActiveSync development preview

The Rust protocol library `mailcraft-eas` encodes and reads ActiveSync 14.1 FolderSync and
read-only mail Sync requests and responses. `mailcraft-net::eas` runs them over the existing
certificate-checked HTTPS transport. These are library APIs; the desktop account wizard does
not yet expose them, and mail sending, calendar/contacts/tasks, attachment fetching and device
policy provisioning are not implemented by this preview.

The client takes an explicitly chosen endpoint, a username, a stable device ID and either an
on-premises password or an Exchange ActiveSync Microsoft OAuth access token. Passwords never
go to Exchange Online. Microsoft access tokens only go to the exact supported Microsoft EAS
endpoints over HTTPS on port 443. Redirects are reported for the owner to resolve, never followed
with a credential. No password or access token is a persisted setting or appears in Debug output.

Folder and message synchronization use separate opaque keys. A message page does not advance
the cursor until the caller confirms that it persisted that page's data and key together. An
initial Sync request only obtains the first key: a second request reads the actual mail, even
when the initial response has no MoreAvailable flag. Empty intermediate pages with a new key
continue paging; an empty HTTP response preserves the key. An invalid key is reported explicitly;
the caller must retain local changes while arranging a fresh synchronization. Responses are
bounded by bytes, nesting, elements, folders, changes per page and pages per run. Transient
errors return control with the last acknowledged cursor and a bounded Retry-After when given.
Device policies the app cannot enforce are refused rather than acknowledged.

Implementation references are Microsoft's public [MS-ASHTTP](https://learn.microsoft.com/en-us/openspecs/exchange_server_protocols/ms-ashttp/),
[MS-ASWBXML](https://learn.microsoft.com/en-us/openspecs/exchange_server_protocols/ms-aswbxml/) and
[MS-ASCMD](https://learn.microsoft.com/en-us/openspecs/exchange_server_protocols/ms-ascmd/).
The tests use synthetic data and in-process loopback servers; no real mailbox is used.

## Microsoft registration

The fork's Microsoft application client ID is `82137259-9963-483c-b1a9-0f4c4ced7d35`, supplied
by Sebastiaan Scholtens. This is a public identifier, not a credential. The registration needs
the mobile/desktop public-client system-browser callback `http://localhost`. Builds can override
`MAILCRAFT_MS_CLIENT_ID`, and account settings can select another registration.

In the current Entra portal, open App registrations → Real Mail → Authentication (or
Authentication (Preview)) → Redirect URI configuration → **Add Redirect URI**. In the side panel
select **Mobile and desktop applications**, enter `http://localhost` under Custom redirect URIs,
and select Configure. The older portal calls the first button Add a platform.

The OAuth resource `ActiveSync` requests
`https://outlook.office365.com/EAS.AccessAsUser.All` and sign-in/refresh scopes, without Graph
permissions. This delegated permission is requested dynamically during sign-in; it does not
have to be selected beforehand in the publisher directory's API permissions list. An Azure-only
directory may not list Office 365 Exchange Online there. The mailbox's tenant must still allow
the application, permission and device, and may require administrator consent. A Graph or EWS token is not an EAS token. No client secret belongs
in this desktop flow. On-premises password authentication requires no Entra registration.

Microsoft 365 Personal/Family alone does not provide the organizational directory used to own
an application registration. Microsoft's [registration guide](https://learn.microsoft.com/en-us/graph/auth-register-app-v2)
describes obtaining one through Azure. End users sign in to the publisher's registered application;
they do not each register an app.

## Releases and fork services

Each push to `main` runs the full CI workflow, including workflow security analysis and packaging
lint. After all
its checks pass and the repository variable `REALMAIL_DEBRANDING_VERIFIED` is `true`, CI calls Real Mail's source-release workflow to publish one development
prerelease tied to that exact commit, with a distinct tag
`realmail-step-<12-character commit>`. Re-running it does not duplicate a release. These source
snapshots contain no installer binaries. CI failures block publication. The workflow runs no
repository code with its write token and holds no signing material.

Publication is currently held for the staged [debranding cleanup](debranding/audit.md).
The readiness variable defaults to disabled. It must remain disabled until final source and
artifact audits and all applicable release checks pass; a passing intermediate cleanup stage
does not establish that the whole application is ready to distribute. The older local test
package predates this audit and is not a release candidate.

The inherited installer release workflow allows `Sebba1976` to start a release, remains separately
protected, and requires Real Mail's own signing configuration and protected `release` environment
with the fork owner's approval before it can publish installers. Upstream release verification keys
are not trusted by this fork; automatic binary downloads stay disabled until Real Mail's keys
are configured. Update checks address Real Mail's repository alone. The upstream report relay
and Microsoft/Google client registrations are not built into this fork.

## Revision history

| Date | Change | Description |
|---|---|---|
| 2026-12-20 | minor | RM1/RM2: fork identity, service isolation, source release automation and ActiveSync library preview |

## Windows test preview

The owner-authorised portable prerelease is an unsigned development build. Build with `REALMAIL_TEST_BUILD=1` to isolate settings and OS credentials under `RealMail-Test`; legacy profiles and credential stores are not imported. This build uses separate test window and notification identifiers. Permanent packaging identities and migration remain deferred. Existing mailbox file formats remain compatible; use copies for testing.

The account wizard does not yet expose ActiveSync: the initial protocol and transport library is available for synthetic tests only. Remaining MailCraft presentation and the inherited application icon are pending cleanup. Required upstream and third-party notices are retained. The preview is not a signed production installer and cannot be installed through automatic updates.
