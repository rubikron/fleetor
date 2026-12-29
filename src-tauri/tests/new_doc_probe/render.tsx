// The probe behind `tests/new_doc.rs` (D-493): which file opens by itself.

import { MAX_NEW, newDoc } from "../../../ui/src/viewer/useDocs";

const doc = (path: string, modified_ms: number, ignored = false) => ({ path, kind: "md" as const, modified_ms, size: 1, ignored });
const seen = new Set(["README.md"]);
const pick = (...files: ReturnType<typeof doc>[]) => newDoc(seen, files)?.path ?? null;

console.log(
  JSON.stringify({
    edited: pick(doc("README.md", 9)),
    written: pick(doc("README.md", 9), doc("plan.md", 5)),
    newest: pick(doc("a.md", 5), doc("b.md", 7), doc("c.md", 6)),
    ignored: pick(doc("coverage/index.html", 9, true)),
    checkout: pick(...Array.from({ length: MAX_NEW + 1 }, (_, n) => doc(`${n}.md`, n))),
  }),
);
