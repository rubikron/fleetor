//! Needs-you items (D-380, `docs/notes/needs-you.md`): what waits on the operator.
//! Logged items live as raised / resolved / withdrawn lines; an item is open from
//! its last `raised` until a `resolved` or `withdrawn` for its key.

use serde::{Deserialize, Serialize};

use crate::pane::PaneId;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Trigger,
    Limit,
    Pane,
    Prompt,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Choice {
    pub id: String,
    pub label: String,
    /// Pre-filled into the orch composer when picked; never sent by the app.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub draft: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "to", rename_all = "snake_case")]
pub enum Link {
    Terminal {
        seat: PaneId,
    },
    Task {
        number: u64,
    },
    Order {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        section: Option<String>,
    },
    Review,
    /// The handover a moved worker started from (D-508).
    Handover {
        seat: PaneId,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Item {
    pub key: String,
    pub kind: Kind,
    pub seat: Option<PaneId>,
    pub text: String,
    #[serde(default)]
    pub ask: Option<String>,
    #[serde(default)]
    pub choices: Vec<Choice>,
    #[serde(default)]
    pub link: Option<Link>,
    pub raised_ms: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "event", rename_all = "snake_case")]
pub enum Line {
    Raised { at: u64, item: Item },
    Resolved { at: u64, key: String, choice: String, note: Option<String> },
    Withdrawn { at: u64, key: String },
}

/// The open items after `lines`, oldest raise first.
pub fn open_items(lines: impl IntoIterator<Item = Line>) -> Vec<Item> {
    let mut open: Vec<Item> = Vec::new();
    for line in lines {
        match line {
            Line::Raised { item, .. } => {
                open.retain(|i| i.key != item.key);
                open.push(item);
            }
            Line::Resolved { key, .. } | Line::Withdrawn { key, .. } => {
                open.retain(|i| i.key != key)
            }
        }
    }
    open
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(key: &str, text: &str) -> Item {
        Item {
            key: key.into(),
            kind: Kind::Limit,
            seat: None,
            text: text.into(),
            ask: None,
            choices: vec![Choice {
                id: "raise-60".into(),
                label: "Raise to $60".into(),
                draft: None,
            }],
            link: None,
            raised_ms: 1,
        }
    }

    #[test]
    fn an_item_is_open_from_its_last_raise_until_resolved_or_withdrawn() {
        let lines = vec![
            Line::Raised { at: 1, item: item("limit:spend", "$40 of $40") },
            Line::Raised { at: 2, item: item("amend:3", "amendment 3") },
            Line::Raised { at: 3, item: item("limit:spend", "$60 of $60") },
            Line::Withdrawn { at: 4, key: "amend:3".into() },
        ];
        let open = open_items(lines.clone());
        assert_eq!(open.len(), 1, "a re-raise must not add a second item");
        assert_eq!(open[0].text, "$60 of $60", "a re-raise replaces the text");
        let mut more = lines;
        more.push(Line::Resolved {
            at: 5,
            key: "limit:spend".into(),
            choice: "raise-60".into(),
            note: None,
        });
        assert!(open_items(more).is_empty());
    }

    #[test]
    fn lines_spell_the_contracts_json() {
        let raised = Line::Raised {
            at: 7,
            item: Item {
                link: Some(Link::Terminal { seat: PaneId::Worker(2) }),
                seat: Some(PaneId::Worker(2)),
                ..item("k", "t")
            },
        };
        let json = serde_json::to_value(&raised).unwrap();
        assert_eq!(json["event"], "raised");
        assert_eq!(json["item"]["kind"], "limit");
        assert_eq!(json["item"]["link"]["to"], "terminal");
        assert_eq!(json["item"]["link"]["seat"], "worker-2");
        assert_eq!(json["item"]["seat"], "worker-2");
        assert!(json["item"]["choices"][0].get("draft").is_none());
        let back: Line = serde_json::from_value(json).unwrap();
        assert_eq!(back, raised);
    }
}
