//! Standing orders' file shape (D-404), shared by the shell that writes it and
//! the hub that reads it into the next order. No I/O here.

use serde::{Deserialize, Serialize};

pub const FILE: &str = "standing-orders.json";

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
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StandingOrder {
    pub text: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub check: Option<String>,
    /// The run whose review the operator accepted it from.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from_run: Option<String>,
}

#[derive(Debug, Default, Serialize, Deserialize)]
pub struct File {
    pub orders: Vec<Entry>,
}

pub fn parse(text: &str) -> Result<File, String> {
    serde_json::from_str(text).map_err(|e| e.to_string())
}

pub fn active(file: &File) -> Vec<StandingOrder> {
    file.orders
        .iter()
        .filter(|e| e.retired_at.is_none())
        .map(|e| StandingOrder {
            text: e.text.clone(),
            check: e.check.clone(),
            from_run: Some(e.from_run.clone()),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn retired_entries_stay_out_of_the_next_order() {
        let text = r#"{"orders":[
            {"id":"so-1","text":"Run the suite.","check":"cargo test","from_run":"r1","at":1},
            {"id":"so-2","text":"Old rule.","from_run":"r1","at":2,"retired_at":3}
        ]}"#;
        let f = parse(text).unwrap();
        assert_eq!(
            active(&f),
            vec![StandingOrder {
                text: "Run the suite.".into(),
                check: Some("cargo test".into()),
                from_run: Some("r1".into())
            }]
        );
    }
}
