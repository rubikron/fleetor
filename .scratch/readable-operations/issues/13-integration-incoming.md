# 13: Integration — incoming worker branches, one state each

**What to build:** Below the readiness card, "Incoming" lists each worker branch with one leading state (D-203): `conflict`, `receipt stale` (commits after the receipt), `waiting on review`, `ready` (met, receipt at the tip, predicted clean), `merged`, `nothing to land` — then the branch, ahead count and commit in columns, and the reason on its own line (`worker-2 · #7 · exit 0 @ 9c1e2a · met by worker-4 · clean against integration`). Conflict and receipt stale sort first. Replaces today's 7-column table.

Match **mock 4, bottom**, and every row state in **mock 5**.

**Blocked by:** 12.

**Status:** ready-for-agent

- [ ] The state is a pure function of the facts already read, unit-tested for each of the six states and their precedence.
- [ ] Sort order tested.
- [ ] Matches mocks 4–5 rows, both themes.
- [ ] Definition of done.
