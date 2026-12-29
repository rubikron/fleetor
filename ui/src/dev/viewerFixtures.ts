import type { DocEntry, ViewerSource } from "../viewer/api";

// The script and image prove the frame: with D-347's sandbox neither runs nor loads.
const diagram = `<!doctype html>
<style>
  body { margin: 16px; font: 14px system-ui, sans-serif; color: #2b2318; }
  h5 { margin: 0 0 12px; font-size: 16px; }
  .flow { display: flex; flex-wrap: wrap; align-items: center; gap: 8px; }
  .box { border: 1.5px solid #2b2318; border-radius: 6px; padding: 6px 10px; background: #fff; }
  .hl { border-color: #93691f; }
</style>
<h5>Large export flow</h5>
<div class="flow">
  <span class="box">useReportRows</span>→<span class="box hl">chunk 5k rows</span>→<span class="box hl">Web Worker: unparse</span>→<span class="box">Blob stream</span>→<span class="box">download</span>
</div>
<p>Highlighted: new in block 3. Main thread only receives progress events.</p>
<p id="js">scripts: off</p>
<img src="http://127.0.0.1:9/x" alt="">
<script>document.getElementById("js").textContent = "scripts: RAN"; location.href = "http://127.0.0.1:9/nav";</script>`;

const notes = `# Redis store: fallback plan

CI has no Redis, so \`limit::store\` tests fail at connect. Two options:

- Run Redis as a CI service (needs the operator).
- Use the in-memory store behind \`LIMIT_BACKEND=memory\`.

## Proposed check

\`\`\`sh
LIMIT_BACKEND=memory cargo test limit::store
\`\`\`

The Redis path stays covered by the nightly job.
`;

const everyMark = `# Every mark

A paragraph with **bold**, *italic*, ~~struck~~ and \`code\`, a [link](https://example.com/a) and
<https://example.com/b>. This line was wrapped by hand, so it
reads as one paragraph.

## Lists

- first
- second, which is long enough to wrap onto another line in a narrow panel and shows the hanging indent
  - nested
    - deeper
- [ ] to do
- [x] done

1. one
2. two
   - Check: \`npm test\`

> A quoted line,
> and the next.

### A table

| Stage | Owner | Took |
| :--- | --- | ---: |
| Install | **worker-1** | 4 min |
| First launch | \`worker-2\` | |

\`\`\`sh
npm run build

cargo test
\`\`\`

---

![an image is its text](https://example.com/x.png) and <b>HTML stays text</b> &amp; so on.
`;

const ago = (minutes: number) => Date.now() - minutes * 60_000;

type Files = Record<string, { entry: DocEntry; text: string }>;

/// A worktree in memory. `write` is what an agent in it would do.
export type SampleWorktree = ViewerSource & { write(path: string, text: string): void };

const worktree = (docs: [path: string, minutes: number, text: string][]): SampleWorktree => {
  const files: Files = Object.fromEntries(
    docs.map(([path, minutes, text]) => {
      const kind = path.endsWith(".html") ? "html" : "md";
      return [path, { entry: { path, kind, modified_ms: ago(minutes), size: text.length }, text }];
    }),
  );
  const write = (path: string, text: string) => {
    const kind = path.endsWith(".html") ? "html" : "md";
    files[path] = { entry: { path, kind, modified_ms: Date.now(), size: text.length }, text };
  };
  return {
    list: async () => Object.values(files).map((f) => f.entry).sort((a, b) => b.modified_ms - a.modified_ms),
    read: async (_pane, path) => files[path].text,
    save: async (_pane, path, base, text) => {
      if (files[path].text !== base) return "changed";
      if (text !== base) write(path, text);
      return "saved";
    },
    write,
  };
};

const two: [string, number, string][] = [
  ["notes/redis-store.md", 2, notes],
  ["design/limiter.html", 9, diagram],
];

export const viewerFixtures: Record<"two files" | "many files" | "every mark" | "empty", SampleWorktree> = {
  "two files": worktree(two),
  "many files": worktree([
    ...two,
    ["docs/notes/rate-limit/token-bucket-decisions.md", 40, notes],
    ["design/quota-headers.html", 90, diagram],
    ["README.md", 3 * 1440, "# gateway\n\nSee [the docs](https://example.com) for setup."],
  ]),
  "every mark": worktree([["docs/every-mark.md", 1, everyMark]]),
  empty: worktree([]),
};
