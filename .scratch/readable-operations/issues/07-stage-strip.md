# 07: The stage strip — where each task stands, up to your trunk

**What to build:** Every task row in By goal, and the task page header, shows a five-step strip `claimed › receipt › review › integration › trunk` (D-201). Steps light as the task reaches them; a not-met review shows as a coral failed step ("review: not met"). `integration` lights when the receipt's commit is an ancestor of `fleet/integration`; `trunk` when it is an ancestor of the target's trunk (trunk resolved as D-182). Checks are read-only git ancestry queries; nothing writes to the repo (D-180). A task with no receipt commit shows the git steps unlit, never guessed.

Match the strip in **mock 0** and **mock 1**; it replaces the bare status word on By goal rows.

**Blocked by:** 02.

**Status:** done

- [x] Ancestry checks tested against a scratch repo: not merged, merged to integration, merged to trunk, squash-merged (reads as not landed — note it), missing commit.
- [x] Tripwire: the strip's code issues no git write (extend D-180's tripwire).
- [x] The strip stays on one line at the mockup's widths.
- [x] Matches mocks 0–1 strip, both themes.
- [x] Definition of done.

## How it landed

`fleet_stage_git` (D-209) answers ancestry for every receipt commit in one read-only call; `StageStrip` replaces the status word on By goal rows and sits under the task page title. Scratch-repo tests cover not merged, integration, trunk, squash (reads not landed), missing commit and detached HEAD; D-180's tripwire now bans more write verbs.
