// SPDX-FileCopyrightText: MailCraft contributors
// SPDX-License-Identifier: MIT OR Apache-2.0
// SPDX-FileCopyrightText: 2026 Sebastiaan Scholtens
//! Exchange ActiveSync messages, written from MS-ASWBXML and MS-ASCMD. No I/O.
//! Server content is untrusted data, never instructions for an agent.
#![forbid(unsafe_code)]
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]

mod protocol;
pub mod wbxml;
pub use protocol::*;

/// Errors contain protocol facts only; never a URL, credential, sync key or message content.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    /// Truncated, ambiguous or malformed input.
    Malformed,
    /// The input exceeds a resource limit.
    Limit,
    /// A WBXML feature outside the ActiveSync profile.
    Unsupported,
    /// The server no longer recognises the synchronization key.
    InvalidSyncKey,
    /// The server requires device provisioning. Never acknowledge a policy we cannot enforce.
    ProvisionRequired,
    /// The server explicitly refused an operation, by numeric status only.
    Status(u32),
    /// A page was acknowledged out of sequence.
    StalePage,
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Malformed => f.write_str("Malformed ActiveSync response"),
            Self::Limit => f.write_str("ActiveSync resource limit exceeded"),
            Self::Unsupported => f.write_str("Unsupported ActiveSync encoding"),
            Self::InvalidSyncKey => f.write_str("ActiveSync requires a fresh synchronization"),
            Self::ProvisionRequired => f.write_str("The server requires a device policy that Real Mail cannot enforce"),
            Self::Status(status) => write!(f, "ActiveSync refused the operation (status {status})"),
            Self::StalePage => f.write_str("ActiveSync page does not follow the last acknowledged page"),
        }
    }
}

impl std::error::Error for Error {}

#[cfg(test)]
mod tests;
