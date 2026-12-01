# 12: Integration — the readiness card for fleet/integration

**What to build:** The Integration screen opens with one card about the merge the operator does themselves (D-203): how far `fleet/integration` is ahead of trunk ("7 commits ahead of main"), the tasks it carries with their verdicts (met by whom; coral for merged with no verdict or not met), and whether it merges into trunk cleanly or "conflicts with main in src/parser.rs" (predicted with the existing quarantined merge-tree, D-183). Read-only (D-180). Trunk unknown (detached HEAD) and no integration branch each have their own plain message.

Match **mock 4, top**, and the conflict card in **mock 5**.

**Blocked by:** 02.

**Status:** done

- [x] Tested against a scratch repo: clean, conflicting, nothing ahead, no integration branch, detached HEAD.
- [x] The target repo's object count is unchanged after a read (existing quarantine assertion extended).
- [x] Matches mocks 4–5 card, both themes.
- [x] Definition of done.

## How it landed

`fleet_integration` gains `integration_vs_trunk` and `trunk_merge` (the quarantined merge-tree, D-183, trunk tip vs integration tip); the card reads clean, conflict with file, or a plain line for no branch / detached HEAD / nothing ahead. Hashes, branches and paths on this screen are mono; the old table sits below unchanged for ticket 13; shoot variants with `SHOT_QUERY='&integration=conflict|level|detached|none'`.
