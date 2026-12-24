//! Standing orders (WP-45, D-404): findings the operator accepted, kept per
//! project and read into the next order's `standing_orders` by S3.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::placement::Layout;

const FILE: &str = "standing-orders.json";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Entry {
    pub id: String,
    pub text: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub check: Option<String>,
    pub from_run: String,
    pub at: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub retired_at: Option<i64>,
}

/// What an order carries: S3's `standing_orders[]` shape.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct StandingOrder {
    pub text: String,
    pub check: Option<String>,
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct File {
    orders: Vec<Entry>,
}

pub fn path(layout: &Layout, target: &Path) -> PathBuf {
    layout.target_dir(target).join(FILE)
}

fn read(file: &Path) -> Result<File, String> {
    match std::fs::read_to_string(file) {
        Ok(text) => serde_json::from_str(&text).map_err(|e| format!("{}: {e}", file.display())),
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
    all(layout, target)
        .unwrap_or_default()
        .into_iter()
        .filter(|e| e.retired_at.is_none())
        .map(|e| StandingOrder { text: e.text, check: e.check })
        .collect()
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
                    check: Some("cargo test".into())
                },
                StandingOrder { text: "Post a note when quiet for 20 m.".into(), check: None },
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
