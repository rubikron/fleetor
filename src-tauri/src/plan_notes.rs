//! What orch is told about plan limits (D-513): once when a worker's runs out, once when it
//! resets. The one thing fleetor says to an agent by itself (D-110, amended).

use std::collections::BTreeMap;

use fleetor_core::pane::PaneId;

/// One live seat at one moment.
#[derive(Debug, Clone, PartialEq)]
pub struct Reading {
    pub pane: PaneId,
    pub at_limit: bool,
    pub resets_at_ms: Option<i64>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct Told {
    resets_at_ms: Option<i64>,
    reset: bool,
}

#[derive(Default)]
pub struct Notes(BTreeMap<PaneId, Told>);

/// The harness's own record says "at the limit" until its next turn, so a reset is read
/// from the clock, a minute late to be sure.
const AFTER_RESET_MS: i64 = 60_000;

impl Notes {
    /// The next thing to tell orch, if any. Call [`Notes::told`] once it reached orch.
    pub fn next(&mut self, seats: &[Reading], now_ms: i64) -> Option<Note> {
        let over = |at: Option<i64>| at.is_some_and(|at| now_ms >= at + AFTER_RESET_MS);
        // A seat that moved or works again is forgotten; one that only waited hears of its reset.
        self.0.retain(|pane, told| match seats.iter().find(|s| s.pane == *pane) {
            Some(seat) => seat.at_limit || (!told.reset && over(told.resets_at_ms)),
            None => false,
        });
        // Orch can't read a note while its own limit is out: only its own reset reaches it.
        if let Some(orch) = seats.iter().find(|s| s.pane == PaneId::Orch && s.at_limit) {
            let known = self
                .0
                .entry(PaneId::Orch)
                .or_insert(Told { resets_at_ms: orch.resets_at_ms, reset: false });
            known.resets_at_ms = known.resets_at_ms.or(orch.resets_at_ms);
            if !known.reset {
                return over(known.resets_at_ms).then_some(Note::Reset(PaneId::Orch));
            }
        }
        seats.iter().find_map(|s| match self.0.get(&s.pane) {
            None if !s.at_limit || s.pane == PaneId::Orch => None,
            None => Some(Note::Reached { pane: s.pane, resets_at_ms: s.resets_at_ms }),
            Some(told) if !told.reset && over(told.resets_at_ms) => Some(Note::Reset(s.pane)),
            _ => None,
        })
    }

    pub fn told(&mut self, note: &Note) {
        match *note {
            Note::Reached { pane, resets_at_ms } => {
                self.0.insert(pane, Told { resets_at_ms, reset: false });
            }
            Note::Reset(pane) => {
                if let Some(told) = self.0.get_mut(&pane) {
                    told.reset = true;
                }
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Note {
    Reached { pane: PaneId, resets_at_ms: Option<i64> },
    Reset(PaneId),
}

impl Note {
    /// Whose plan it is: the line reads as that seat's, never as the operator's.
    pub fn pane(&self) -> PaneId {
        match self {
            Note::Reached { pane, .. } | Note::Reset(pane) => *pane,
        }
    }

    pub fn text(&self, now_ms: i64) -> String {
        match self {
            Note::Reached { pane, resets_at_ms } => {
                let slot = pane.to_string().replace("worker-", "");
                let when = resets_at_ms.map(|at| format!(" for another {}", span(at - now_ms)));
                format!(
                    "[limit] {pane}'s plan is used up{}. Keep its work going: `fleet seat move \
                     {slot} --to <harness/model> --reason \"<why>\"`, with a pick from `fleet seat \
                     options` that is not at its limit, then message it. If nothing else can run, \
                     it waits and you hear when the limit resets.",
                    when.unwrap_or_default()
                )
            }
            Note::Reset(PaneId::Orch) => {
                "[limit] Your plan's limit has reset. Carry on where you stopped.".into()
            }
            Note::Reset(pane) => format!(
                "[limit] {pane}'s plan limit has reset. Message it to carry on where it stopped."
            ),
        }
    }
}

fn span(ms: i64) -> String {
    let minutes = ms.max(0) / 60_000 + 1;
    match (minutes / 60, minutes % 60) {
        (0, m) => format!("{m} min"),
        (h, 0) => format!("{h} h"),
        (h, m) => format!("{h} h {m} min"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RESET: i64 = 1_000_000;

    fn seat(pane: PaneId, at_limit: bool) -> Reading {
        Reading { pane, at_limit, resets_at_ms: at_limit.then_some(RESET) }
    }

    fn say(notes: &mut Notes, seats: &[Reading], now: i64) -> Option<Note> {
        let note = notes.next(seats, now)?;
        notes.told(&note);
        Some(note)
    }

    #[test]
    fn orch_hears_of_a_limit_once_and_of_its_reset_once() {
        let mut notes = Notes::default();
        let seats = [seat(PaneId::Orch, false), seat(PaneId::Worker(2), true)];
        let reached = Note::Reached { pane: PaneId::Worker(2), resets_at_ms: Some(RESET) };
        assert_eq!(say(&mut notes, &seats, 0), Some(reached));
        assert_eq!(say(&mut notes, &seats, RESET), None, "a minute late, to be sure");
        let after = RESET + AFTER_RESET_MS;
        assert_eq!(say(&mut notes, &seats, after), Some(Note::Reset(PaneId::Worker(2))));
        assert_eq!(say(&mut notes, &seats, after + 1), None);
    }

    #[test]
    fn a_worker_whose_reading_clears_at_the_reset_is_still_reported() {
        let mut notes = Notes::default();
        assert!(say(&mut notes, &[seat(PaneId::Worker(1), true)], 0).is_some());
        let clear = [seat(PaneId::Worker(1), false)];
        let after = RESET + AFTER_RESET_MS;
        assert_eq!(say(&mut notes, &clear, after), Some(Note::Reset(PaneId::Worker(1))));
        assert_eq!(say(&mut notes, &clear, after + 1), None);
    }

    #[test]
    fn the_note_says_how_long_and_how_to_move_it() {
        let note = Note::Reached { pane: PaneId::Worker(2), resets_at_ms: Some(2 * 3_600_000) };
        let text = note.text(0);
        assert!(text.starts_with("[limit] worker-2's plan is used up for another 2 h 1 min."));
        assert!(text.contains("fleet seat move 2 --to"), "{text}");
    }

    #[test]
    fn a_worker_that_moved_or_works_again_is_forgotten() {
        let mut notes = Notes::default();
        let out = [seat(PaneId::Worker(1), true)];
        assert!(say(&mut notes, &out, 0).is_some());
        assert_eq!(say(&mut notes, &[seat(PaneId::Worker(1), false)], 1), None);
        assert!(say(&mut notes, &out, 2).is_some(), "its next limit is news again");
    }

    #[test]
    fn a_note_orch_did_not_get_is_tried_again() {
        let mut notes = Notes::default();
        let seats = [seat(PaneId::Worker(1), true)];
        assert_eq!(notes.next(&seats, 0), notes.next(&seats, 1));
    }

    #[test]
    fn with_orch_out_too_only_its_own_reset_is_said_then_the_rest() {
        let mut notes = Notes::default();
        let seats = [seat(PaneId::Orch, true), seat(PaneId::Worker(1), true)];
        assert_eq!(say(&mut notes, &seats, 0), None);
        let after = RESET + AFTER_RESET_MS;
        assert_eq!(say(&mut notes, &seats, after), Some(Note::Reset(PaneId::Orch)));
        assert!(matches!(say(&mut notes, &seats, after), Some(Note::Reached { .. })));
    }

    #[test]
    fn a_limit_with_no_known_reset_is_never_called_over() {
        let mut notes = Notes::default();
        let seats = [Reading { pane: PaneId::Worker(1), at_limit: true, resets_at_ms: None }];
        assert!(say(&mut notes, &seats, 0).is_some());
        assert_eq!(say(&mut notes, &seats, i64::MAX / 2), None);
    }
}
