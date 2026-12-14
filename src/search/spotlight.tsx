import {
  type CSSProperties,
  type KeyboardEvent,
  type MouseEvent,
  type ReactNode,
  useEffect,
  useRef,
  useState,
} from "react";
import {
  type Cap,
  type Project,
  type Query,
  type Search,
  type SearchChanges,
  type SearchResults,
  type Span,
  searchResults,
  useCommand,
  useResource,
} from "../core";
import { FileIcon } from "../file-icons";
import { askFind, Toggles } from "../reader/find";
import { identityStyle } from "../reader/labels";
import { Seg } from "../reader/seg";
import { VirtualRows, type VirtualRowsHandle } from "../reader/virtual-rows";
import { Icon } from "../shell/icons";
import { plural } from "../shell/plural";
import { type Shown, useShown } from "../shell/shown";
import { headName } from "../shell/worktree-row";
import {
  type ContentEntry,
  type Counts,
  chipOrder,
  counts,
  listed,
  type NameEntry,
  type Row,
  runsOf,
  type Scoped,
  scopedIn,
  snippetOf,
} from "./rows";
import "./spotlight.css";

/** Typing waits this long before the search changes, so each key does not start a run. */
const DEBOUNCE_MS = 150;

const FIELD_CLASS = "spot-q";

/** Whether the Spotlight's field has focus. */
export function spotlightFieldFocused(): boolean {
  return document.activeElement?.classList.contains(FIELD_CLASS) ?? false;
}

type SpotlightProps = {
  /** Bumped by ⌘⇧F, ⌘⌥F, ⌘P, the rail and the Search hotkey: focus the field, select the query. */
  asked: number;
  onClose: () => void;
};

/**
 * The Spotlight: the Window's search, centred over everything. What it searches is kept in
 * the Window view; results stream in as the core finds them. Esc or a press outside closes
 * it, and focus goes back where it was.
 */
export function Spotlight({ asked, onClose }: SpotlightProps) {
  const shown = useShown();
  const results = useResource(searchResults);
  const latestClose = useRef(onClose);
  latestClose.current = onClose;

  useEffect(() => {
    const before = document.activeElement;
    return () => {
      if (before instanceof HTMLElement && before.isConnected) before.focus();
    };
  }, []);

  const failed =
    shown.status === "error" ? shown.error : results.status === "error" ? results.error : null;
  return (
    <div
      className="spot-backdrop"
      onPointerDown={(event) => {
        if (event.target === event.currentTarget) latestClose.current();
      }}
    >
      <div className="spot" role="dialog" aria-modal="true" aria-label="Search">
        {failed && <p className="hint">Search is unavailable: {failed.message}</p>}
        {shown.status === "ready" && results.status === "ready" && (
          <Panel shown={shown.data} results={results.data} asked={asked} onClose={onClose} />
        )}
      </div>
    </div>
  );
}

type PanelProps = SpotlightProps & { shown: Shown; results: SearchResults };

function Panel({ shown, results, asked, onClose }: PanelProps) {
  const { view, projects } = shown;
  const search = view.search;
  const setSearch = useCommand((c) => c.windowViewSetSearch);
  const change = (changes: SearchChanges) => void setSearch.run(changes);
  const [text, setText] = useState(search.query);
  const field = useRef<HTMLInputElement>(null);
  const list = useRef<VirtualRowsHandle>(null);
  const [selected, setSelected] = useState(0);

  // biome-ignore lint/correctness/useExhaustiveDependencies: only the typed text starts a write.
  useEffect(() => {
    if (text === search.query) return;
    const timer = setTimeout(() => void setSearch.run({ query: text }), DEBOUNCE_MS);
    return () => clearTimeout(timer);
  }, [text]);
  // Keys typed within the debounce still count when the Spotlight closes.
  const typed = useRef({ text, query: search.query });
  typed.current = { text, query: search.query };
  // biome-ignore lint/correctness/useExhaustiveDependencies: runs once, at close.
  useEffect(
    () => () => {
      const { text, query } = typed.current;
      if (text !== query) void setSearch.run({ query: text });
    },
    [],
  );
  // biome-ignore lint/correctness/useExhaustiveDependencies: each ask (a new `asked`) refocuses.
  useEffect(() => {
    field.current?.focus();
    field.current?.select();
  }, [asked]);

  const scoped = scopedIn(search, projects);
  const scopedProject = projects.find((p) => p.path === scoped.project) ?? null;
  const { rows, picks, total } = listed(results, projects, scoped);
  const at = Math.min(selected, picks.length - 1);
  const focused = view.splits[view.focused]?.tab?.worktree ?? null;
  const first = scoped.worktree ?? focused;
  const open = useOpen(search);
  const query = search.query.trim();
  const where = scopedProject
    ? scoped.worktree
      ? `${scopedProject.name} › ${worktreeName(scopedProject, scoped.worktree)}`
      : scopedProject.name
    : "all projects";

  const openEntry: OpenResult = (entry, worktree, line, how) => {
    open(entry, worktree, line, how);
    onClose();
  };
  const openRow = (row: Row, how: How) => {
    if (row.kind !== "name" && row.kind !== "file" && row.kind !== "hit") return;
    const [worktree] = chipOrder(row.entry, projectOf(row.entry, projects), first);
    const line =
      row.kind === "hit" ? row.hit.line : row.kind === "file" ? row.entry.hits[0].line : null;
    if (worktree) openEntry(row.entry, worktree.path, line, how);
  };
  const select = (pick: number) => {
    setSelected(pick);
    const index = rows.findIndex((row) => "pick" in row && row.pick === pick);
    if (index >= 0) list.current?.reveal(index);
  };

  const onKeyDown = (event: KeyboardEvent) => {
    if (event.nativeEvent.isComposing) return;
    if (event.key === "Escape") onClose();
    else if (event.target !== field.current) return;
    else if (event.key === "ArrowDown" && picks.length > 0)
      select(Math.min(at + 1, picks.length - 1));
    else if (event.key === "ArrowUp" && picks.length > 0) select(Math.max(at - 1, 0));
    else if (event.key === "Enter" && picks[at]) {
      openRow(picks[at], { keep: event.metaKey, beside: event.metaKey });
    } else return;
    event.preventDefault();
    event.stopPropagation();
  };

  return (
    // biome-ignore lint/a11y/noStaticElementInteractions: keys reach it from the field and the options inside.
    <div className="spot-in" onKeyDown={onKeyDown}>
      <div className="spot-field">
        <Icon name="search" />
        <input
          ref={field}
          className={FIELD_CLASS}
          type="search"
          value={text}
          placeholder={`${search.namesOnly ? "File names in" : "Search"} ${where}`}
          aria-label="Search text"
          aria-invalid={results.status.kind === "invalidQuery"}
          spellCheck={false}
          autoComplete="off"
          onChange={(event) => {
            setText(event.target.value);
            setSelected(0);
          }}
        />
        {text && (
          <button
            type="button"
            className="clear"
            aria-label="Clear search"
            onClick={() => {
              setText("");
              field.current?.focus();
            }}
          >
            <Icon name="x" />
          </button>
        )}
      </div>
      <div className="spot-opts">
        <Seg
          label="What to match"
          name="spotlight-kind"
          value={search.namesOnly ? "names" : "all"}
          options={[
            ["names", "Names only"],
            ["all", "Names and contents"],
          ]}
          onChange={(kind) => change({ namesOnly: kind === "names" })}
        />
        <Toggles query={search} disabled={search.namesOnly} onChange={change} />
        <ScopeChips shown={shown} results={results} scoped={scoped} onScope={change} />
      </div>
      {setSearch.error && <p className="error">Not changed: {setSearch.error.message}</p>}
      {query === "" ? (
        <p className="spot-note">
          Type to search {search.namesOnly ? "file names" : "file names and contents"} in{" "}
          {scopedProject ? where : plural(projects.length, "project")}.
        </p>
      ) : (
        <Empty results={results} rows={rows.length} query={query} where={where} />
      )}
      {query !== "" && rows.length > 0 && (
        <VirtualRows
          ref={list}
          className="spot-res"
          count={rows.length}
          estimate={30}
          rowKey={(index) => rows[index].key}
          row={(index) => (
            <ResultRow
              row={rows[index]}
              projects={projects}
              many={projects.length > 1}
              first={first}
              selected={picks[at]?.pick ?? null}
              onOpen={(how) => openRow(rows[index], how)}
              onChip={openEntry}
            />
          )}
        />
      )}
      <Foot shown={shown} results={results} total={query === "" ? null : total} />
    </div>
  );
}

type How = { keep: boolean; beside: boolean };

function how(event: MouseEvent, keep: boolean): How {
  return { keep, beside: event.metaKey };
}

/** Opens one copy of a result: in `worktree`, at `line` when it has one. */
type OpenResult = (
  entry: NameEntry | ContentEntry,
  worktree: string,
  line: number | null,
  how: How,
) => void;

/**
 * Opens a result: the Preview tab at `line` in the focused Split (`keep` keeps it, `beside`
 * opens it in the next Split). A content result fills that Split's Find with the query.
 */
function useOpen(search: Search): OpenResult {
  const open = useCommand((c) => c.windowViewOpen);
  return (entry, worktree, line, how) => {
    const file = { worktree, path: entry.path };
    if (entry.kind === "content") askFind(file, queryOf(search));
    void open.run({ ...file, line, where: how.beside ? "beside" : "here", keep: how.keep });
  };
}

function queryOf({ query, regex, matchCase, wholeWord }: Search): Query {
  return { text: query, regex, matchCase, wholeWord };
}

function projectOf(entry: { project: string }, projects: Project[]): Project {
  return projects.find((p) => p.path === entry.project) as Project;
}

function worktreeName(project: Project, path: string): string {
  const worktree = project.worktrees.find((w) => w.path === path);
  return worktree ? headName(worktree.head) : path;
}

/**
 * The Search scope as one scrolling line of chips: all projects, each shown Project, and the
 * scoped Project's Worktrees when it has several. Counts show for what the run searched.
 */
function ScopeChips({
  shown,
  results,
  scoped,
  onScope,
}: {
  shown: Shown;
  results: SearchResults;
  scoped: Scoped;
  onScope: (changes: SearchChanges) => void;
}) {
  const counted = results.status.kind !== "idle";
  const found: Counts = counts(results);
  const total = [...found.projects.values()].reduce((sum, n) => sum + n, 0);
  const all = scoped.project === null;
  const project = shown.projects.find((p) => p.path === scoped.project);
  return (
    <fieldset className="spot-scope" aria-label="Search scope">
      <Chip
        checked={all}
        count={counted && all ? total : null}
        onClick={() => onScope({ scope: { kind: "all" } })}
      >
        <span className="t">All projects</span>
      </Chip>
      {shown.projects.map((p) => (
        <Chip
          key={p.path}
          checked={scoped.project === p.path && scoped.worktree === null}
          count={
            counted && (all || scoped.project === p.path) ? (found.projects.get(p.path) ?? 0) : null
          }
          style={identityStyle(p)}
          disabled={p.missing}
          onClick={() => onScope({ scope: { kind: "project", path: p.path } })}
        >
          <span className="pdot" />
          <span className="t">{p.name}</span>
        </Chip>
      ))}
      {project &&
        project.worktrees.length > 1 &&
        project.worktrees.map((worktree) => (
          <Chip
            key={worktree.path}
            checked={scoped.worktree === worktree.path}
            count={counted ? (found.worktrees.get(worktree.path) ?? 0) : null}
            style={identityStyle(project)}
            onClick={() => onScope({ scope: { kind: "worktree", path: worktree.path } })}
          >
            <Icon name="branch" />
            <span className="t">{headName(worktree.head)}</span>
          </Chip>
        ))}
    </fieldset>
  );
}

/** One choice of the scope's radio group, with its result count when known. */
function Chip({
  checked,
  count,
  style,
  disabled,
  onClick,
  children,
}: {
  checked: boolean;
  count: number | null;
  style?: CSSProperties;
  disabled?: boolean;
  onClick: () => void;
  children: ReactNode;
}) {
  return (
    <label className={count === 0 ? "chip zero" : "chip"} style={style}>
      <input
        type="radio"
        name="spotlight-scope"
        checked={checked}
        disabled={disabled}
        onChange={onClick}
      />
      {children}
      {count !== null && <span className="c">{count}</span>}
    </label>
  );
}

/** What the list says when it has nothing to show for a typed query. */
function Empty({
  results,
  rows,
  query,
  where,
}: {
  results: SearchResults;
  rows: number;
  query: string;
  where: string;
}) {
  const { status } = results;
  if (status.kind === "invalidQuery") {
    return (
      <p className="spot-note spot-invalid" role="alert" title={status.message}>
        Invalid pattern: {patternError(status.message)}
      </p>
    );
  }
  if (rows > 0) return null;
  if (status.kind === "done") {
    return (
      <p className="spot-note">
        Nothing matches “{query}” in {where}.
      </p>
    );
  }
  return <p className="spot-note">Searching…</p>;
}

/** The regex crate's report ("regex parse error: … error: unclosed group") as its last line. */
function patternError(message: string): string {
  const lines = message.trim().split("\n");
  const last = lines.at(-1) ?? message;
  return last.startsWith("error: ") ? last.slice(7) : last;
}

/** The keys, how the run stands, and what it leaves out. */
function Foot({
  shown,
  results,
  total,
}: {
  shown: Shown;
  results: SearchResults;
  /** Results found, or null before a query. */
  total: number | null;
}) {
  const { status } = results;
  const hidden = shown.hiddenProjects.length;
  const missing = shown.projects.filter((p) => p.missing).length;
  const left = [hidden > 0 && `${hidden} hidden`, missing > 0 && `${missing} missing`].filter(
    Boolean,
  );
  return (
    <div className="spot-foot">
      <span className="keys">
        <kbd>↑↓</kbd> select <kbd>↵</kbd> open <kbd>⌘↵</kbd> beside <kbd>esc</kbd> close
      </span>
      <span className="state" aria-live="polite">
        {total !== null &&
          (status.kind === "running"
            ? `Searching… ${plural(status.files, "file")}`
            : status.kind === "done"
              ? status.capped.length > 0
                ? `${capNote(status.capped)}: narrow the search`
                : plural(total, "result")
              : null)}
        {left.length > 0 &&
          ` · ${left.join(", ")} ${hidden + missing === 1 ? "project" : "projects"} not searched`}
      </span>
    </div>
  );
}

/** "Showing the best 500 names and the first 20,000 matches". */
function capNote(capped: Cap[]): string {
  const limits = capped.map((cap) =>
    cap.kind === "names"
      ? `the best ${cap.limit.toLocaleString("en-US")} names`
      : `the first ${cap.limit.toLocaleString("en-US")} matches`,
  );
  return `Showing ${limits.join(" and ")}`;
}

type ResultRowProps = {
  row: Row;
  projects: Project[];
  /** More than one Project shows, so each result names its own. */
  many: boolean;
  /** The Worktree whose copy a result opens first, when it has one. */
  first: string | null;
  /** The keyboard selection's `pick`. */
  selected: number | null;
  onOpen: (how: How) => void;
  onChip: OpenResult;
};

function ResultRow({ row, projects, many, first, selected, onOpen, onChip }: ResultRowProps) {
  const current = "pick" in row && row.pick === selected;
  const click = {
    "aria-current": current || undefined,
    onClick: (event: MouseEvent) => onOpen(how(event, false)),
    onDoubleClick: (event: MouseEvent) => onOpen(how(event, true)),
  };
  switch (row.kind) {
    case "section":
      return <div className="spot-sec">{row.text}</div>;
    case "unlisted": {
      const project = projectOf(row.entry, projects);
      return (
        <p className="spot-err" title={row.entry.message}>
          {project.name} › {worktreeName(project, row.entry.worktree)}: not listed,{" "}
          {row.entry.message}
        </p>
      );
    }
    case "name":
    case "file": {
      const { entry } = row;
      const project = projectOf(entry, projects);
      const slash = entry.path.lastIndexOf("/") + 1;
      const spans = entry.kind === "name" ? runsOf(entry.positions) : [];
      const line = entry.kind === "content" ? entry.hits[0].line : null;
      return (
        <div className={entry.kind === "name" ? "spot-name" : "spot-file"}>
          <button type="button" className="r" title={entry.path} {...click}>
            <FileIcon name={entry.path.slice(slash)} />
            <span className="nm">{marked(entry.path, spans, slash)}</span>
            <span className="dir">{marked(entry.path.slice(0, slash), spans)}</span>
            {entry.kind === "content" && <span className="k">{entry.hits.length}</span>}
            {many && (
              <span className="pchip" style={identityStyle(project)}>
                <span className="pdot" />
                {project.name}
              </span>
            )}
          </button>
          <Copies entry={entry} project={project} first={first} line={line} onChip={onChip} />
        </div>
      );
    }
    case "hit": {
      const { text, ranges } = snippetOf(row.hit);
      return (
        <button type="button" className="spot-hit" {...click}>
          <span className="ln">{row.hit.line}</span>
          <span className="tx">{marked(text, ranges)}</span>
        </button>
      );
    }
  }
}

/** The Worktrees a result stands for, when its Project has several: "also in" / "identical in". */
function Copies({
  entry,
  project,
  first,
  line,
  onChip,
}: {
  entry: NameEntry | ContentEntry;
  project: Project;
  first: string | null;
  line: number | null;
  onChip: ResultRowProps["onChip"];
}) {
  if (project.worktrees.length < 2) return null;
  const [head, ...rest] = chipOrder(entry, project, first);
  if (!head) return null;
  const chip = (worktree: typeof head, isFirst: boolean) => (
    <button
      key={worktree.path}
      type="button"
      className={isFirst ? "wtc first" : "wtc"}
      title={`Open in ${headName(worktree.head)} (${worktree.path})`}
      onClick={(event) => onChip(entry, worktree.path, line, how(event, false))}
      onDoubleClick={(event) => onChip(entry, worktree.path, line, how(event, true))}
    >
      <Icon name="branch" />
      <span>{headName(worktree.head)}</span>
    </button>
  );
  return (
    <div className="wtl">
      {chip(head, true)}
      {rest.length > 0 && <span>{entry.kind === "content" ? "identical in" : "also in"}</span>}
      {rest.map((worktree) => chip(worktree, false))}
    </div>
  );
}

/** `text` from `from` on, with `spans` (offsets into the whole of `text`) as `<mark>`s. */
function marked(text: string, spans: Span[], from = 0): ReactNode[] {
  const out: ReactNode[] = [];
  let at = from;
  for (const { start, end } of spans) {
    if (end <= at) continue;
    const begin = Math.max(start, at);
    if (begin >= text.length) break;
    if (begin > at) out.push(text.slice(at, begin));
    out.push(<mark key={begin}>{text.slice(begin, Math.min(end, text.length))}</mark>);
    at = Math.min(end, text.length);
  }
  if (at < text.length) out.push(text.slice(at));
  return out;
}
