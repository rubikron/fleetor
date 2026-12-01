//! What the task page timeline shows beside the chain (WP-38, D-202): messages
//! that quote the task and commits on the owner's branch in its window. Reads
//! the run log and git; writes nothing and sits in no message path.

use std::path::Path;
use std::process::Command;

use fleetor_core::event::FleetEvent;
use serde::Serialize;

use crate::placement::harness::Action;

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum Extra {
    Message {
        seq: i64,
        at: i64,
        from: String,
        to: String,
        body: String,
        accepted: bool,
    },
    Commit {
        at: i64,
        by: String,
        hash: String,
        subject: String,
        added: u32,
        removed: u32,
    },
    /// The owner's tool calls in one stretch; `calls` is `None` when the harness's
    /// transcript cannot be read (D-202).
    Actions {
        at: i64,
        by: String,
        harness: String,
        calls: Option<Vec<Action>>,
    },
}

impl Extra {
    pub fn at(&self) -> i64 {
        match self {
            Extra::Message { at, .. } | Extra::Commit { at, .. } | Extra::Actions { at, .. } => *at,
        }
    }
}

/// One `Actions` entry per stretch of `bounds` (sorted, the window's start to its
/// end) that holds a call, each call going to the stretch whose range contains
/// it. With no readable transcript, a single entry at the window's start.
pub fn actions(by: &str, harness: &str, bounds: &[i64], calls: Option<Vec<Action>>) -> Vec<Extra> {
    let (Some(first), Some(last)) = (bounds.first(), bounds.last()) else { return Vec::new() };
    let Some(calls) = calls else {
        return vec![Extra::Actions {
            at: *first,
            by: by.to_string(),
            harness: harness.to_string(),
            calls: None,
        }];
    };
    bounds
        .windows(2)
        .filter_map(|w| {
            let held: Vec<Action> = calls
                .iter()
                .filter(|c| c.at >= w[0] && (c.at < w[1] || (w[1] == *last && c.at == w[1])))
                .cloned()
                .collect();
            (!held.is_empty()).then(|| Extra::Actions {
                at: w[0],
                by: by.to_string(),
                harness: harness.to_string(),
                calls: Some(held),
            })
        })
        .collect()
}

fn word(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_'
}

/// `#n` as a whole token: not inside a word or after another `#`, and not the
/// start of a longer number or word.
pub fn quotes_task(text: &str, n: u64) -> bool {
    let want = n.to_string();
    let bytes = text.as_bytes();
    let mut at = 0;
    while let Some(i) = text[at..].find('#') {
        let hash = at + i;
        let start = hash + 1;
        at = start;
        if hash > 0 && (word(bytes[hash - 1]) || bytes[hash - 1] == b'#') {
            continue;
        }
        let end = start + bytes[start..].iter().take_while(|b| word(**b)).count();
        if text[start..end] == want {
            return true;
        }
    }
    false
}

pub fn messages(log: &[(i64, i64, FleetEvent)], task: u64) -> Vec<Extra> {
    log.iter()
        .filter_map(|(seq, ts, event)| match event {
            FleetEvent::Message { from, to, body, accepted, .. } if quotes_task(body, task) => {
                Some(Extra::Message {
                    seq: *seq,
                    at: *ts,
                    from: from.to_string(),
                    to: to.to_string(),
                    body: body.clone(),
                    accepted: *accepted,
                })
            }
            _ => None,
        })
        .collect()
}

/// Commits on `branch` committed in `[from_ms, to_ms]`, oldest first. Any git
/// failure, including a missing branch, reads as no commits.
pub fn commits(repo: &Path, branch: &str, by: &str, from_ms: i64, to_ms: i64) -> Vec<Extra> {
    let since = format!("--since={}", (from_ms / 1000).saturating_sub(1));
    let until = format!("--until={}", to_ms / 1000 + 1);
    let Ok(out) = Command::new("git")
        .arg("-C")
        .arg(repo)
        .env("GIT_OPTIONAL_LOCKS", "0")
        .args(["log", "--reverse", "--numstat", "--format=%x01%h%x1f%ct%x1f%s", &since, &until])
        .arg(format!("refs/heads/{branch}"))
        .arg("--")
        .output()
    else {
        return Vec::new();
    };
    if !out.status.success() {
        return Vec::new();
    }
    let text = String::from_utf8_lossy(&out.stdout);
    let mut found: Vec<Extra> = Vec::new();
    let mut open = false;
    for line in text.lines() {
        if let Some(head) = line.strip_prefix('\u{1}') {
            open = false;
            let mut f = head.splitn(3, '\u{1f}');
            let (Some(hash), Some(ct), Some(subject)) = (f.next(), f.next(), f.next()) else {
                continue;
            };
            let Ok(ct) = ct.parse::<i64>() else { continue };
            let at = ct * 1000;
            if (from_ms..=to_ms).contains(&at) {
                open = true;
                found.push(Extra::Commit {
                    at,
                    by: by.to_string(),
                    hash: hash.to_string(),
                    subject: subject.to_string(),
                    added: 0,
                    removed: 0,
                });
            }
        } else if let (true, Some(Extra::Commit { added, removed, .. })) = (open, found.last_mut())
        {
            let mut f = line.split('\t');
            *added += f.next().and_then(|n| n.parse::<u32>().ok()).unwrap_or(0);
            *removed += f.next().and_then(|n| n.parse::<u32>().ok()).unwrap_or(0);
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn a_whole_token_matches() {
        for text in ["#5", "take #5 now", "#5, then", "#5.", "(#5)", "see #5", "do #5"] {
            assert!(quotes_task(text, 5), "{text}");
        }
        assert!(quotes_task("start #5", 5) && quotes_task("#5 end", 5));
        assert!(quotes_task("#50 and #5", 5), "a later whole token still matches");
    }

    #[test]
    fn a_longer_number_or_word_or_a_prefixed_hash_does_not() {
        for text in ["#50", "#5a", "#5_x", "##5", "page#5", "a##5", "5", "#", "# 5", "#05", ""] {
            assert!(!quotes_task(text, 5), "{text}");
        }
    }

    fn git(dir: &Path, args: &[&str], date: Option<&str>) {
        let mut cmd = Command::new("git");
        cmd.arg("-C").arg(dir).args(["-c", "commit.gpgsign=false"]).args(args);
        cmd.env("GIT_AUTHOR_NAME", "t").env("GIT_AUTHOR_EMAIL", "t@t");
        cmd.env("GIT_COMMITTER_NAME", "t").env("GIT_COMMITTER_EMAIL", "t@t");
        if let Some(d) = date {
            cmd.env("GIT_AUTHOR_DATE", d).env("GIT_COMMITTER_DATE", d);
        }
        assert!(cmd.output().unwrap().status.success(), "git {args:?}");
    }

    const T: i64 = 1_700_000_000;

    fn commit(dir: &Path, file: &str, body: &str, subject: &str, secs: i64) {
        fs::write(dir.join(file), body).unwrap();
        git(dir, &["add", file], None);
        git(dir, &["commit", "-m", subject], Some(&format!("{secs} +0000")));
    }

    #[test]
    fn commits_inside_the_window_show_and_outside_do_not() {
        let dir = std::env::temp_dir().join(format!("fleetor-timeline-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        git(&dir, &["init", "-q", "-b", "main"], None);
        git(&dir, &["checkout", "-q", "-b", "w1"], None);
        commit(&dir, "a", "1\n", "before", T + 1_000);
        commit(&dir, "b", "1\n2\n", "inside", T + 2_000);
        commit(&dir, "b", "1\n", "inside too", T + 3_000);
        commit(&dir, "c", "x\n", "after", T + 9_000);

        let got = commits(&dir, "w1", "worker-1", (T + 1_500) * 1000, (T + 3_500) * 1000);
        let subjects: Vec<_> = got
            .iter()
            .map(|c| match c {
                Extra::Commit { subject, .. } => subject.as_str(),
                _ => "",
            })
            .collect();
        assert_eq!(subjects, ["inside", "inside too"]);
        let Extra::Commit { added, removed, by, hash, at, .. } = &got[0] else { panic!() };
        assert_eq!((*added, *removed, by.as_str(), *at), (2, 0, "worker-1", (T + 2_000) * 1000));
        assert!((4..=40).contains(&hash.len()));
        let Extra::Commit { added, removed, .. } = &got[1] else { panic!() };
        assert_eq!((*added, *removed), (0, 1));

        assert!(commits(&dir, "no-such-branch", "worker-1", 0, i64::MAX / 2000).is_empty());
        assert!(commits(&dir.join("nope"), "w1", "worker-1", 0, (T + 5_000) * 1000).is_empty());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn only_messages_quoting_the_task_are_kept() {
        use fleetor_core::pane::PaneId;
        let msg = |body: &str| FleetEvent::Message {
            id: "m".into(),
            from: PaneId::Orch,
            to: PaneId::Worker(1),
            body: body.into(),
            group: None,
            accepted: true,
            detail: None,
        };
        let log = vec![(1, 10, msg("take #5")), (2, 20, msg("take #50")), (3, 30, msg("#5."))];
        let got = messages(&log, 5);
        assert_eq!(got.len(), 2);
        assert!(matches!(&got[1], Extra::Message { at: 30, .. }));
    }

    fn call(at: i64, what: &str) -> Action {
        Action { at, tool: "ran".into(), what: what.into() }
    }

    #[test]
    fn each_call_goes_to_the_stretch_holding_it_and_empty_stretches_drop() {
        let calls = vec![call(5, "a"), call(15, "b"), call(20, "c"), call(25, "d"), call(40, "e")];
        let got = actions("worker-1", "claude-code", &[10, 20, 30, 40], Some(calls));
        let held: Vec<_> = got
            .iter()
            .map(|x| match x {
                Extra::Actions { at, calls: Some(c), .. } => {
                    (*at, c.iter().map(|c| c.what.as_str()).collect::<Vec<_>>().join(""))
                }
                _ => panic!("{x:?}"),
            })
            .collect();
        assert_eq!(held, [(10, "b".to_string()), (20, "cd".to_string()), (30, "e".to_string())]);
    }

    #[test]
    fn a_harness_with_no_actions_reader_says_not_available_once_for_the_window() {
        let cursor = crate::placement::harness::by_name("cursor").expect("cursor is registered");
        let calls = cursor.read_actions(&std::env::temp_dir());
        assert_eq!(calls, None);
        let got = actions("worker-4", "cursor", &[10, 20, 30], calls);
        assert_eq!(
            got,
            [Extra::Actions {
                at: 10,
                by: "worker-4".into(),
                harness: "cursor".into(),
                calls: None
            }]
        );
        assert!(actions("worker-1", "claude-code", &[], None).is_empty());
    }
}
