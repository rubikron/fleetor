//! A pane's HTML and Markdown files (WP-42, D-264), newest first, and the operator's
//! edits to the Markdown ones (D-502).
//!
//! The worktree belongs to a sandboxed agent and this app is not sandboxed, so a path
//! is never checked and then used: each folder is opened from the one above it without
//! following links, and every read, write and rename goes through the last handle.

use serde::Serialize;
use std::ffi::{CString, OsStr};
use std::fs::{File, Metadata};
use std::io::{self, Read};
use std::os::fd::{AsRawFd, FromRawFd};
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::{MetadataExt, OpenOptionsExt};
use std::path::{Component, Path};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};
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

/// What a save did. `Changed`: the file is no longer the text the edit started from,
/// and nothing was written.
#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Saved {
    Saved,
    Changed,
}

/// One listed file's text. Refuses paths that leave the worktree, links anywhere
/// on the way, other file kinds and files over [`MAX_BYTES`].
pub fn read(root: &Path, rel: &str) -> Result<String, String> {
    if kind(Path::new(rel)).is_none() {
        return Err(format!("{rel} is not an HTML or Markdown file"));
    }
    let bytes = Leaf::open(root, rel)?.bytes()?;
    String::from_utf8(bytes).map_err(|_| format!("{rel} is not UTF-8 text"))
}

/// Replace a Markdown file's text, if it is still `base`. The new text goes to an
/// exclusive temp file in the same folder handle and is renamed over the old one, so a
/// link put at the name is replaced and never written through.
pub fn save(root: &Path, rel: &str, base: &str, text: &str) -> Result<Saved, String> {
    if kind(Path::new(rel)) != Some("md") {
        return Err(format!("{rel} is not a Markdown file"));
    }
    if text.len() as u64 > MAX_BYTES {
        return Err("too large to save: the limit is 1 MB".into());
    }
    let leaf = Leaf::open(root, rel)?;
    if leaf.bytes()? != base.as_bytes() {
        return Ok(Saved::Changed);
    }
    if text == base {
        return Ok(Saved::Saved);
    }
    leaf.replace(text).map_err(|e| format!("{rel}: {e}"))
}

/// An open file in a worktree, with the handle of the folder that holds it.
struct Leaf<'a> {
    rel: &'a str,
    dir: File,
    name: CString,
    file: File,
    meta: Metadata,
}

impl<'a> Leaf<'a> {
    fn open(root: &Path, rel: &'a str) -> Result<Leaf<'a>, String> {
        let outside = || format!("{rel} is not a path inside the worktree");
        let mut names = Vec::new();
        for part in Path::new(rel).components() {
            let Component::Normal(name) = part else { return Err(outside()) };
            names.push(c_name(name).ok_or_else(outside)?);
        }
        let name = names.pop().ok_or_else(outside)?;

        let mut dir = File::options()
            .read(true)
            .custom_flags(libc::O_DIRECTORY | libc::O_NOFOLLOW)
            .open(root)
            .map_err(|e| format!("{rel}: {e}"))?;
        for folder in &names {
            dir = open_at(&dir, folder, libc::O_RDONLY | libc::O_DIRECTORY, 0)
                .map_err(|e| why(&dir, folder, rel, e))?;
        }
        // Without blocking, so a pipe with no writer is refused below, not waited on.
        let file = open_at(&dir, &name, libc::O_RDONLY | libc::O_NONBLOCK, 0)
            .map_err(|e| why(&dir, &name, rel, e))?;
        let meta = file.metadata().map_err(|e| format!("{rel}: {e}"))?;
        if !meta.is_file() {
            return Err(format!("{rel} is not a file"));
        }
        Ok(Leaf { rel, dir, name, file, meta })
    }

    fn bytes(&self) -> Result<Vec<u8>, String> {
        let mut bytes = Vec::new();
        let read = (&self.file).take(MAX_BYTES + 1).read_to_end(&mut bytes);
        read.map_err(|e| format!("{}: {e}", self.rel))?;
        if bytes.len() as u64 > MAX_BYTES {
            return Err("too large to preview".into());
        }
        Ok(bytes)
    }

    fn replace(&self, text: &str) -> io::Result<Saved> {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let tmp = CString::new(format!(".fleetor-{}-{n}.tmp", std::process::id()))?;
        let flags = libc::O_WRONLY | libc::O_CREAT | libc::O_EXCL;
        let mut file = open_at(&self.dir, &tmp, flags, 0o600)?;
        let written = io::copy(&mut text.as_bytes(), &mut file)
            // SAFETY: `file` is open for this call.
            .and_then(|_| done(unsafe { libc::fchmod(file.as_raw_fd(), self.mode()) }))
            .and_then(|()| file.sync_all());
        // The agent may have written since the read: the last look before the rename.
        let outcome = written.and_then(|()| match self.unchanged()? {
            false => Ok(Saved::Changed),
            true => {
                let dir = self.dir.as_raw_fd();
                // SAFETY: both names are C strings and `dir` is open for this call.
                done(unsafe { libc::renameat(dir, tmp.as_ptr(), dir, self.name.as_ptr()) })?;
                Ok(Saved::Saved)
            }
        });
        if !matches!(outcome, Ok(Saved::Saved)) {
            // SAFETY: as above.
            unsafe { libc::unlinkat(self.dir.as_raw_fd(), tmp.as_ptr(), 0) };
        }
        outcome
    }

    /// The permission bits only: never set-user-id or set-group-id.
    fn mode(&self) -> libc::mode_t {
        (self.meta.mode() & 0o777) as libc::mode_t
    }

    /// Does the name still hold the file that was read, as it was read?
    fn unchanged(&self) -> io::Result<bool> {
        let now = match open_at(&self.dir, &self.name, libc::O_RDONLY | libc::O_NONBLOCK, 0) {
            Ok(file) => file.metadata()?,
            Err(_) => return Ok(false),
        };
        let mark = |m: &Metadata| {
            (m.dev(), m.ino(), m.size(), m.mtime(), m.mtime_nsec(), m.ctime(), m.ctime_nsec())
        };
        Ok(mark(&now) == mark(&self.meta))
    }
}

fn c_name(name: &OsStr) -> Option<CString> {
    CString::new(name.as_bytes()).ok()
}

fn done(code: libc::c_int) -> io::Result<()> {
    if code == 0 {
        Ok(())
    } else {
        Err(io::Error::last_os_error())
    }
}

/// `name` inside `dir`, never through a link.
fn open_at(dir: &File, name: &CString, flags: libc::c_int, mode: u32) -> io::Result<File> {
    let flags = flags | libc::O_NOFOLLOW | libc::O_CLOEXEC;
    // SAFETY: `dir` is open and `name` is a C string for this call; the returned
    // descriptor is owned by nothing else.
    unsafe {
        let fd = libc::openat(dir.as_raw_fd(), name.as_ptr(), flags, mode as libc::c_uint);
        if fd < 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(File::from_raw_fd(fd))
    }
}

/// Why `name` did not open, naming a link as one.
fn why(dir: &File, name: &CString, rel: &str, e: io::Error) -> String {
    let link = {
        // SAFETY: `stat` is plain data the call fills; `dir` and `name` are valid.
        unsafe {
            let mut stat: libc::stat = std::mem::zeroed();
            let flags = libc::AT_SYMLINK_NOFOLLOW;
            libc::fstatat(dir.as_raw_fd(), name.as_ptr(), &mut stat, flags) == 0
                && stat.st_mode & libc::S_IFMT == libc::S_IFLNK
        }
    };
    if link {
        format!("{rel} goes through a link, which the viewer does not follow")
    } else if e.kind() == io::ErrorKind::NotFound {
        format!("{rel} was moved or deleted")
    } else {
        format!("{rel}: {e}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> std::path::PathBuf {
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

    #[test]
    fn a_save_replaces_the_text_and_keeps_every_byte_and_bit() {
        use std::os::unix::fs::PermissionsExt;
        let root = scratch("save");
        let at = root.join("docs/a.md");
        std::fs::write(&at, "one\r\ntwo  \nthree").unwrap();
        std::fs::set_permissions(&at, std::fs::Permissions::from_mode(0o4755)).unwrap();
        let saved = save(&root, "docs/a.md", "one\r\ntwo  \nthree", "one\r\nTWO  \nthree");
        assert_eq!(saved, Ok(Saved::Saved));
        assert_eq!(std::fs::read(&at).unwrap(), b"one\r\nTWO  \nthree");
        assert_eq!(std::fs::metadata(&at).unwrap().mode() & 0o7777, 0o755);
        assert_eq!(std::fs::read_dir(root.join("docs")).unwrap().count(), 1, "no temp file left");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn an_unchanged_text_is_not_written() {
        let root = scratch("same");
        std::fs::write(root.join("a.md"), "same").unwrap();
        let before = std::fs::metadata(root.join("a.md")).unwrap();
        assert_eq!(save(&root, "a.md", "same", "same"), Ok(Saved::Saved));
        let after = std::fs::metadata(root.join("a.md")).unwrap();
        assert_eq!((before.ino(), before.mtime_nsec()), (after.ino(), after.mtime_nsec()));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_file_that_changed_since_is_a_conflict_and_is_left_alone() {
        let root = scratch("conflict");
        std::fs::write(root.join("a.md"), "theirs").unwrap();
        assert_eq!(save(&root, "a.md", "base", "mine"), Ok(Saved::Changed));
        assert_eq!(std::fs::read_to_string(root.join("a.md")).unwrap(), "theirs");
        std::fs::remove_file(root.join("a.md")).unwrap();
        assert!(save(&root, "a.md", "base", "mine").unwrap_err().contains("moved or deleted"));
        assert!(!root.join("a.md").exists());

        // Written between the read and the rename.
        std::fs::write(root.join("a.md"), "base").unwrap();
        let leaf = Leaf::open(&root, "a.md").unwrap();
        std::fs::write(root.join("a.md"), "late").unwrap();
        assert_eq!(leaf.replace("mine").unwrap(), Saved::Changed);
        assert_eq!(std::fs::read_to_string(root.join("a.md")).unwrap(), "late");
        assert_eq!(std::fs::read_dir(&root).unwrap().count(), 2, "docs/ and a.md");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_save_never_leaves_the_worktree_or_follows_a_link() {
        use std::os::unix::fs::symlink;
        let root = scratch("save-in");
        let outside = scratch("save-out");
        let secret = outside.join("secret.md");
        std::fs::write(&secret, "secret").unwrap();
        symlink(&secret, root.join("link.md")).unwrap();
        symlink(&outside, root.join("out")).unwrap();
        symlink(outside.join("new.md"), root.join("dangling.md")).unwrap();
        let try_save = |rel: &str| save(&root, rel, "secret", "mine").unwrap_err();
        assert!(try_save("link.md").contains("link"));
        assert!(try_save("dangling.md").contains("link"));
        assert!(try_save("out/secret.md").contains("link"));
        let up = format!("../{}/secret.md", outside.file_name().unwrap().to_string_lossy());
        assert!(try_save(&up).contains("not a path inside"));
        assert!(try_save(&secret.to_string_lossy()).contains("not a path inside"));
        assert!(try_save("docs/../a.md").contains("not a path inside"));
        assert!(try_save("a\0.md").contains("not a path inside"));
        assert_eq!(std::fs::read_to_string(&secret).unwrap(), "secret");
        assert!(!outside.join("new.md").exists());

        // The folder and then the file become links after the handles are open.
        std::fs::write(root.join("docs/a.md"), "secret").unwrap();
        let leaf = Leaf::open(&root, "docs/a.md").unwrap();
        std::fs::rename(root.join("docs"), root.join("moved")).unwrap();
        symlink(&outside, root.join("docs")).unwrap();
        std::fs::write(outside.join("a.md"), "secret").unwrap();
        assert_eq!(leaf.replace("mine").unwrap(), Saved::Saved);
        assert_eq!(std::fs::read_to_string(outside.join("a.md")).unwrap(), "secret");
        assert_eq!(std::fs::read_to_string(root.join("moved/a.md")).unwrap(), "mine");

        let leaf = Leaf::open(&root, "moved/a.md").unwrap();
        std::fs::remove_file(root.join("moved/a.md")).unwrap();
        symlink(&secret, root.join("moved/a.md")).unwrap();
        assert_eq!(leaf.replace("again").unwrap(), Saved::Changed);
        assert_eq!(std::fs::read_to_string(&secret).unwrap(), "secret");
        let _ = std::fs::remove_dir_all(&root);
        let _ = std::fs::remove_dir_all(&outside);
    }

    #[test]
    fn a_save_takes_only_markdown_files_within_the_size_limit() {
        let root = scratch("save-kind");
        std::fs::write(root.join("a.html"), "x").unwrap();
        std::fs::write(root.join("a.rs"), "x").unwrap();
        std::fs::create_dir(root.join("dir.md")).unwrap();
        assert!(save(&root, "a.html", "x", "y").unwrap_err().contains("not a Markdown"));
        assert!(save(&root, "a.rs", "x", "y").unwrap_err().contains("not a Markdown"));
        assert!(save(&root, "dir.md", "x", "y").unwrap_err().contains("not a file"));

        std::fs::write(root.join("a.md"), "x").unwrap();
        let big = "x".repeat(MAX_BYTES as usize + 1);
        assert!(save(&root, "a.md", "x", &big).unwrap_err().contains("too large"));
        assert_eq!(std::fs::read_to_string(root.join("a.md")).unwrap(), "x");
        std::fs::write(root.join("big.md"), &big).unwrap();
        assert!(save(&root, "big.md", &big, "x").unwrap_err().contains("too large"));

        let pipe = CString::new(root.join("pipe.md").as_os_str().as_bytes()).unwrap();
        // SAFETY: `pipe` is a C string for this call.
        done(unsafe { libc::mkfifo(pipe.as_ptr(), 0o600) }).unwrap();
        assert!(save(&root, "pipe.md", "x", "y").unwrap_err().contains("not a file"));
        let _ = std::fs::remove_dir_all(&root);
    }
}
