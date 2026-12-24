//! UI colours come from tokens (D-300, D-308): no stylesheet but tokens.css writes a
//! raw colour outside a token block, and none reads a retired token name.

use std::path::{Path, PathBuf};

const RETIRED: &[&str] = &[
    "--bg-0",
    "--bg-1",
    "--bg-2",
    "--bg-3",
    "--coral",
    "--coral-w",
    "--gold",
    "--gold-w",
    "--green",
    "--green-w",
    "--red",
    "--page",
    "--surface",
    "--sheet",
    "--scrim",
    "--elev-sheet",
    "--sheet-w",
    "--sheet-w-wide",
    "--z-scrim",
    "--dur-sheet",
];

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).parent().expect("src-tauri has a parent").to_path_buf()
}

fn stylesheets(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).expect("ui/src") {
        let path = entry.expect("entry").path();
        if path.is_dir() {
            stylesheets(&path, out);
        } else if path.extension().is_some_and(|e| e == "css") && !path.ends_with("tokens.css") {
            out.push(path);
        }
    }
}

/// The rule bodies outside `:root`, `[data-theme]` and `@property` blocks, comments dropped.
fn outside_token_blocks(css: &str) -> String {
    let mut text = String::new();
    let mut rest = css;
    while let Some(start) = rest.find("/*") {
        text.push_str(&rest[..start]);
        rest = rest[start..].find("*/").map_or("", |end| &rest[start + end + 2..]);
    }
    text.push_str(rest);
    let mut out = String::new();
    let mut depth = 0usize;
    let mut skip_at = None;
    let mut selector = String::new();
    for ch in text.chars() {
        match ch {
            '{' => {
                let s = selector.trim();
                if skip_at.is_none()
                    && (s.starts_with(":root")
                        || s.starts_with("[data-theme")
                        || s.starts_with("@property"))
                {
                    skip_at = Some(depth);
                }
                depth += 1;
                selector.clear();
            }
            '}' => {
                depth = depth.saturating_sub(1);
                if skip_at == Some(depth) {
                    skip_at = None;
                }
                selector.clear();
            }
            ';' => selector.clear(),
            _ => selector.push(ch),
        }
        if skip_at.is_none() {
            out.push(ch);
        }
    }
    out
}

fn raw_colours(text: &str) -> Vec<String> {
    let bytes = text.as_bytes();
    let mut found = Vec::new();
    for (i, _) in text.match_indices('#') {
        let hex = bytes[i + 1..].iter().take_while(|b| b.is_ascii_hexdigit()).count();
        let next = bytes.get(i + 1 + hex).copied().unwrap_or(b' ');
        if matches!(hex, 3 | 4 | 6 | 8)
            && !next.is_ascii_alphanumeric()
            && next != b'-'
            && next != b'_'
        {
            found.push(text[i..i + 1 + hex].to_string());
        }
    }
    for f in ["rgb(", "rgba(", "hsl(", "hsla("] {
        if text.contains(f) {
            found.push(f.to_string());
        }
    }
    found
}

#[test]
fn stylesheets_take_colours_from_tokens() {
    let mut files = Vec::new();
    stylesheets(&root().join("ui/src"), &mut files);
    assert!(!files.is_empty());
    let mut bad = Vec::new();
    for file in &files {
        let css = std::fs::read_to_string(file).expect("stylesheet");
        for colour in raw_colours(&outside_token_blocks(&css)) {
            bad.push(format!("{}: {colour}", file.strip_prefix(root()).unwrap().display()));
        }
    }
    assert!(
        bad.is_empty(),
        "raw colours outside token blocks; add a token in ui/src/tokens.css:\n{}",
        bad.join("\n")
    );
}

#[test]
fn no_stylesheet_reads_a_retired_token() {
    let mut files = Vec::new();
    stylesheets(&root().join("ui/src"), &mut files);
    files.push(root().join("ui/src/tokens.css"));
    let mut bad = Vec::new();
    for file in &files {
        let css = std::fs::read_to_string(file).expect("stylesheet");
        for name in RETIRED {
            let needle = format!("var({name}");
            for (i, _) in css.match_indices(&needle) {
                let next = css.as_bytes().get(i + needle.len()).copied().unwrap_or(b')');
                if !next.is_ascii_alphanumeric() && next != b'-' {
                    bad.push(format!("{}: {name}", file.strip_prefix(root()).unwrap().display()));
                }
            }
        }
    }
    assert!(bad.is_empty(), "retired token names (D-300):\n{}", bad.join("\n"));
}
