# 12: Integration — the readiness card for fleet/integration

**What to build:** The Integration screen opens with one card about the merge the operator does themselves (D-203): how far `fleet/integration` is ahead of trunk ("7 commits ahead of main"), the tasks it carries with their verdicts (met by whom; coral for merged with no verdict or not met), and whether it merges into trunk cleanly or "conflicts with main in src/parser.rs" (predicted with the existing quarantined merge-tree, D-183). Read-only (D-180). Trunk unknown (detached HEAD) and no integration branch each have their own plain message.

Match **mock 4, top**, and the conflict card in **mock 5**.

**Blocked by:** 02.

**Status:** ready-for-agent

- [ ] Tested against a scratch repo: clean, conflicting, nothing ahead, no integration branch, detached HEAD.
- [ ] The target repo's object count is unchanged after a read (existing quarantine assertion extended).
- [ ] Matches mocks 4–5 card, both themes.
- [ ] Definition of done.
