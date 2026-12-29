import { history, historyKeymap, indentLess, indentMore, standardKeymap } from "@codemirror/commands";
import { markdownKeymap, markdownLanguage } from "@codemirror/lang-markdown";
import { syntaxTree } from "@codemirror/language";
import { Annotation, Compartment, EditorState, Transaction, type ChangeSet, type Extension, type StateEffect } from "@codemirror/state";
import { EditorView, keymap } from "@codemirror/view";
import { useEffect, useRef } from "react";
import { lineBreaks, rawText, readText, setBreaks } from "./eol";
import { changesBetween } from "./lineDiff";
import type { LiveDoc } from "./liveDoc";
import { rendered, solidBetween } from "./rendered";
import "./editor.css";

const lock = (on: boolean) => [EditorState.readOnly.of(on), EditorView.editable.of(!on)];
const outside = Annotation.define<boolean>();

const inside = (state: EditorState, names: RegExp) => {
  for (let n = syntaxTree(state).resolveInner(state.selection.main.head, -1) as { name: string; parent: unknown } | null; n; n = n.parent as typeof n) {
    if (names.test(n.name)) return n.name;
  }
  return null;
};

/// A paragraph's own line breaks read as spaces, so Enter starts a new paragraph.
/// Lists and quotes are continued before this runs.
const newParagraph = (view: EditorView): boolean => {
  const { state } = view;
  if (state.readOnly || inside(state, /^(ListItem|Blockquote|Table|FencedCode|CodeBlock|Paragraph)$/) !== "Paragraph") return false;
  view.dispatch(state.replaceSelection("\n\n"), { scrollIntoView: true, userEvent: "input" });
  return true;
};

const lineBreak = (view: EditorView): boolean => {
  if (view.state.readOnly || inside(view.state, /^(Table|FencedCode|CodeBlock|Paragraph|Task)$/)?.match(/^(Paragraph|Task)$/) == null) return false;
  view.dispatch(view.state.replaceSelection("\\\n"), { scrollIntoView: true, userEvent: "input" });
  return true;
};

/// A table or a rule is drawn as one piece the arrows would jump over: step into it.
const into = (forward: boolean) => (view: EditorView): boolean => {
  const { main } = view.state.selection;
  if (!main.empty) return false;
  const solid = solidBetween(view.state, main.head, view.moveVertically(main, forward).head);
  if (!solid) return false;
  view.dispatch({ selection: { anchor: forward ? solid.from : solid.to }, scrollIntoView: true, userEvent: "select" });
  return true;
};

// ⌘↵, ⌘B, ⌘K, ⌘1–9 and the zoom keys stay the app's; Tab moves the focus on.
const keys = keymap.of([
  { key: "Shift-Enter", run: lineBreak },
  { key: "ArrowDown", run: into(true) },
  { key: "ArrowUp", run: into(false) },
  ...markdownKeymap,
  { key: "Enter", run: newParagraph },
  { key: "Mod-]", run: indentMore },
  { key: "Mod-[", run: indentLess },
  ...historyKeymap,
  ...standardKeymap,
]);

/// The line at the top of the view stays there while text around it changes. The scroll
/// can be the editor's own or an ancestor's.
function keepPlace(view: EditorView, changes: ChangeSet, apply: (place: StateEffect<unknown>[]) => void) {
  if (view.scrollDOM.scrollTop > 0) {
    const place = view.scrollSnapshot().map(changes);
    return apply(place ? [place] : []);
  }
  let scroller = view.dom.parentElement;
  while (scroller && scroller.scrollTop === 0) scroller = scroller.parentElement;
  if (!scroller) return apply([]);
  const top = scroller.getBoundingClientRect().top;
  const line = view.lineBlockAtHeight(top - view.documentTop);
  const was = line.top + view.documentTop;
  apply([]);
  const at = changes.mapPos(line.from, 1);
  view.requestMeasure({
    read: () => view.lineBlockAt(at).top + view.documentTop - was,
    write: (moved) => {
      if (moved) scroller.scrollTop += moved;
    },
  });
}

interface MarkdownEditorProps {
  doc: LiveDoc;
  /// Names the document to a screen reader.
  label: string;
  readOnly?: boolean;
  extensions?: Extension;
}

/// The one Markdown editor (D-502): `doc`'s text, formatted, edited in place.
export function MarkdownEditor({ doc, label, readOnly = false, extensions = [] }: MarkdownEditorProps) {
  const host = useRef<HTMLDivElement>(null);
  const view = useRef<EditorView | null>(null);
  const locked = useRef(new Compartment());
  const start = useRef({ label, readOnly, extensions });
  start.current = { label, readOnly, extensions };

  useEffect(() => {
    const { text, bom, all } = readText(doc.state.text);
    let load = doc.state.load;
    const editor = new EditorView({
      parent: host.current!,
      state: EditorState.create({
        doc: text,
        extensions: [
          lineBreaks,
          history(),
          markdownLanguage,
          rendered,
          keys,
          EditorView.lineWrapping,
          EditorView.contentAttributes.of({ "aria-label": start.current.label, tabindex: "0" }),
          EditorView.domEventHandlers({
            blur: () => void doc.flush(),
            // Quitting is ⌘Q: save on the way to it
            keydown: (e) => void (e.key === "Meta" && doc.flush()),
          }),
          EditorView.updateListener.of((u) => {
            if (u.docChanged && !u.transactions.some((tr) => tr.annotation(outside))) doc.edit(rawText(u.state));
          }),
          locked.current.of(lock(start.current.readOnly)),
          // Read-only holds for every way in, ticking a box included.
          EditorState.transactionFilter.of((tr) => (tr.docChanged && tr.startState.readOnly && !tr.annotation(outside) ? [] : tr)),
          start.current.extensions,
        ],
      }),
    });
    editor.dispatch({ effects: setBreaks.of({ bom, all, load }) });
    view.current = editor;
    doc.goTo = (n) => {
      const line = editor.state.doc.line(Math.min(n, editor.state.doc.lines));
      editor.focus();
      editor.dispatch({ selection: { anchor: line.to }, effects: EditorView.scrollIntoView(line.from, { y: "center" }) });
    };

    const stop = doc.subscribe(() => {
      if (doc.state.load === load) return;
      load = doc.state.load;
      const next = readText(doc.state.text);
      const changes = editor.state.changes(changesBetween(editor.state.doc.toString(), next.text));
      keepPlace(editor, changes, (place) =>
        editor.dispatch({
          changes,
          effects: [setBreaks.of({ bom: next.bom, all: next.all, load }), ...place],
          annotations: [outside.of(true), Transaction.addToHistory.of(false)],
        }),
      );
    });
    return () => {
      stop();
      view.current = null;
      doc.goTo = null;
      editor.destroy();
      void doc.flush();
    };
  }, [doc]);

  useEffect(() => {
    view.current?.dispatch({ effects: locked.current.reconfigure(lock(readOnly)) });
  }, [readOnly]);

  return <div className="md-editor" ref={host} />;
}

