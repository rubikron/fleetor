//! D-220: `FLEETOR_TEST_ROOT` relocates the state root, and no pane inherits it.
//!
//! Its own test binary with one test, because it sets a process-global variable
//! that would move `Layout::for_operator` under every other test in the process.

use fleetor_shell::placement::harness::claude_code;
use fleetor_shell::placement::{Layout, PaneSpec, TEST_ROOT_ENV};

mod common;

#[test]
fn the_test_root_moves_the_layout_and_no_pane_inherits_it() {
    let mut bench = common::Bench::new("state-root");
    let root = bench.root.join("elsewhere");
    std::env::set_var(TEST_ROOT_ENV, &root);

    assert_eq!(Layout::for_operator().root(), root.as_path());

    for program in [None, Some("/bin/sh".to_string())] {
        bench.host.pane_program = program.clone();
        for spec in [PaneSpec::orch(claude_code()), PaneSpec::worker(2, claude_code())] {
            let pane = spec.pane();
            let placed = bench.place(spec);
            assert!(
                placed.command.get_env(TEST_ROOT_ENV).is_none(),
                "{pane} (stand-in {program:?}) inherited {TEST_ROOT_ENV}",
            );
        }
    }

    std::env::remove_var(TEST_ROOT_ENV);
    assert!(Layout::for_operator().root().ends_with(".fleetor"));
    let _ = std::fs::remove_dir_all(&bench.root);
}
