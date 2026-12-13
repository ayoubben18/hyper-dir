/** Where a link or a backticked path may point: Worktree-relative paths, tried in order. */
export type Candidates = { paths: string[]; line: number | null };

/** A file a link or a backticked path names, with the line to land on. */
export type LinkTarget = { path: string; line: number | null };

const SCHEME = /^[a-z][a-z0-9+.-]*:/i;
const LINE = /:(\d+)(?::\d+)?$/;
const EXTERNAL = /^(https?|mailto):/i;

/** Opened in the browser or mail app through the core, never in the app. */
export function isExternal(href: string): boolean {
  return EXTERNAL.test(href);
}

/** Names a scheme or another host: never a Worktree file. */
export function hasScheme(url: string): boolean {
  return SCHEME.test(url) || url.startsWith("//");
}

/**
 * The files a Markdown link may name, from `file` (relative to the Worktree): beside the
 * file, then from the Worktree root; a leading `/` means the root only. Null for a link
 * with a scheme or only a `#heading`.
 */
export function linkCandidates(href: string, file: string): Candidates | null {
  if (hasScheme(href)) return null;
  const path = href.replace(/[?#].*$/, "");
  if (!path) return null;
  try {
    return candidates(decodeURIComponent(path), file);
  } catch {
    return null;
  }
}

/** As `linkCandidates`, for the text of inline code that looks like a path. */
export function codeCandidates(text: string, file: string): Candidates | null {
  if (!/^[^\s`'"<>|*?]+$/.test(text) || !/[./]/.test(text) || hasScheme(text.replace(LINE, ""))) {
    return null;
  }
  return candidates(text, file);
}

function candidates(raw: string, file: string): Candidates | null {
  const line = LINE.exec(raw);
  const path = line ? raw.slice(0, line.index) : raw;
  const beside = file.slice(0, file.lastIndexOf("/") + 1);
  const tried = path.startsWith("/") ? [path] : [beside + path, path];
  const paths = [...new Set(tried.map(normalized).filter((p): p is string => p !== null))];
  return paths.length > 0 ? { paths, line: line ? Number(line[1]) : null } : null;
}

/** `a/./b/../c` → `a/c`; null when it climbs above the Worktree or names it. */
function normalized(path: string): string | null {
  const parts: string[] = [];
  for (const part of path.split("/")) {
    if (part === "" || part === ".") continue;
    if (part !== "..") parts.push(part);
    else if (parts.pop() === undefined) return null;
  }
  return parts.length > 0 ? parts.join("/") : null;
}

/** The first candidate that exists; undefined while existence is unknown. */
export function resolved(
  candidates: Candidates,
  exist: ReadonlyMap<string, boolean> | null,
): LinkTarget | null | undefined {
  if (!exist) return undefined;
  const path = candidates.paths.find((p) => exist.get(p));
  return path === undefined ? null : { path, line: candidates.line };
}
