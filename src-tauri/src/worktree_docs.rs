//! The worktree viewer's reads (WP-42, D-264): a pane's HTML and Markdown
//! files, newest first. Reads stay inside the worktree and never follow links.

use serde::Serialize;
use std::path::{Component, Path, PathBuf};
use std::process::Command;
use std::time::UNIX_EPOCH;

const SKIP: [&str; 3] = [".git", "node_modules", "target"];
const MAX_FILES: usize = 500;
pub const MAX_BYTES: u64 = 1024 * 1024;

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct DocEntry {
    /// Relative to the worktree, `/`-separated.
    pub path: String,
    pub kind: &'static str,
    pub modified_ms: i64,
    pub size: u64,
    /// Git ignores it: build output or a dependency, so it never opens by itself (D-493).
    pub ignored: bool,
}

fn kind(path: &Path) -> Option<&'static str> {
    match path.extension()?.to_str()?.to_ascii_lowercase().as_str() {
        "html" | "htm" => Some("html"),
        "md" | "markdown" => Some("md"),
        _ => None,
    }
}

pub fn list(root: &Path) -> Vec<DocEntry> {
    let mut found = Vec::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else { continue };
        for entry in entries.flatten() {
            let path = entry.path();
            // `file_type` does not follow links, so a link is neither a dir nor a file here.
            let Ok(ty) = entry.file_type() else { continue };
            if ty.is_dir() {
                if !SKIP.contains(&entry.file_name().to_string_lossy().as_ref()) {
                    stack.push(path);
                }
            } else if ty.is_file() {
                let (Some(kind), Ok(meta)) = (kind(&path), entry.metadata()) else { continue };
                let Ok(rel) = path.strip_prefix(root) else { continue };
                found.push(DocEntry {
                    path: rel
                        .components()
                        .map(|c| c.as_os_str().to_string_lossy())
                        .collect::<Vec<_>>()
                        .join("/"),
                    kind,
                    modified_ms: meta
                        .modified()
                        .ok()
                        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                        .map_or(0, |d| d.as_millis() as i64),
                    size: meta.len(),
                    ignored: false,
                });
            }
        }
    }
    found.sort_by(|a, b| b.modified_ms.cmp(&a.modified_ms).then_with(|| a.path.cmp(&b.path)));
    found.truncate(MAX_FILES);
    mark_ignored(root, &mut found);
    found
}

/// Outside a repository nothing is ignored.
fn mark_ignored(root: &Path, docs: &mut [DocEntry]) {
    let Ok(out) = Command::new("git")
        .arg("-C")
        .arg(root)
        .args(["ls-files", "-z", "--others", "--ignored", "--exclude-standard", "--directory"])
        .output()
    else {
        return;
    };
    // An ignored folder is one name ending in `/`.
    let listed = String::from_utf8_lossy(&out.stdout);
    let ignored: Vec<&str> = listed.split('\0').filter(|name| !name.is_empty()).collect();
    for doc in docs {
        doc.ignored = ignored
            .iter()
            .any(|name| doc.path == *name || (name.ends_with('/') && doc.path.starts_with(name)));
    }
}

/// One listed file's text. Refuses paths that leave the worktree, links anywhere
/// on the way, other file kinds and files over [`MAX_BYTES`].
pub fn read(root: &Path, rel: &str) -> Result<String, String> {
    let rel_path = Path::new(rel);
    if rel_path.components().any(|c| !matches!(c, Component::Normal(_))) {
        return Err(format!("{rel} is not a path inside the worktree"));
    }
    if kind(rel_path).is_none() {
        return Err(format!("{rel} is not an HTML or Markdown file"));
    }
    let mut at = PathBuf::from(root);
    for part in rel_path.components() {
        at.push(part);
        let meta = std::fs::symlink_metadata(&at).map_err(|e| format!("{rel}: {e}"))?;
        if meta.file_type().is_symlink() {
            return Err(format!("{rel} goes through a link, which the viewer does not follow"));
        }
    }
    let meta = std::fs::symlink_metadata(&at).map_err(|e| format!("{rel}: {e}"))?;
    if !meta.is_file() {
        return Err(format!("{rel} is not a file"));
    }
    if meta.len() > MAX_BYTES {
        return Err("too large to preview".into());
    }
    std::fs::read_to_string(&at).map_err(|e| format!("{rel}: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("fleetor-docs-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("docs")).unwrap();
        dir
    }

    #[test]
    fn lists_html_and_markdown_newest_first_skipping_build_dirs() {
        let root = scratch("list");
        std::fs::write(root.join("README.md"), "# r").unwrap();
        std::thread::sleep(std::time::Duration::from_millis(20));
        std::fs::write(root.join("docs/flow.html"), "<p>").unwrap();
        std::fs::write(root.join("main.rs"), "").unwrap();
        for skip in SKIP {
            std::fs::create_dir_all(root.join(skip)).unwrap();
            std::fs::write(root.join(skip).join("x.md"), "").unwrap();
        }
        let paths: Vec<_> = list(&root).into_iter().map(|e| (e.path, e.kind)).collect();
        assert_eq!(
            paths,
            [("docs/flow.html".to_string(), "html"), ("README.md".to_string(), "md")]
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_file_git_ignores_is_listed_and_marked() {
        let root = scratch("ignored");
        assert!(Command::new("git")
            .arg("-C")
            .arg(&root)
            .args(["init", "-q"])
            .status()
            .unwrap()
            .success());
        std::fs::write(root.join(".gitignore"), "coverage/\nscratch.md\n").unwrap();
        std::fs::create_dir_all(root.join("coverage")).unwrap();
        std::fs::write(root.join("coverage/index.html"), "<p>").unwrap();
        std::fs::write(root.join("docs/plan.md"), "# p").unwrap();
        std::fs::write(root.join("docs/scratch.md"), "# s").unwrap();
        let mut docs: Vec<_> = list(&root).into_iter().map(|e| (e.path, e.ignored)).collect();
        docs.sort();
        assert_eq!(
            docs,
            [
                ("coverage/index.html".into(), true),
                ("docs/plan.md".to_string(), false),
                ("docs/scratch.md".to_string(), true)
            ]
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_full_listing_keeps_the_newest_file() {
        let root = scratch("full");
        for n in 0..MAX_FILES {
            std::fs::write(root.join(format!("{n}.md")), "").unwrap();
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
        std::fs::write(root.join("docs/new.html"), "<p>").unwrap();
        let docs = list(&root);
        assert_eq!((docs.len(), docs[0].path.as_str()), (MAX_FILES, "docs/new.html"));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn reads_stay_inside_the_worktree_and_refuse_links() {
        let root = scratch("read");
        let outside = scratch("outside");
        std::fs::write(outside.join("secret.md"), "secret").unwrap();
        std::fs::write(root.join("docs/a.md"), "hello").unwrap();
        std::os::unix::fs::symlink(outside.join("secret.md"), root.join("link.md")).unwrap();
        std::os::unix::fs::symlink(&outside, root.join("out")).unwrap();

        assert_eq!(read(&root, "docs/a.md").unwrap(), "hello");
        assert!(read(&root, "../outside/secret.md").is_err());
        assert!(read(&root, "/etc/hosts.md").is_err());
        assert!(read(&root, "link.md").unwrap_err().contains("link"));
        assert!(read(&root, "out/secret.md").unwrap_err().contains("link"));
        assert!(read(&root, "docs/a.txt").is_err());
        assert!(list(&root).iter().all(|e| e.path == "docs/a.md"), "links are not listed");

        std::fs::write(root.join("big.md"), vec![b'x'; MAX_BYTES as usize + 1]).unwrap();
        assert_eq!(read(&root, "big.md").unwrap_err(), "too large to preview");
        let _ = std::fs::remove_dir_all(&root);
        let _ = std::fs::remove_dir_all(&outside);
    }
}
