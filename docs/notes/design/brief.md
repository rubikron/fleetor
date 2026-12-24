# Design brief: the launch screens

fLeetor gets one visual system for the app and its website: calm by default, with colour and motion kept for the moments that need the operator. This page fixes who the screens are for, what each screen is for, the principles and the constraints. Wireframes, style tiles, tokens and mockups in this folder all answer to it (D-258).

## The user

A developer on a Mac who already runs two or three coding agents by hand (Claude Code, codex, opencode) on their own plans. They are comfortable in a terminal, read diffs for a living, and are tired of checking whether "done" means done. They want to hand over a goal, be asked only when needed, and read evidence afterwards.

## Screen jobs

Each screen has things to consume, things to act on, and things it deliberately does not do (the D-254 pattern).

| Screen (owner) | Consume | Act | Not here |
|---|---|---|---|
| First launch (S4) | folder, one collapsed fleet line | pick folder, Start; "change" for seats, network and limits | model pickers by default, settings, history |
| Ideation (S3) | orch's conversation, the live order | send the goal as the first message, talk to orch, write the intent, Approve, Shelve | worker terminals, tasks, diffs |
| Running overview (S5) | needs-you, goal progress, one row per seat, who talks to whom | message orch, resolve needs-you, drill in, stop | live scrolling terminals, interrupts, the full feed, diffs, model picking, settings |
| After-run review (S6) | order against outcome, receipts, rework, interventions, open blocks, failure modes | accept a finding as a standing order, land to trunk | grades, agent-written verdicts |
| Returning home (S8) | last-run card (goal, handoff, counts, seats), history | Continue this goal, New goal, read the review | run controls, stats |

## Principles

1. **Calm by default.** A run that needs nothing looks quiet. Warm neutrals carry almost every pixel.
2. **Colour and motion mean "needs you".** Coral is needed now and gold is worth knowing. Passed states (stage strip, receipt chips, Integration) are ink, not green (D-382). Nothing else is coloured. Motion appears only when something starts needing the operator, and as feedback to their own input.
3. **Visible, not inferred.** Who works on what, who talks to whom and what blocks what are shown, not left for the operator to reconstruct.
4. **Two depths and a rail.** The canvas (orch plus order or overview) with panels beside it; a drill-in opens full view in the workspace, with ← and Esc to go back (D-384). A slim rail holds the current project and its runs.
5. **Dense where it is read, typeset where it is decided.** Rows, columns and tabular digits borrow the density of IDE tools. The order alone gets a typeset look.
6. **Evidence in mono.** Commands, exit codes, commits, ids and paths are monospaced and copyable; prose never paraphrases them.

## Constraints

- No blue anywhere, terminal colours included (`ui/src/theme.ts` remaps ANSI blue and cyan).
- Sans for names, labels, headings and prose; SF Mono for ids, hashes, numbers, commands and paths (D-208).
- System fonts only: SF Pro, SF Mono, and New York (`ui-serif`) for the order's accents. Nothing bundled.
- Light and dark from one token set; components use token names, never raw values.
- Type sizes in rem against the 18px root, so Cmd+/Cmd- zoom scales everything; hairlines stay in px.
- Motion animates only transform and opacity and honours reduced motion.
- Copy is plain: never "military-grade" or "proven".
