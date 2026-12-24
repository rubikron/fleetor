//! Standing orders (WP-45, D-404): findings the operator accepted, kept per
//! project and read into the next order's `standing_orders` by S3.

use std::path::{Path, PathBuf};

pub use fleetor_core::standing_orders::{Entry, StandingOrder};
use fleetor_core::standing_orders::{File, FILE};

use crate::placement::Layout;

pub fn path(layout: &Layout, target: &Path) -> PathBuf {
    layout.target_dir(target).join(FILE)
}

fn read(file: &Path) -> Result<File, String> {
    match std::fs::read_to_string(file) {
        Ok(text) => fleetor_core::standing_orders::parse(&text)
            .map_err(|e| format!("{}: {e}", file.display())),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(File::default()),
        Err(e) => Err(format!("{}: {e}", file.display())),
    }
}

fn write(file: &Path, f: &File) -> Result<(), String> {
    if let Some(dir) = file.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    let text = serde_json::to_string_pretty(f).map_err(|e| e.to_string())?;
    crate::safe_write::replace_private(file, text)
}

fn now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as i64)
}

/// Every entry, retired ones included, oldest first.
pub fn all(layout: &Layout, target: &Path) -> Result<Vec<Entry>, String> {
    Ok(read(&path(layout, target))?.orders)
}

/// The entries the next order includes. A missing or unreadable file gives none.
pub fn active(layout: &Layout, target: &Path) -> Vec<StandingOrder> {
    read(&path(layout, target))
        .map(|f| fleetor_core::standing_orders::active(&f))
        .unwrap_or_default()
}

pub fn add(
    layout: &Layout,
    target: &Path,
    text: &str,
    check: Option<&str>,
    from_run: &str,
) -> Result<Entry, String> {
    let text = text.trim();
    if text.is_empty() {
        return Err("a standing order needs some text".into());
    }
    let file = path(layout, target);
    let mut f = read(&file)?;
    let at = now();
    let entry = Entry {
        id: format!("so-{at}-{}", f.orders.len()),
        text: text.to_string(),
        check: check.map(str::trim).filter(|c| !c.is_empty()).map(str::to_string),
        from_run: from_run.to_string(),
        at,
        retired_at: None,
    };
    f.orders.push(entry.clone());
    write(&file, &f)?;
    Ok(entry)
}

pub fn retire(layout: &Layout, target: &Path, id: &str) -> Result<(), String> {
    let file = path(layout, target);
    let mut f = read(&file)?;
    let entry = f
        .orders
        .iter_mut()
        .find(|e| e.id == id)
        .ok_or_else(|| format!("no standing order {id}"))?;
    if entry.retired_at.is_none() {
        entry.retired_at = Some(now());
    }
    write(&file, &f)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    fn scratch() -> (Layout, PathBuf) {
        let root = std::env::temp_dir().join(format!(
            "fleetor-so-{}-{}",
            std::process::id(),
            fleetor_core::ids::new_id("t")
        ));
        let target = root.join("repo");
        std::fs::create_dir_all(&target).unwrap();
        (Layout::under(root.join("fleetor")), target)
    }

    #[test]
    fn a_saved_order_round_trips_into_the_next_orders_list_and_retire_drops_it() {
        let (layout, target) = scratch();
        assert!(active(&layout, &target).is_empty(), "no file means no standing orders");
        let a =
            add(&layout, &target, " Run the suite before fleet done. ", Some("cargo test"), "r1")
                .unwrap();
        add(&layout, &target, "Post a note when quiet for 20 m.", Some("  "), "r1").unwrap();
        assert_eq!(
            active(&layout, &target),
            vec![
                StandingOrder {
                    text: "Run the suite before fleet done.".into(),
                    check: Some("cargo test".into()),
                    from_run: Some("r1".into())
                },
                StandingOrder {
                    text: "Post a note when quiet for 20 m.".into(),
                    check: None,
                    from_run: Some("r1".into())
                },
            ]
        );
        retire(&layout, &target, &a.id).unwrap();
        assert_eq!(active(&layout, &target).len(), 1);
        assert_eq!(all(&layout, &target).unwrap().len(), 2, "retire keeps the record");

        let file = path(&layout, &target);
        assert!(file.starts_with(layout.target_dir(&target)));
        assert_eq!(std::fs::metadata(&file).unwrap().permissions().mode() & 0o777, 0o600);
    }

    #[test]
    fn empty_text_and_an_unknown_id_are_refused() {
        let (layout, target) = scratch();
        assert!(add(&layout, &target, "  ", None, "r1").is_err());
        assert!(retire(&layout, &target, "so-nope").is_err());
    }
}
