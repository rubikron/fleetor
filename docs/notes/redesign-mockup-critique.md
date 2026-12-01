# Redesign mockup: readability critique

The mockup has the right content but no hierarchy, so everything reads at one volume. The Scoreboard is the worst case: it is a grid of percentages with no shape to look at, which is why it "isn't there".

Sources I read: [NN/g, Data Tables](https://www.nngroup.com/articles/data-tables/); [NN/g, Dashboards and preattentive attributes](https://www.nngroup.com/articles/dashboards-preattentive/); [Refactoring UI, Building your color palette](https://www.refactoringui.com/previews/building-your-color-palette). Stephen Few's "Why Most Dashboards Fail" and his colour PDF would not parse, and a Tufte page returned 404, so I rely on them only through the NN/g summary and do not cite them as read. The interval-overlap point (overlap does not prove "no difference"; non-overlap does show one) comes from search-result snippets (Cornell statistical consulting, Wright et al. 2019, Harvard CARES), not pages I opened; the mockup's "no clear difference" wording already stays on the cautious side of it.

Browser rendering was not available (the Chrome extension was not connected, two tries), so nothing below was checked on screen.

## Prioritised problems

### 1. Scoreboard: quantities are text, so nothing can be compared (Scoreboard, all four mocks)
`78% · 45–94%` repeated in three columns is read digit by digit. NN/g: length and 2D position are the best encodings for quantities, and tables exist to support comparison down a column. Change: confirmed, rework and check gap become dot-and-whisker tracks on a shared 0 to 100% axis (dot = rate, line = Wilson 95% interval), with the rate in bold and the count muted beside it. Where all intervals overlap, a shaded band across the rows shows it and a line says "no clear difference". Rows below n=5 show filled and empty pips, not a rate, so a count cannot be mistaken for a measurement.

### 2. One typeface, one size, one weight (all screens)
Row titles, ids, hints and labels are all 12px mono in similar greys, so there is no entry point. Refactoring UI: most of an interface is grey, so rank text by shade and weight, not by adding more things. NN/g: order columns by importance and keep related ones adjacent. Change: a sans for titles, names and prose; mono kept for ids, hashes, numbers and commands (tabular digits still align). Three text tones: ink for the thing you read first, dim for evidence, mute for context. Column headers drop the tracked all-caps.

### 3. Colour is applied to words, not structure (Tasks, Integration)
`conflict`, `ready` and `stale` are coloured text, outlined chips and five identical dots, so the eye finds no pattern. NN/g: colour works best as a secondary cue reinforcing shape, proximity and grouping, and red/green alone fails 4.5% of viewers. Refactoring UI: semantic colours sparingly. Change: a state is a filled pill with a glyph (shape) plus the word. Rows that need you get a coral left edge and a faint wash, waiting rows a gold edge, quiet rows nothing. The stage strip becomes a segmented progress track: reached stages are inked, the current one is bold, a failed one is coral.

### 4. Task rows pack four ideas into one cell (Tasks)
Title, goal crumb, event text and stage strip sit in one 12px block, and the right column holds two unrelated chips. Change: row has three tiers (title, then crumb and event in mute, then the strip), owner and alerts get their own fixed columns, padding rises from 9px to 14px. NN/g: light row borders and spacing help users keep their place.

### 5. Integration reads as one long sentence per branch (Integration)
`worker-3 · #8 · 2 ahead · exit 0 @ 41d7abe · met by worker-1 · conflicts…` joins six facts with dots. Change: columns for state pill, branch and task, ahead count, and receipt hash, with the one-line reason on its own muted second line. Readiness card leads with a large verdict and glyph. Problems still sort first.

### 6. Example data disagrees with itself (Tasks, Integration, Scoreboard)
- #5: Tasks says review "not met", Integration said "merged with no verdict". Fixed: #5 is not in `fleet/integration` (the review failed, so it has not landed).
- Card listed `#2 notes/ directory` and `#3 trailing commas`; Tasks has #3 as the notes task and #6 as trailing commas. Fixed.
- #7: Tasks says no verdict from worker-4, Integration said "ready, met by worker-4". Fixed: #7 is `waiting on review`; #10 is the `ready` row.
- Drill-in for claude/sonnet listed #5 (owned by opus) and a #12 that clashes with the cursor excerpt's #12. Fixed: drill-in uses sonnet-owned tasks; the cursor excerpt is now #13.

### 7. Task page: every timeline event weighs the same (Task page)
A fleet message and a verdict look alike. Change: verdicts and receipts stay boxed and prominent, messages and commits are a single muted line, the approximate actions line is the quietest. Criteria rows get a pass/fail/not-yet glyph and drop all-caps kind labels. Sidebar keys go muted, values sans.

### 8. Start gate hint is invisible (Start gate)
A 11px muted line under the picker. Change: the enough-data variant gets a mini whisker beside the count; small n shows pips; none stays plain text.

## Needs sign-off

1. **D-119 (all SF Mono except agent prose).** The mock windows now use the system sans for titles, names, labels and prose, and SF Mono for ids, hashes, numbers, times and commands. Reason: a mono at one size gives no hierarchy, and tabular digits are kept where alignment matters.
2. **Warm theme tones.** Added tinted washes (a 10 to 14% mix of coral, gold and green over the surface) for pill and row backgrounds. Same hues, no blue. Reason: filled shapes read faster than coloured words.
3. **Gold and green as Scoreboard measure colours.** Confirmed uses green, rework gold, check gap neutral ink, so the three whisker columns differ at a glance. Coral stays reserved for attention and never appears in the Scoreboard. Reason: green and gold already carry "met" and "awareness"; risk is that gold on rework reads as a warning, so say if you would rather have all three in neutral ink.
4. **Receipt waiting on a verdict is gold, not coral** (Tasks #7). It was a coral flag; nobody needs the operator there, so it is awareness. Coral is now only conflict, stale receipt and a failed review.

## Unchanged operator decisions
All items on the "must not change" list are kept as written, including tab names, the stage strip words, the six state words, the n=5 rule with Wilson 95%, one-column sorting, and the honesty rules.
