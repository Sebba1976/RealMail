// SPDX-FileCopyrightText: MailCraft contributors
// SPDX-License-Identifier: MIT OR Apache-2.0
// SPDX-FileCopyrightText: 2026 Sebastiaan Scholtens
#![no_main]
libfuzzer_sys::fuzz_target!(|bytes: &[u8]| {
    let _ = mailcraft_eas::wbxml::decode(bytes);
    let _ = mailcraft_eas::parse_folder_sync(bytes, "0");
    let _ = mailcraft_eas::parse_sync(bytes, "synthetic-inbox", "last");
});
