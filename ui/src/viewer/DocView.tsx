import { useEffect, useState } from "react";
import { ChangedLine } from "../editor/ChangedLine";
import { message } from "../editor/liveDoc";
import { MarkdownEditor } from "../editor/MarkdownEditor";
import { MAX_PREVIEW_BYTES, type DocEntry, type ViewerSource } from "./api";
import { useOpenFile } from "./fileDocs";
import { frameDoc } from "./frame";

interface DocViewProps {
  pane: string;
  file: DocEntry;
  source: ViewerSource;
}

/// One document: HTML in its sandbox, Markdown to read and edit (D-502). A change on
/// disk shows in either.
export function DocView(props: DocViewProps) {
  if (props.file.size > MAX_PREVIEW_BYTES) return <p className="viewer__note">too large to preview</p>;
  const View = props.file.kind === "html" ? HtmlView : MarkdownView;
  return <View key={props.file.path} {...props} />;
}

function MarkdownView({ pane, file, source }: DocViewProps) {
  const { doc, error } = useOpenFile(pane, file, source);
  if (!doc) return error === null ? null : <p className="viewer__note">{error}</p>;
  const name = file.path.split("/").pop();
  return (
    <div className="viewer__md">
      <ChangedLine doc={doc} changed={`${name} changed on disk while you were typing.`} />
      <MarkdownEditor doc={doc} label={`${file.path}, Markdown document`} />
    </div>
  );
}

function HtmlView({ pane, file, source }: DocViewProps) {
  const [loaded, setLoaded] = useState<{ text?: string; error?: string }>({});
  const { path, modified_ms, size } = file;
  useEffect(() => {
    let live = true;
    source.read(pane, path).then(
      (text) => live && setLoaded({ text }),
      (e) => live && setLoaded({ error: message(e) }),
    );
    return () => {
      live = false;
    };
  }, [pane, source, path, modified_ms, size]);
  if (loaded.error !== undefined) return <p className="viewer__note">{loaded.error}</p>;
  if (loaded.text === undefined) return null;
  return (
    <div className="viewer__html">
      {/* no scripts (D-347): a script can navigate the frame to any URL */}
      <iframe className="viewer__frame" sandbox="" srcDoc={frameDoc(loaded.text)} title={path} />
    </div>
  );
}
