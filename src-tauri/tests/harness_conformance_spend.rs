//! **Harness conformance, the spend reader** (WP-34, D-164).
//!
//! `Harness::read_spend` has no default, so a registered harness must answer it.
//! One pass per registered harness, the shape of `harness_conformance_8_14.rs`.

mod conformance;

use conformance::for_each_registered;
use fleetor_shell::placement::harness::SpendGap;

fn listing(dir: &std::path::Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(dir)
        .map(|rd| rd.flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect())
        .unwrap_or_default();
    names.sort();
    names
}

/// **An empty seat directory is unavailable, never a ledger of zeros; a transcript
/// that is not the vendor's format never panics; and nothing is written.**
#[test]
fn read_spend_says_unavailable_for_an_empty_seat_and_survives_a_junk_transcript() {
    for_each_registered("spend", |pass| {
        let name = pass.spec.name;
        let empty = pass.root.join("spend-empty");
        std::fs::create_dir_all(&empty).unwrap();
        match pass.harness.read_spend(&empty) {
            Err(SpendGap::Unavailable(why)) => {
                assert!(!why.is_empty(), "{name}: an absence names its reason")
            }
            other => panic!("{name}: an empty seat directory answered {other:?}"),
        }

        match pass.harness.tokens_since(&empty, 0) {
            Err(SpendGap::Unavailable(why)) => assert!(!why.is_empty(), "{name}"),
            other => panic!("{name}: an empty seat directory counted {other:?}"),
        }

        let junk = pass.root.join("spend-junk");
        std::fs::create_dir_all(&junk).unwrap();
        std::fs::write(junk.join(format!("junk.{}", pass.spec.transcript.file_ext)), b"\x00 {not")
            .unwrap();
        let before = listing(&junk);
        if let Ok(ledger) = pass.harness.read_spend(&junk) {
            assert!(!ledger.unit.is_empty(), "{name}: a ledger states its unit");
        }
        if let Ok(count) = pass.harness.tokens_since(&junk, 0) {
            assert_eq!(count, Default::default(), "{name}: junk was counted");
        }
        assert_eq!(before, listing(&junk), "{name}: reading spend wrote into the seat directory");
    });
}
