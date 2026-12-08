//! #94 tripwire: the production hub is built only through `spawn_hub`, and
//! `spawn_hub` must bind connections to panes, with the operator allowance
//! limited to debug builds.

#[test]
fn the_production_hub_verifies_its_peers() {
    let src = include_str!("../src/fleet.rs");
    let spawn_hub =
        src.split("fn spawn_hub(").nth(1).and_then(|f| f.split("\n}\n").next()).unwrap();
    assert!(
        spawn_hub.contains(
            ".verify_peers(Arc::new(PaneAncestry::new(registry)), cfg!(debug_assertions))"
        ),
        "spawn_hub must install peer verification, operator only under debug_assertions"
    );
    assert_eq!(
        src.matches("Hub::new(").count() + src.matches("Hub::with_tasks(").count(),
        2,
        "the hub is constructed only inside spawn_hub"
    );
}
