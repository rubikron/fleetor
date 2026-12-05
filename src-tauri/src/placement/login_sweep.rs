//! FLEETOR holds no copy of a login (D-225). Older builds planted one in every
//! pane's config dir; launch removes any still there.

use std::path::{Path, PathBuf};

use super::{pane_config_root, Layout};

const COPY_NAMES: &[&str] = &[".credentials.json", "auth.json"];

/// Remove every login copy at `pane-config/<run>/<seat>/` and return what went.
///
/// Never follows a link: a linked `_shell`, `pane-config`, run or seat dir is
/// skipped, so a worker cannot point the sweep at the operator's files. It runs
/// after `orphans::sweep`, so no pane is alive to swap a path mid-walk.
pub fn sweep(layout: &Layout) -> Vec<PathBuf> {
    let shell = layout.shell();
    let root = pane_config_root(&shell);
    let mut removed = Vec::new();
    if !real_dir(&shell) || !real_dir(&root) {
        return removed;
    }
    for run in real_children(&root) {
        for seat in real_children(&run) {
            for name in COPY_NAMES {
                let path = seat.join(name);
                let is_copy =
                    std::fs::symlink_metadata(&path).is_ok_and(|m| m.file_type().is_file());
                if is_copy && std::fs::remove_file(&path).is_ok() {
                    removed.push(path);
                }
            }
        }
    }
    removed
}

fn real_dir(path: &Path) -> bool {
    std::fs::symlink_metadata(path).is_ok_and(|m| m.file_type().is_dir())
}

fn real_children(dir: &Path) -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(dir) else { return Vec::new() };
    entries
        .flatten()
        .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
        .map(|e| e.path())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(tag: &str) -> (PathBuf, Layout) {
        let root =
            std::env::temp_dir().join(format!("fleetor-login-sweep-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let layout = Layout::under(&root);
        (root, layout)
    }

    #[test]
    fn copies_go_and_links_and_their_targets_stay() {
        let (root, layout) = scratch("mixed");
        let panes = pane_config_root(&layout.shell());
        let claude = panes.join("lineage").join("worker-1");
        let codex = panes.join("lineage").join("worker-2");
        std::fs::create_dir_all(&claude).unwrap();
        std::fs::create_dir_all(&codex).unwrap();
        std::fs::write(claude.join(".credentials.json"), "{}").unwrap();
        std::fs::write(codex.join("auth.json"), "{}").unwrap();

        let operator = root.join("operator").join(".codex");
        std::fs::create_dir_all(&operator).unwrap();
        std::fs::write(operator.join("auth.json"), "keep").unwrap();
        let linked = panes.join("lineage").join("orch");
        std::fs::create_dir_all(&linked).unwrap();
        std::os::unix::fs::symlink(operator.join("auth.json"), linked.join("auth.json")).unwrap();
        std::os::unix::fs::symlink(&operator, panes.join("planted")).unwrap();

        let removed = sweep(&layout);

        assert_eq!(removed.len(), 2, "{removed:?}");
        assert!(!claude.join(".credentials.json").exists());
        assert!(!codex.join("auth.json").exists());
        assert!(
            std::fs::read_link(linked.join("auth.json")).is_ok(),
            "a pane's login link was removed"
        );
        assert_eq!(std::fs::read_to_string(operator.join("auth.json")).unwrap(), "keep");
    }

    #[test]
    fn a_linked_pane_config_root_is_never_walked() {
        let (root, layout) = scratch("linked-root");
        let operator = root.join("operator");
        let seat = operator.join("project").join("seat");
        std::fs::create_dir_all(&seat).unwrap();
        std::fs::write(seat.join("auth.json"), "keep").unwrap();
        std::fs::create_dir_all(layout.shell()).unwrap();
        std::os::unix::fs::symlink(&operator, pane_config_root(&layout.shell())).unwrap();

        assert!(sweep(&layout).is_empty());
        assert_eq!(std::fs::read_to_string(seat.join("auth.json")).unwrap(), "keep");
    }

    #[test]
    fn only_a_seat_dirs_own_copy_is_removed() {
        let (_root, layout) = scratch("depth");
        let nested = pane_config_root(&layout.shell()).join("run").join("worker-1").join("skills");
        std::fs::create_dir_all(&nested).unwrap();
        std::fs::write(nested.join("auth.json"), "keep").unwrap();

        assert!(sweep(&layout).is_empty());
        assert!(nested.join("auth.json").is_file());
    }

    #[test]
    fn a_machine_with_no_fleet_state_is_a_no_op() {
        let (_root, layout) = scratch("empty");
        assert!(sweep(&layout).is_empty());
    }
}
