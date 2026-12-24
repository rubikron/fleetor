/// The sandbox stops scripts and forms; this policy stops loads (D-347,
/// docs/notes/viewer-sandbox-notes.md). It is the head's first child, before any agent byte.
export const CSP = "default-src 'none'; style-src 'unsafe-inline'; img-src data:; font-src data:; form-action 'none'";

/// A clicked link would navigate the frame past the policy (D-349): hrefs other
/// than in-page anchors are dropped and kept as a tooltip. DOMParser runs no scripts.
export function frameDoc(html: string): string {
  const doc = new DOMParser().parseFromString(html, "text/html");
  doc.querySelectorAll("base").forEach((b) => b.remove());
  doc.querySelectorAll("a, area").forEach((a) => {
    for (const name of ["href", "xlink:href"]) {
      const href = a.getAttribute(name);
      if (href === null || href.startsWith("#")) continue;
      a.removeAttribute(name);
      a.setAttribute("title", href);
    }
  });
  const meta = doc.createElement("meta");
  meta.setAttribute("http-equiv", "Content-Security-Policy");
  meta.setAttribute("content", CSP);
  doc.head.prepend(meta);
  return `<!doctype html>${doc.documentElement.outerHTML}`;
}
