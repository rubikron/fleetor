# 02: The D-208 look, applied to Tasks · By goal

**What to build:** The app gains the redesign's visual language (D-208) as shared styles, and the existing goal-grouped Tasks list wears it: sans for names, labels, headings and prose; SF Mono kept for ids, hashes, numbers, commands and paths; tinted coral/gold/green status pills with a shape marker; coral or gold left edge on rows that need attention; the spacing of the mockup. Structure and behaviour of the list do not change (D-200 keeps By goal as it is). This is the prefactor every later screen reuses.

Match **mock 1** (By goal). Ignore its stage strip for now — ticket 07 adds it; keep today's status word until then.

**Blocked by:** 01.

**Status:** ready-for-agent

- [ ] Shared tokens for the sans/mono split, the three tinted washes (light and dark), pill and row-edge styles exist once and are used by the By goal list.
- [ ] By goal matches mock 1's hierarchy, spacing and colour in both themes (attach `after` shots beside the mock).
- [ ] No blue anywhere; coral only for problems, gold for awareness (D-208).
- [ ] Other screens are visually unchanged except for the font split (spot-check Home and Feed shots).
- [ ] Render test(s) pin the pill and row-edge markup for a flagged task.
- [ ] Definition of done.
