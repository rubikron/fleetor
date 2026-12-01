//! **Install and first run stay safe and stay true** (WP-37, D-190, D-110).
//!
//! Source-reading checks over strings, each run last against a source that breaks it.

use std::path::{Path, PathBuf};

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).parent().expect("src-tauri has a parent").to_path_buf()
}

fn read(rel: &str) -> String {
    let path = repo_root().join(rel);
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{} must exist: {e}", path.display()))
}

/// The smoke script runs the built app against the fake pane and never sends.
fn smoke_is_zero_token(script: &str) -> Result<(), String> {
    if !script.contains("FLEETOR_PANE_CMD=") {
        return Err("the smoke script must launch the shell with FLEETOR_PANE_CMD set".into());
    }
    if script.lines().any(|l| !l.trim_start().starts_with('#') && l.contains(" send ")) {
        return Err("the smoke script must not run `fleet send`".into());
    }
    Ok(())
}

#[test]
fn the_smoke_script_uses_the_fake_pane_and_sends_nothing() {
    smoke_is_zero_token(&read("scripts/smoke-bundle.sh")).unwrap();
}

#[test]
fn the_smoke_check_refuses_a_script_that_would_spend_tokens() {
    assert!(smoke_is_zero_token("exec app\n").is_err());
    assert!(smoke_is_zero_token("FLEETOR_PANE_CMD=x app\nfleet send 2 hi\n").is_err());
}

/// A doc must not tell the operator to launch from the repo root.
fn names_no_repo_root_launch(doc: &str) -> Result<(), String> {
    let lower = doc.to_lowercase();
    for phrase in ["run it from the repo root", "there is no packaged build yet"] {
        if lower.contains(phrase) {
            return Err(format!("doc still says `{phrase}`"));
        }
    }
    Ok(())
}

#[test]
fn the_docs_do_not_send_the_operator_to_the_repo_root() {
    for rel in ["README.md", "docs/developing.md"] {
        names_no_repo_root_launch(&read(rel)).unwrap_or_else(|e| panic!("{rel}: {e}"));
    }
}

#[test]
fn the_doc_check_refuses_the_old_instruction() {
    assert!(names_no_repo_root_launch("**Run it from the repo root**, as above.").is_err());
    assert!(names_no_repo_root_launch("There is no packaged build yet").is_err());
}
