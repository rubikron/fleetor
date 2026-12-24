//! Scout mode (WP-43, D-250): workers read but cannot write until the order is approved.

use std::path::Path;

/// Switch every scout in the live run to build. Called by the order's approve command
/// before it records `OrderApproved` (D-343). Idempotent: a retried approve calls it again.
///
/// `shell` is the run's `_shell` directory. Stub until scout mode lands: nothing is read-only yet.
pub fn switch_to_build(shell: &Path) -> Result<(), String> {
    let _ = shell;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn switch_is_idempotent() {
        let dir = std::env::temp_dir();
        assert!(switch_to_build(&dir).is_ok());
        assert!(switch_to_build(&dir).is_ok());
    }
}
