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

const notes = `# Export notes

Rows are chunked through a worker thread, then streamed to a \`Blob\`.

## Open items

- Progress events every 5k rows
- Cancel button
- Excel BOM

## Writer

\`\`\`ts
for (const chunk of chunks(rows, 5000)) {
  worker.postMessage(chunk);
}
\`\`\`
`;

const ago = (minutes: number) => Date.now() - minutes * 60_000;

const files: Record<string, { entry: DocEntry; text: string }> = Object.fromEntries(
  (
    [
      ["docs/export-flow.html", "html", 2, diagram],
      ["NOTES.md", "md", 9, notes],
      ["README.md", "md", 3 * 1440, "# reports-app\n\nSee [the docs](https://example.com) for setup."],
    ] as const
  ).map(([path, kind, minutes, text]) => [
    path,
    { entry: { path, kind, modified_ms: ago(minutes), size: text.length }, text },
  ]),
);

export const viewerFixtures: Record<"three files" | "empty", ViewerSource> = {
  "three files": {
    list: async () => Object.values(files).map((f) => f.entry),
    read: async (_pane, path) => files[path].text,
  },
  empty: {
    list: async () => [],
    read: async () => "",
  },
};
