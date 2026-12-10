//! A Finder-launched app has no terminal, so its stderr goes to a file testers can attach (D-243).

use std::fs::{self, OpenOptions};
use std::io::{IsTerminal, Write};
use std::os::fd::AsRawFd;
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};

const ROTATE_AT: u64 = 2 * 1024 * 1024;

pub fn path(shell: &Path) -> PathBuf {
    shell.join("logs/fleetor.log")
}

/// Points stderr, panics included, at `<shell>/logs/fleetor.log` unless stderr is a terminal.
pub fn redirect_stderr(shell: &Path) {
    if std::io::stderr().is_terminal() {
        return;
    }
    if let Err(why) = open_onto_stderr(&path(shell)) {
        eprintln!("fleetor: no log file: {why}");
    }
}

fn open_onto_stderr(file: &Path) -> std::io::Result<()> {
    fs::create_dir_all(file.parent().unwrap())?;
    if fs::metadata(file).map(|m| m.len() > ROTATE_AT).unwrap_or(false) {
        fs::rename(file, file.with_extension("log.1"))?;
    }
    let mut log = OpenOptions::new().create(true).append(true).mode(0o600).open(file)?;
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    writeln!(log, "--- fLeetor {} started, unix time {secs}", env!("CARGO_PKG_VERSION"))?;
    if unsafe { libc::dup2(log.as_raw_fd(), libc::STDERR_FILENO) } < 0 {
        return Err(std::io::Error::last_os_error());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_log_rotates_once_past_its_cap_and_is_private() {
        let dir = std::env::temp_dir().join(format!("app-log-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let file = path(&dir);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(&file, vec![b'x'; ROTATE_AT as usize + 1]).unwrap();

        let saved = unsafe { libc::dup(libc::STDERR_FILENO) };
        open_onto_stderr(&file).unwrap();
        writeln!(std::io::stderr(), "hello from the test").unwrap();
        unsafe { libc::dup2(saved, libc::STDERR_FILENO) };

        use std::os::unix::fs::PermissionsExt;
        assert_eq!(fs::metadata(&file).unwrap().permissions().mode() & 0o777, 0o600);
        assert!(fs::read_to_string(&file).unwrap().contains("hello from the test"));
        assert_eq!(fs::metadata(file.with_extension("log.1")).unwrap().len(), ROTATE_AT + 1);
        let _ = fs::remove_dir_all(&dir);
    }
}
