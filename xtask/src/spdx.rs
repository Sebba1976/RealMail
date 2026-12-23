// SPDX-FileCopyrightText: MailCraft contributors
// SPDX-FileCopyrightText: 2026 Sebastiaan Scholtens
// SPDX-License-Identifier: MIT OR Apache-2.0
//! `cargo xtask spdx [--fix]`: every Rust and Kotlin (`.kt`, `.kts`) source file starts with its copyright and licence
//! (REUSE-style SPDX lines), so a file copied out of the repository still says whose it is and
//! under what terms (Kotlin only under `apps/mailcraft-android`). `--fix` adds the lines to the files that lack them.

use std::path::Path;
use std::process::Command;

pub const HEADER: &str = "// SPDX-FileCopyrightText: MailCraft contributors\n// SPDX-License-Identifier: MIT OR Apache-2.0\n";

const UPSTREAM_COPYRIGHT: &str = "// SPDX-FileCopyrightText: MailCraft contributors";
const FORK_COPYRIGHT: &str = "// SPDX-FileCopyrightText: 2026 Sebastiaan Scholtens";
const LICENCE: &str = "// SPDX-License-Identifier: MIT OR Apache-2.0";

/// Accept the original notice, the fork author's notice on original fork work, or both.
/// Copyright holders must be recognised and the licence stays unchanged, including on Windows.
fn has_header(text: &str) -> bool {
    let mut lines = text.lines();
    let first = lines.next();
    if !matches!(first, Some(UPSTREAM_COPYRIGHT | FORK_COPYRIGHT)) {
        return false;
    }
    match lines.next() {
        Some(LICENCE) => true,
        Some(second @ (UPSTREAM_COPYRIGHT | FORK_COPYRIGHT)) if Some(second) != first => lines.next() == Some(LICENCE),
        _ => false,
    }
}

/// The source files (Rust and Kotlin) whose leading copyright or licence needs attention.
pub fn missing(files: &[String], read: impl Fn(&str) -> Option<String>) -> Vec<&str> {
    files.iter().filter(|f| is_source(f)).filter(|f| read(f).is_some_and(|text| !has_header(&text))).map(String::as_str).collect()
}

fn is_source(file: &str) -> bool {
    [".rs", ".kt", ".kts"].iter().any(|ext| file.ends_with(ext))
}

/// Refuse to prepend an ownership claim over any existing SPDX notice that needs review.
fn may_add_default_header(text: &str) -> bool {
    !text.contains("SPDX-FileCopyrightText:") && !text.contains("SPDX-License-Identifier:")
}

pub fn run(root: &Path, fix: bool) -> Result<(), String> {
    let out = Command::new("git")
        .current_dir(root)
        .args(["ls-files", "--cached", "--others", "--exclude-standard", "*.rs", "*.kt", "*.kts"])
        .output()
        .map_err(|e| format!("git ls-files: {e}"))?;
    let files: Vec<String> = String::from_utf8_lossy(&out.stdout).lines().map(str::to_owned).collect();
    let read = |f: &str| std::fs::read_to_string(root.join(f)).ok();
    let miss = missing(&files, read);
    if miss.is_empty() {
        println!("spdx: all {} source files carry their copyright and licence", files.len());
        return Ok(());
    }
    if !fix {
        return Err(format!("{} source file(s) lack the SPDX lines (run `cargo xtask spdx --fix`):\n  {}", miss.len(), miss.join("\n  ")));
    }
    // An unfamiliar existing notice needs human review. Never hide it behind a new upstream
    // claim or make an incompatible licence appear to pass by prepending our default header.
    for f in &miss {
        let text = std::fs::read_to_string(root.join(f)).map_err(|e| format!("{f}: {e}"))?;
        if !may_add_default_header(&text) {
            return Err(format!("{f}: existing SPDX notice needs review; --fix preserves it unchanged"));
        }
    }
    for f in &miss {
        let path = root.join(f);
        let text = std::fs::read_to_string(&path).map_err(|e| format!("{f}: {e}"))?;
        std::fs::write(&path, format!("{HEADER}{text}")).map_err(|e| format!("{f}: {e}"))?;
    }
    println!("spdx: added the lines to {} file(s)", miss.len());
    Ok(())
}

#[cfg(test)]
#[path = "spdx_tests.rs"]
mod tests;
