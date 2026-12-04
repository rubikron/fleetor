use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;

const BUNDLER: &str = "node_modules/.bin/esbuild";
const RUNTIME: &str = "node";

pub fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).parent().expect("src-tauri has a parent").to_path_buf()
}

fn announce(lines: &[String]) {
    let banner = format!(
        "\n\
         ┌──────────────────────────────────────────────────────────────────┐\n\
         {}\n\
         └──────────────────────────────────────────────────────────────────┘\n",
        lines.iter().map(|l| format!("│ {l}")).collect::<Vec<_>>().join("\n")
    );
    let stderr = std::io::stderr();
    let mut stderr = stderr.lock();
    let _ = stderr.write_all(banner.as_bytes());
    let _ = stderr.flush();
}

/// What `probe` printed as JSON, or `None` with a banner when esbuild or node is
/// missing. A missing probe or required file fails (D-081); only the toolchain skips.
pub fn probe(probe: &str, required: &[&str], tier: &str) -> Option<serde_json::Value> {
    let root = root();

    for file in required {
        assert!(
            root.join(file).is_file(),
            "{file} is part of the {tier} test. It is missing, which is a deleted component or \
             probe rather than an absent toolchain (D-081). Restore it; do not delete this test."
        );
    }

    let bundler = root.join(BUNDLER);
    if !bundler.is_file() {
        announce(&[
            format!("SKIPPED: the {tier} tier — {BUNDLER} is not installed."),
            "  Run `npm install`. Nothing in this tier was measured.".into(),
            "  This machine is running a strictly weaker suite.".into(),
        ]);
        return None;
    }

    let stem = Path::new(probe)
        .parent()
        .and_then(|p| p.file_name())
        .and_then(|n| n.to_str())
        .expect("probe lives in a named directory");
    let bundle = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("{stem}-{:?}.cjs", std::thread::current().id()));
    let built = match Command::new(&bundler)
        .arg(root.join(probe))
        .args(["--bundle", "--platform=node", "--format=cjs", "--jsx=automatic"])
        .arg(format!("--outfile={}", bundle.display()))
        .arg("--log-level=warning")
        .current_dir(&root)
        .output()
    {
        Ok(out) => out,
        Err(e) => {
            announce(&[
                format!("SKIPPED: the {tier} tier — could not run {BUNDLER}: {e}."),
                "  Nothing in this tier was measured.".into(),
            ]);
            return None;
        }
    };
    assert!(
        built.status.success(),
        "bundling {probe} failed. The probe imports the real component, so this is that \
         component failing to build:\n{}\n{}",
        String::from_utf8_lossy(&built.stdout),
        String::from_utf8_lossy(&built.stderr)
    );

    let ran = match Command::new(RUNTIME).arg(&bundle).current_dir(&root).output() {
        Ok(out) => out,
        Err(e) => {
            announce(&[
                format!("SKIPPED: the {tier} tier — no `{RUNTIME}` on PATH ({e})."),
                "  Nothing in this tier was measured.".into(),
            ]);
            return None;
        }
    };
    assert!(
        ran.status.success(),
        "{probe} did not render. This is the component throwing, not a missing toolchain:\n{}",
        String::from_utf8_lossy(&ran.stderr)
    );

    let out = String::from_utf8_lossy(&ran.stdout).to_string();
    Some(serde_json::from_str(&out).unwrap_or_else(|e| {
        panic!("{probe} must print the renderings as JSON: {e}\n--- stdout ---\n{out}")
    }))
}

/// One rendering, by the key the probe printed it under.
pub fn markup(all: &serde_json::Value, key: &str) -> String {
    all.get(key)
        .and_then(|v| v.as_str())
        .unwrap_or_else(|| panic!("the probe printed no `{key}`: {all}"))
        .to_string()
}
