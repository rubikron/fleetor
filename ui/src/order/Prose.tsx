import Markdown, { type Components } from "react-markdown";
import remarkGfm from "remark-gfm";

// Agent-authored input: a followed link would navigate the webview away from
// the app, and an image would fetch a remote URL.
const components: Components = {
  a: ({ children, href }) => <span title={href}>{children}</span>,
  img: ({ alt }) => <>{alt}</>,
};

export function Prose({ markdown, className }: { markdown: string; className?: string }) {
  return (
    <div className={className ? `prose ${className}` : "prose"}>
      <Markdown remarkPlugins={[remarkGfm]} components={components}>
        {markdown}
      </Markdown>
    </div>
  );
}
