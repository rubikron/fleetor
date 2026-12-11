//! Temp-and-rename writes that never follow a link a pane planted. The temp is
//! created exclusively under a fresh name, and `rename` replaces a link at the
//! target instead of writing through it.

use std::path::Path;

pub fn replace(path: &Path, bytes: impl AsRef<[u8]>) -> Result<(), String> {
    replace_with_mode(path, bytes.as_ref(), 0o666)
}

/// [`replace`], readable by the owner only (D-244).
pub fn replace_private(path: &Path, bytes: impl AsRef<[u8]>) -> Result<(), String> {
    replace_with_mode(path, bytes.as_ref(), 0o600)
}

fn replace_with_mode(path: &Path, bytes: &[u8], mode: u32) -> Result<(), String> {
    use std::os::unix::fs::OpenOptionsExt;
    let dir = path.parent().ok_or_else(|| format!("{} has no parent", path.display()))?;
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    for attempt in 0..16u128 {
        let tmp = dir.join(format!(".{name}.{}.{}.tmp", std::process::id(), stamp + attempt));
        let mut file =
            match std::fs::OpenOptions::new().append(true).create_new(true).mode(mode).open(&tmp) {
                Ok(file) => file,
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(e) => return Err(format!("create {}: {e}", tmp.display())),
            };
        let written = std::io::copy(&mut &bytes[..], &mut file).and_then(|_| file.sync_all());
        drop(file);
        let installed = written.and_then(|()| std::fs::rename(&tmp, path));
        if let Err(e) = installed {
            let _ = std::fs::remove_file(&tmp);
            return Err(format!("install {}: {e}", path.display()));
        }
        return Ok(());
    }
    Err(format!("no free temp name beside {}", path.display()))
}

/// Copy a regular file onto `to` with [`replace`]'s guarantee.
pub fn copy(from: &Path, to: &Path) -> Result<(), String> {
    let bytes = std::fs::read(from).map_err(|e| format!("read {}: {e}", from.display()))?;
    replace(to, bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(tag: &str) -> std::path::PathBuf {
        let dir =
            std::env::temp_dir().join(format!("fleetor-safe-write-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn a_link_at_the_target_is_replaced_not_written_through() {
        let dir = scratch("target");
        std::fs::write(dir.join("precious"), "keep").unwrap();
        std::os::unix::fs::symlink(dir.join("precious"), dir.join("settings.json")).unwrap();

        replace(&dir.join("settings.json"), "new").unwrap();

        assert_eq!(std::fs::read_to_string(dir.join("precious")).unwrap(), "keep");
        assert_eq!(std::fs::read_to_string(dir.join("settings.json")).unwrap(), "new");
        assert!(!std::fs::symlink_metadata(dir.join("settings.json"))
            .unwrap()
            .file_type()
            .is_symlink());
    }

    #[test]
    fn a_link_at_an_old_fixed_temp_name_is_never_followed() {
        let dir = scratch("old-tmp");
        std::fs::write(dir.join("precious"), "keep").unwrap();
        std::os::unix::fs::symlink(dir.join("precious"), dir.join(".gitconfig.tmp")).unwrap();

        replace(&dir.join(".gitconfig"), "new").unwrap();

        assert_eq!(std::fs::read_to_string(dir.join("precious")).unwrap(), "keep");
        let leftovers = std::fs::read_dir(&dir).unwrap().flatten().filter(|e| {
            let n = e.file_name().to_string_lossy().into_owned();
            n.ends_with(".tmp") && n != ".gitconfig.tmp"
        });
        assert_eq!(leftovers.count(), 0, "a temp file survived");
    }
}
