import {
  type CSSProperties,
  type MouseEvent,
  type ReactNode,
  useEffect,
  useRef,
  useState,
} from "react";
import {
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
import { askFind, Toggles } from "../reader/find";
import { identityStyle } from "../reader/labels";
import { VirtualRows, type VirtualRowsHandle } from "../reader/virtual-rows";
import { ProjectAvatar } from "../shell/avatar";
import { Icon } from "../shell/icons";
import { plural } from "../shell/plural";
import { type Shown, useShown } from "../shell/shown";
import { headName } from "../shell/worktree-row";
import {
  type ContentEntry,
  chipOrder,
  type Group,
  groupsOf,
  type NameEntry,
  type Row,
  rowsOf,
  type Scoped,
  scopedIn,
  worktreeCounts,
} from "./rows";
import "./search.css";

/** Typing waits this long before the search changes, so each key does not start a run. */
const DEBOUNCE_MS = 150;

type SearchPanelProps = {
  /** Bumped by ⌘⇧F, ⌘⌥F, ⌘P and the Search hotkey: focus the field, select the query. */
  asked: number;
};

const FIELD_CLASS = "s-q";

/** Whether the Search panel's field has focus. */
export function searchFieldFocused(): boolean {
  return document.activeElement?.classList.contains(FIELD_CLASS) ?? false;
}

/** The Search panel: what to search (kept in the Window view) and the results as they stream in. */
export function SearchPanel({ asked }: SearchPanelProps) {
  const shown = useShown();
  const results = useResource(searchResults);
  if (shown.status === "error") {
    return <p className="hint">Search is unavailable: {shown.error.message}</p>;
  }
  if (results.status === "error") {
    return <p className="hint">Search is unavailable: {results.error.message}</p>;
  }
  if (shown.status !== "ready" || results.status !== "ready") return null;
  return <Panel shown={shown.data} results={results.data} asked={asked} />;
}

type PanelProps = { shown: Shown; results: SearchResults; asked: number };

function Panel({ shown, results, asked }: PanelProps) {
  const { view, projects } = shown;
  const search = view.search;
  const setSearch = useCommand((c) => c.windowViewSetSearch);
  const change = (changes: SearchChanges) => void setSearch.run(changes);
  const [text, setText] = useState(search.query);
  const field = useRef<HTMLInputElement>(null);
  const list = useRef<VirtualRowsHandle>(null);
  const [selected, setSelected] = useState<number | null>(null);

  // biome-ignore lint/correctness/useExhaustiveDependencies: only the typed text starts a write.
  useEffect(() => {
    if (text === search.query) return;
    const timer = setTimeout(() => void setSearch.run({ query: text }), DEBOUNCE_MS);
    return () => clearTimeout(timer);
  }, [text]);
  // biome-ignore lint/correctness/useExhaustiveDependencies: each ask (a new `asked`) refocuses.
  useEffect(() => {
    field.current?.focus();
    field.current?.select();
  }, [asked]);

  const scoped = scopedIn(search, projects);
  const scopedProject = projects.find((p) => p.path === scoped.project) ?? null;
  const groups = groupsOf(results, projects, scoped);
  const rows = rowsOf(groups, search.collapsed);
  const picks = rows.filter((row) => "pick" in row);
  const focused = view.splits[view.focused]?.tab?.worktree ?? null;
  const first = scoped.worktree ?? focused;
  const open = useOpen(search);

  const where = scopedProject
    ? scoped.worktree
      ? `${scopedProject.name} › ${worktreeName(scopedProject, scoped.worktree)}`
      : scopedProject.name
    : "all projects";
  const query = search.query.trim();

  const openRow = (row: Row, how: How) => {
    if (row.kind === "name") {
      const [worktree] = chipOrder(row.entry, groupProject(row.entry, projects), first);
      if (worktree) open(row.entry, worktree.path, null, how);
    } else if (row.kind === "file" || row.kind === "hit") {
      const [worktree] = chipOrder(row.entry, groupProject(row.entry, projects), first);
      const line = row.kind === "hit" ? row.hit.line : (row.entry.hits[0]?.line ?? null);
      if (worktree) open(row.entry, worktree.path, line, how);
    }
  };
  const select = (pick: number) => {
    setSelected(pick);
    const index = rows.findIndex((row) => "pick" in row && row.pick === pick);
    if (index >= 0) list.current?.reveal(index);
  };

  return (
    <>
      <div className="s-top">
        <div className="s-field">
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
              setSelected(null);
            }}
            onKeyDown={(event) => {
              if (event.nativeEvent.isComposing) return;
              const last = picks.length - 1;
              if (event.key === "ArrowDown" && last >= 0) {
                select(selected === null ? 0 : Math.min(selected + 1, last));
              } else if (event.key === "ArrowUp" && last >= 0) {
                select(Math.max((selected ?? 0) - 1, 0));
              } else if (event.key === "Enter") {
                const row = picks[selected ?? 0];
                if (row) openRow(row, { keep: false, beside: event.metaKey });
              } else return;
              event.preventDefault();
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
          <Toggles query={search} disabled={search.namesOnly} onChange={change} />
        </div>
        {results.status.kind === "invalidQuery" && (
          <p className="s-invalid" title={results.status.message}>
            Invalid pattern
          </p>
        )}
        <div className="s-row">
          <span>Projects to search</span>
          <kbd>⌘⌥F this project</kbd>
        </div>
        <ProjectChips shown={shown} results={results} scoped={scoped} onScope={change} />
        {scopedProject && scopedProject.worktrees.length > 1 && (
          <WorktreeChips
            project={scopedProject}
            results={results}
            scoped={scoped}
            onScope={change}
          />
        )}
        <fieldset className="seg full" aria-label="What to match">
          <label>
            <input
              type="radio"
              name="search-kind"
              checked={!search.namesOnly}
              onChange={() => change({ namesOnly: false })}
            />
            Names and contents
          </label>
          <label>
            <input
              type="radio"
              name="search-kind"
              checked={search.namesOnly}
              onChange={() => change({ namesOnly: true })}
            />
            Names only <kbd>⌘P</kbd>
          </label>
        </fieldset>
      </div>
      {setSearch.error && <p className="error">Not changed: {setSearch.error.message}</p>}
      {query === "" ? (
        <p className="hint">
          Type to search file names and contents in{" "}
          {scopedProject ? where : `${plural(projects.length, "project")} and their worktrees`}.
        </p>
      ) : (
        <>
          <Summary
            results={results}
            groups={groups}
            where={scopedProject ? where : null}
            query={query}
            onAll={() => change({ scope: { kind: "all" } })}
          />
          <VirtualRows
            ref={list}
            className="side-scroll s-res"
            count={rows.length}
            estimate={24}
            rowKey={(index) => rows[index].key}
            row={(index) => (
              <ResultRow
                row={rows[index]}
                projects={projects}
                first={first}
                selected={selected}
                onOpen={(how) => openRow(rows[index], how)}
                onChip={(entry, worktree, line, how) => open(entry, worktree, line, how)}
                onGroup={(project) => {
                  const collapsed = search.collapsed.includes(project)
                    ? search.collapsed.filter((p) => p !== project)
                    : [...search.collapsed, project];
                  change({ collapsed });
                }}
              />
            )}
          />
        </>
      )}
      <NotSearched shown={shown} />
    </>
  );
}

type How = { keep: boolean; beside: boolean };

function how(event: MouseEvent, keep: boolean): How {
  return { keep, beside: event.metaKey };
}

/**
 * Opens a result: the Preview tab at `line` in the focused Split (`keep` keeps it, `beside`
 * opens it in the next Split). A content result fills that Split's Find with the query.
 */
function useOpen(search: Search) {
  const open = useCommand((c) => c.windowViewOpen);
  return (entry: NameEntry | ContentEntry, worktree: string, line: number | null, how: How) => {
    const file = { worktree, path: entry.path };
    if (entry.kind === "content") askFind(file, queryOf(search));
    void open.run({ ...file, line, where: how.beside ? "beside" : "here", keep: how.keep });
  };
}

function queryOf({ query, regex, matchCase, wholeWord }: Search): Query {
  return { text: query, regex, matchCase, wholeWord };
}

function groupProject(entry: { project: string }, projects: Project[]): Project {
  return projects.find((p) => p.path === entry.project) as Project;
}

function worktreeName(project: Project, path: string): string {
  const worktree = project.worktrees.find((w) => w.path === path);
  return worktree ? headName(worktree.head) : path;
}

function ProjectChips({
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
  // Counts exist for what the run searched: every Project, or only the scoped one.
  const counted = results.status.kind !== "idle";
  const groups = groupsOf(results, shown.projects, { project: null, worktree: null });
  const countOf = (path: string | null) =>
    groups
      .filter((group) => path === null || group.project.path === path)
      .reduce((sum, group) => sum + group.count, 0);
  const all = scoped.project === null;
  return (
    <fieldset className="chips" aria-label="Projects to search">
      <Chip
        name="search-projects"
        checked={all}
        count={counted && all ? countOf(null) : null}
        onClick={() => onScope({ scope: { kind: "all" } })}
      >
        <span className="t">All projects</span>
      </Chip>
      {shown.projects.map((project) => (
        <Chip
          name="search-projects"
          key={project.path}
          checked={scoped.project === project.path}
          count={counted && (all || scoped.project === project.path) ? countOf(project.path) : null}
          style={identityStyle(project)}
          disabled={project.missing}
          onClick={() => onScope({ scope: { kind: "project", path: project.path } })}
        >
          <span className="pdot" />
          <span className="t">{project.name}</span>
        </Chip>
      ))}
    </fieldset>
  );
}

function WorktreeChips({
  project,
  results,
  scoped,
  onScope,
}: {
  project: Project;
  results: SearchResults;
  scoped: Scoped;
  onScope: (changes: SearchChanges) => void;
}) {
  const counts = worktreeCounts(results);
  const counted = results.status.kind !== "idle";
  const total =
    groupsOf(results, [project], { project: project.path, worktree: null })[0]?.count ?? 0;
  return (
    <div className="wtchips" style={identityStyle(project)}>
      <div className="s-row">
        <span>Worktrees in {project.name}</span>
      </div>
      <fieldset className="chips" aria-label="Worktrees to search">
        <Chip
          name="search-worktrees"
          checked={scoped.worktree === null}
          count={counted ? total : null}
          onClick={() => onScope({ scope: { kind: "project", path: project.path } })}
        >
          <span className="t">All worktrees</span>
        </Chip>
        {project.worktrees.map((worktree) => (
          <Chip
            name="search-worktrees"
            key={worktree.path}
            checked={scoped.worktree === worktree.path}
            count={counted ? (counts.get(worktree.path) ?? 0) : null}
            onClick={() => onScope({ scope: { kind: "worktree", path: worktree.path } })}
          >
            <Icon name="branch" />
            <span className="t">{headName(worktree.head)}</span>
          </Chip>
        ))}
      </fieldset>
    </div>
  );
}

/** One choice of a radio group of chips (`name`), with its result count when known. */
function Chip({
  name,
  checked,
  count,
  style,
  disabled,
  onClick,
  children,
}: {
  name: string;
  checked: boolean;
  count: number | null;
  style?: CSSProperties;
  disabled?: boolean;
  onClick: () => void;
  children: ReactNode;
}) {
  return (
    <label className={count === 0 ? "chip zero" : "chip"} style={style}>
      <input type="radio" name={name} checked={checked} disabled={disabled} onChange={onClick} />
      {children}
      {count !== null && <span className="c">{count}</span>}
    </label>
  );
}

function Summary({
  results,
  groups,
  where,
  query,
  onAll,
}: {
  results: SearchResults;
  groups: Group[];
  /** The scoped Project (and Worktree), or null for all. */
  where: string | null;
  query: string;
  onAll: () => void;
}) {
  const { status } = results;
  if (status.kind === "invalidQuery") return null;
  const total = groups.reduce((sum, group) => sum + group.count, 0);
  const counted = (
    <span>
      {plural(total, "result")}{" "}
      {where ? (
        <>
          in <b>{where}</b> only
        </>
      ) : (
        `in ${plural(groups.length, "project")}`
      )}
    </span>
  );
  return (
    <>
      <div className={where ? "s-sum scoped" : "s-sum"} aria-live="polite">
        {status.kind === "running" ? (
          <span>Searching… {plural(status.files, "file")}</span>
        ) : (
          counted
        )}
        {where && (
          <button type="button" className="btn sm" onClick={onAll}>
            Search all projects
          </button>
        )}
      </div>
      {status.kind === "done" && status.capped && (
        <p className="hint s-cap">Showing the first results. Narrow the search.</p>
      )}
      {status.kind === "done" && total === 0 && groups.length === 0 && (
        <p className="hint">
          No files or lines contain “{query}” in {where ?? "all projects"}.
        </p>
      )}
    </>
  );
}

type ResultRowProps = {
  row: Row;
  projects: Project[];
  /** The Worktree whose copy a result opens first, when it has one. */
  first: string | null;
  /** The keyboard selection's `pick`. */
  selected: number | null;
  onOpen: (how: How) => void;
  onChip: (
    entry: NameEntry | ContentEntry,
    worktree: string,
    line: number | null,
    how: How,
  ) => void;
  onGroup: (project: string) => void;
};

function ResultRow({ row, projects, first, selected, onOpen, onChip, onGroup }: ResultRowProps) {
  const sel = "pick" in row && row.pick === selected ? " sel" : "";
  const click = {
    onClick: (event: MouseEvent) => onOpen(how(event, false)),
    onDoubleClick: (event: MouseEvent) => onOpen(how(event, true)),
  };
  switch (row.kind) {
    case "group": {
      const { project, count } = row.group;
      return (
        <button
          type="button"
          className="sg-h"
          aria-expanded={row.open}
          style={identityStyle(project)}
          onClick={() => onGroup(project.path)}
        >
          <Icon name="chev" />
          <ProjectAvatar project={project} small />
          <b>{project.name}</b>
          {project.worktrees.length === 1 && (
            <span className="wtn">
              › <Icon name="branch" />
              <span>{headName(project.worktrees[0].head)}</span>
            </span>
          )}
          <span className="n">{count}</span>
        </button>
      );
    }
    case "sub":
      return <div className="sub">{row.text}</div>;
    case "unlisted": {
      const project = groupProject(row.entry, projects);
      return (
        <p className="r-err" title={row.entry.message}>
          {worktreeName(project, row.entry.worktree)}: not listed, {row.entry.message}
        </p>
      );
    }
    case "name": {
      const { entry } = row;
      const slash = entry.path.lastIndexOf("/") + 1;
      return (
        <div>
          <button type="button" className={`r-file${sel}`} title={entry.path} {...click}>
            <Icon name="files" />
            <span className="nm">{marked(entry.path, positionSpans(entry.positions), slash)}</span>
            <span className="dir-t">
              {marked(entry.path.slice(0, slash), positionSpans(entry.positions))}
            </span>
          </button>
          <ChipLine entry={entry} projects={projects} first={first} line={null} onChip={onChip} />
        </div>
      );
    }
    case "file": {
      const { entry } = row;
      const slash = entry.path.lastIndexOf("/") + 1;
      return (
        <div>
          <button type="button" className={`r-file f2${sel}`} title={entry.path} {...click}>
            <Icon name="files" />
            <span className="nm">{entry.path.slice(slash)}</span>
            <span className="dir-t">{entry.path.slice(0, slash)}</span>
            <span className="k">{entry.hits.length}</span>
          </button>
          <ChipLine
            entry={entry}
            projects={projects}
            first={first}
            line={entry.hits[0]?.line ?? null}
            onChip={onChip}
          />
        </div>
      );
    }
    case "hit":
      return (
        <button type="button" className={`r-line${sel}`} {...click}>
          <span className="ln">{row.hit.line}</span>
          <span className="tx">{marked(row.hit.text, row.hit.ranges)}</span>
        </button>
      );
  }
}

/** The copies a result stands for, when more than one Worktree shows: "also in" / "identical in". */
function ChipLine({
  entry,
  projects,
  first,
  line,
  onChip,
}: {
  entry: NameEntry | ContentEntry;
  projects: Project[];
  first: string | null;
  line: number | null;
  onChip: ResultRowProps["onChip"];
}) {
  const project = groupProject(entry, projects);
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

function positionSpans(positions: number[]): Span[] {
  return positions.map((at) => ({ start: at, end: at + 1 }));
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

/** "2 hidden, 1 missing project not searched." */
function NotSearched({ shown }: { shown: Shown }) {
  const hidden = shown.hiddenProjects.length;
  const missing = shown.projects.filter((p) => p.missing).length;
  if (hidden + missing === 0) return null;
  const parts = [hidden > 0 && `${hidden} hidden`, missing > 0 && `${missing} missing`].filter(
    Boolean,
  );
  return (
    <div className="s-foot">
      <Icon name="eyeoff" />
      <span>
        {parts.join(", ")} {hidden + missing === 1 ? "project" : "projects"} not searched.
      </span>
    </div>
  );
}
