// SPDX-FileCopyrightText: MailCraft contributors
// SPDX-FileCopyrightText: 2026 Sebastiaan Scholtens
// SPDX-License-Identifier: MIT OR Apache-2.0
use super::*;

#[test]
fn finds_rust_files_without_the_lines() {
    let files = vec!["a.rs".to_string(), "b.rs".into(), "c.md".into(), "gone.rs".into(), "crlf.rs".into()];
    let read = |f: &str| match f {
        "a.rs" => Some(format!("{HEADER}fn a() {{}}\n")),
        "b.rs" => Some("//! b\n".into()),
        "crlf.rs" => Some(HEADER.replace('\n', "\r\n")),
        "c.md" => Some("# c\n".into()),
        _ => None,
    };
    assert_eq!(missing(&files, read), vec!["b.rs"]);
}

#[test]
fn finds_kotlin_files_without_the_lines() {
    let files = vec!["A.kt".to_string(), "B.kt".into(), "build.gradle.kts".into()];
    let read = |f: &str| match f {
        "A.kt" => Some(format!("{HEADER}package x\n")),
        _ => Some("package x\n".into()),
    };
    assert_eq!(missing(&files, read), vec!["B.kt", "build.gradle.kts"]);
}

#[test]
fn recognises_upstream_fork_and_combined_notices() {
    for copyright in [
        UPSTREAM_COPYRIGHT.to_string(),
        FORK_COPYRIGHT.to_string(),
        format!("{UPSTREAM_COPYRIGHT}\n{FORK_COPYRIGHT}"),
        format!("{FORK_COPYRIGHT}\n{UPSTREAM_COPYRIGHT}"),
    ] {
        let header = format!("{copyright}\n{LICENCE}\n");
        assert!(has_header(&header));
        assert!(has_header(&header.replace('\n', "\r\n")));
    }
}

#[test]
fn rejects_missing_unknown_duplicate_or_incompatible_notices() {
    for text in [
        format!("{FORK_COPYRIGHT}\n"),
        format!("// SPDX-FileCopyrightText: Someone else\n{LICENCE}\n"),
        format!("{UPSTREAM_COPYRIGHT}\n// SPDX-License-Identifier: GPL-3.0-only\n"),
        format!("{FORK_COPYRIGHT}\n// SPDX-License-Identifier: MIT\n"),
        format!("{UPSTREAM_COPYRIGHT}\n{UPSTREAM_COPYRIGHT}\n{LICENCE}\n"),
        format!("// comment before notice\n{HEADER}"),
    ] {
        assert!(!has_header(&text), "invalid notice must fail: {text}");
    }
}

#[test]
fn automatic_fix_cannot_hide_existing_ownership_or_licence() {
    for text in [
        HEADER.to_string(),
        format!("{FORK_COPYRIGHT}\n{LICENCE}\n"),
        "// SPDX-FileCopyrightText: Original author\nfn inherited() {}".to_string(),
        "// SPDX-License-Identifier: Apache-2.0\nfn inherited() {}".to_string(),
    ] {
        assert!(!may_add_default_header(&text), "existing notice must remain untouched: {text}");
    }
    assert!(may_add_default_header("//! A source file with no notice.\n"));
}
