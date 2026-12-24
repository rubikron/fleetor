/// The sandbox stops scripts and navigation; this policy stops loads (D-347,
/// docs/notes/viewer-sandbox-notes.md). It has to come before any agent byte.
export const CSP_META = `<meta http-equiv="Content-Security-Policy" content="default-src 'none'; style-src 'unsafe-inline'; img-src data:; font-src data:">`;

export const frameDoc = (html: string): string => CSP_META + html;
