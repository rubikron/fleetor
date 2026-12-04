# 13: Integration — incoming worker branches, one state each

**What to build:** Below the readiness card, "Incoming" lists each worker branch with one leading state (D-203): `conflict`, `receipt stale` (commits after the receipt), `waiting on review`, `ready` (met, receipt at the tip, predicted clean), `merged`, `nothing to land` — then the branch, ahead count and commit in columns, and the reason on its own line (`worker-2 · #7 · exit 0 @ 9c1e2a · met by worker-4 · clean against integration`). Conflict and receipt stale sort first. Replaces today's 7-column table.

Match **mock 4, bottom**, and every row state in **mock 5**.

**Blocked by:** 12.

**Status:** done

- [x] The state is a pure function of the facts already read, unit-tested for each of the six states and their precedence.
- [x] Sort order tested.
- [x] Matches mocks 4–5 rows, both themes.
- [x] Definition of done.

## How it landed

`incomingState`/`sortIncoming` in `ui/src/fleet/integration.ts` (precedence D-213) replace the 7-column table and the Trunk/Integration/Session block with one-state rows and the "no worker branches" box. Shoot variants with `SHOT_QUERY='&integration=ready|quiet|none'`.
