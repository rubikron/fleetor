//! The recorder over a real pty and no tokens (WP-38 ticket 14, D-207).
//!
//! The quiet threshold is not waited out: the recorder's clock is moved instead.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use fleetor_core::pane::PaneId;
use fleetor_shell::attention::{now_ms, QUIET_AFTER_MS};
use fleetor_shell::attention_record::Recorder;
use fleetor_shell::context_gauge::GaugeSources;
use fleetor_shell::placement::harness::claude_code;
use fleetor_shell::pty::PaneRegistry;
use portable_pty::CommandBuilder;

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("wp38-14-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn fake_pane() -> CommandBuilder {
    let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("../tests/fake-pane/fake-pane.sh");
    CommandBuilder::new(script)
}

fn wait_for(what: &str, mut ready: impl FnMut() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(10);
    while Instant::now() < deadline {
        if ready() {
            return;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    panic!("never saw: {what}");
}

fn words(file: &Path) -> Vec<(u64, String, serde_json::Value)> {
    let text = std::fs::read_to_string(file).unwrap_or_default();
    text.lines()
        .map(|l| serde_json::from_str::<serde_json::Value>(l).expect("a json line"))
        .map(|v| {
            (v["ts"].as_u64().unwrap(), v["pane"].as_str().unwrap().to_string(), v["word"].clone())
        })
        .collect()
}

#[test]
fn a_fake_pane_run_records_working_quiet_and_exited_with_their_times() {
    let dir = scratch("fake");
    let file = dir.join("attention.jsonl");
    let registry =
        Arc::new(PaneRegistry::new(Arc::new(|_: &str, _: String| {}), dir.join("r.json")));
    let base = now_ms();
    let clock = Arc::new(AtomicU64::new(base));
    let tick = clock.clone();
    let recorder = Recorder::start_with_clock(
        file.clone(),
        registry.clone(),
        Arc::new(GaugeSources::default()),
        Duration::from_millis(10),
        Arc::new(move || tick.load(Ordering::SeqCst)),
    );

    let pane = PaneId::Worker(1);
    registry.spawn(pane, fake_pane(), claude_code().spec(), 24, 80).unwrap();
    wait_for("working", || words(&file).iter().any(|w| w.2 == "working"));

    clock.store(base + QUIET_AFTER_MS + 1_000, Ordering::SeqCst);
    wait_for("quiet", || words(&file).iter().any(|w| w.2 == "quiet"));

    registry.write(pane, b"\x04").unwrap();
    clock.store(base + QUIET_AFTER_MS + 9_000, Ordering::SeqCst);
    wait_for("exited", || words(&file).iter().any(|w| w.2 == "exited"));
    drop(recorder);

    let got = words(&file);
    let mut seen: Vec<(u64, String)> =
        got.iter().filter(|w| w.1 == "worker-1").map(|w| (w.0, w.2.to_string())).collect();
    // The fake pane can paint before the recorder's first sample, so the null line is optional.
    if seen.first().map(|w| w.1.as_str()) != Some("null") {
        seen.insert(0, (base, "null".into()));
    }
    let (quiet, exited) = (base + QUIET_AFTER_MS + 1_000, base + QUIET_AFTER_MS + 9_000);
    assert_eq!(
        seen,
        [
            (base, "null".into()),
            (base, "\"working\"".into()),
            (quiet, "\"quiet\"".into()),
            (exited, "\"exited\"".into()),
            (exited, "\"exited\"".into()),
        ],
        "no paint yet, then paint, quiet, exit, and the run's closing line"
    );
    registry.kill_all();
}

#[test]
fn an_unchanged_word_is_not_written_again() {
    let dir = scratch("steady");
    let file = dir.join("attention.jsonl");
    let registry =
        Arc::new(PaneRegistry::new(Arc::new(|_: &str, _: String| {}), dir.join("r.json")));
    let base = now_ms();
    let recorder = Recorder::start_with_clock(
        file.clone(),
        registry.clone(),
        Arc::new(GaugeSources::default()),
        Duration::from_millis(5),
        Arc::new(move || base),
    );
    registry.spawn(PaneId::Worker(2), fake_pane(), claude_code().spec(), 24, 80).unwrap();
    wait_for("working", || words(&file).iter().any(|l| l.2 == "working"));
    std::thread::sleep(Duration::from_millis(100));
    drop(recorder);
    let lines = words(&file);
    let worded: Vec<_> = lines.iter().map(|l| l.2.to_string()).collect();
    assert_eq!(worded.last().unwrap(), "\"working\"");
    assert!(lines.len() <= 3, "null, working and the closing line at most: {lines:?}");
    assert_eq!(worded.iter().filter(|w| *w == "\"working\"").count(), 2, "{lines:?}");
    registry.kill_all();
}
