import {
  type KeyboardEvent,
  type ReactNode,
  useEffect,
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
} from "react";
import {
  gitStatus,
  type Place,
  type Project,
  useCommand,
  useResource,
  type Worktree,
} from "../core";
import { byWorktree } from "../git/changes";
import { ChangedPill } from "../git/marks";
import { ProjectAvatar } from "../shell/avatar";
import { Icon } from "../shell/icons";
import { type Shown, useShown } from "../shell/shown";
import { headName } from "../shell/worktree-row";
import { type At, type Filter, findWorktree, type LevelProps, ROW, resolve } from "./level";
import { ProjectsLevel, WorktreesLevel } from "./list-levels";
import { MenuButton } from "./menu";
import { type Places, placeKey } from "./places";
import { type Reveal, TreeLevel } from "./tree-level";
import "./files.css";

export type { Reveal } from "./tree-level";

/**
 * The Files panel: one level at a time (the Projects, one Project's Worktrees, one Worktree's
 * tree), where the Window view's `sidebar.place` says.
 */
export function FilesPanel({ reveal, places }: { reveal: Reveal | null; places: Places }) {
  const shown = useShown();
  if (shown.status === "error") {
    return <p className="hint">Files are unavailable: {shown.error.message}</p>;
  }
  if (shown.status !== "ready") return null;
  if (shown.data.registry.projects.length === 0) {
    return <p className="hint">Add a project to read its files.</p>;
  }
  return <DrillDown shown={shown.data} reveal={reveal} places={places} />;
}

type DrillDownProps = { shown: Shown; reveal: Reveal | null; places: Places };

function DrillDown({ shown, reveal, places }: DrillDownProps) {
  const { place } = shown.view.sidebar;
  const at = resolve(shown, place);
  const key = placeKey(place);
  const statusState = useResource(gitStatus);
  const statuses = useMemo(
    () => byWorktree(statusState.status === "ready" ? statusState.data : null),
    [statusState],
  );
  const pickWorktree = useCommand((c) => c.windowViewGit);
  const goTo = (to: Place) => {
    if (to.kind === "worktree") void pickWorktree.run(null, to.path);
    places.go(to);
  };

  // The filter belongs to the level it was typed in.
  const [typed, setTyped] = useState({ key, text: "" });
  const field = useRef<HTMLInputElement>(null);
  const filter: Filter = {
    text: typed.key === key ? typed.text : "",
    set: (text) => setTyped({ key, text }),
    field,
  };
  const [jumping, setJumping] = useState(false);
  const jumps = jumpList(shown);
  const revealed = useRef<Reveal | null>(null);
  const root = useRef<HTMLDivElement>(null);

  // A level slides in only once the panel has moved, not when the panel itself opens.
  const openedAt = useRef(key);
  const moved = useRef(false);
  if (key !== openedAt.current) moved.current = true;

  // Moving from inside the panel keeps focus in it, on the new level's first row.
  const shownKey = useRef(key);
  useLayoutEffect(() => {
    if (shownKey.current === key) return;
    shownKey.current = key;
    const active = document.activeElement;
    if (active !== document.body && !root.current?.contains(active)) return;
    root.current
      ?.querySelector<HTMLElement>(`.fp-level ${ROW}, .fp-level .ftree`)
      ?.focus({ preventScroll: true });
  }, [key]);

  const latest = useRef({ places, jumps, goTo });
  latest.current = { places, jumps, goTo };
  useEffect(() => {
    const onKey = (event: globalThis.KeyboardEvent) => {
      const { places, jumps, goTo } = latest.current;
      const { metaKey, shiftKey, altKey, ctrlKey, code } = event;
      const digit = /^Digit([1-9])$/.exec(code);
      if (metaKey && !shiftKey && !altKey && !ctrlKey && code === "BracketLeft") places.goBack();
      else if (metaKey && !shiftKey && !altKey && !ctrlKey && code === "BracketRight") {
        places.goForward();
      } else if (metaKey && shiftKey && !altKey && !ctrlKey && code === "KeyE") {
        setJumping((open) => !open);
      } else if (altKey && !metaKey && !shiftKey && !ctrlKey && digit) {
        const jump = jumps[Number(digit[1]) - 1];
        if (!jump) return;
        setJumping(false);
        goTo({ kind: "worktree", path: jump.worktree.path });
      } else if (event.key === "/" && !metaKey && !ctrlKey && !altKey && !typing(event.target)) {
        field.current?.focus();
        field.current?.select();
      } else return;
      event.preventDefault();
    };
    document.addEventListener("keydown", onKey);
    return () => document.removeEventListener("keydown", onKey);
  }, []);

  const onKeyDown = (event: KeyboardEvent) => {
    if (event.key !== "Backspace" || event.metaKey || event.altKey || event.ctrlKey) return;
    if (typing(event.target)) return;
    event.preventDefault();
    places.goBack();
  };

  const level: LevelProps = { shown, statuses, filter, goTo };
  const failure =
    places.failure ?? (pickWorktree.error && `Not picked: ${pickWorktree.error.message}`);
  return (
    // biome-ignore lint/a11y/noStaticElementInteractions: Backspace bubbles up from the panel's controls
    <div className="fp" ref={root} onKeyDown={onKeyDown}>
      <div className="fp-bar">
        <button
          type="button"
          className="btn ghost sm"
          disabled={!places.back}
          title={places.back ? `Back to ${placeLabel(shown, places.back)}` : undefined}
          onClick={places.goBack}
        >
          <Icon name="back" />
          Back
          <kbd>⌘[</kbd>
        </button>
        <button
          type="button"
          className="btn ghost sm"
          disabled={!places.forward}
          title={places.forward ? `Forward to ${placeLabel(shown, places.forward)}` : undefined}
          onClick={places.goForward}
        >
          Forward
          <Icon name="chev" />
          <kbd>⌘]</kbd>
        </button>
        <span className="fp-grow" />
        <MenuButton
          label="Jump"
          icon="jump"
          keys="⌘⇧E"
          title="Pinned and recent worktrees"
          align="end"
          open={jumping}
          onOpen={setJumping}
        >
          <JumpItems jumps={jumps} at={at} statuses={statuses} goTo={goTo} />
        </MenuButton>
      </div>
      <Crumbs at={at} goTo={goTo} />
      {failure && <p className="error">{failure}</p>}
      <div className="fp-stage">
        <div
          key={key}
          className="fp-level"
          data-enter={moved.current ? (places.entered ?? undefined) : undefined}
        >
          {at.kind === "projects" && <ProjectsLevel {...level} />}
          {at.kind === "project" && <WorktreesLevel {...level} project={at.project} />}
          {at.kind === "worktree" && (
            <TreeLevel
              {...level}
              project={at.project}
              worktree={at.worktree}
              reveal={reveal}
              revealed={revealed}
            />
          )}
        </div>
      </div>
    </div>
  );
}

function Crumbs({ at, goTo }: { at: At; goTo: (place: Place) => void }) {
  const crumbs: { place: Place; label: ReactNode }[] = [
    { place: { kind: "projects" }, label: <span>Projects</span> },
  ];
  if (at.kind !== "projects") {
    crumbs.push({
      place: { kind: "project", path: at.project.path },
      label: (
        <>
          <ProjectAvatar project={at.project} small />
          <span>{at.project.name}</span>
        </>
      ),
    });
  }
  if (at.kind === "worktree") {
    crumbs.push({
      place: { kind: "worktree", path: at.worktree.path },
      label: <span>{headName(at.worktree.head)}</span>,
    });
  }
  return (
    <nav className="fp-crumbs" aria-label="Where you are">
      {crumbs.map(({ place, label }, i) => {
        const here = i === crumbs.length - 1;
        return (
          <span key={placeKey(place)} className="fp-crumb-at">
            {i > 0 && <Icon name="chev" />}
            {here ? (
              <span className="fp-crumb here" aria-current="location">
                {label}
              </span>
            ) : (
              <button type="button" className="fp-crumb" onClick={() => goTo(place)}>
                {label}
              </button>
            )}
          </span>
        );
      })}
    </nav>
  );
}

/** A Worktree the Jump menu lists, numbered by its place in the list (⌥1–⌥9). */
type Jump = { project: Project; worktree: Worktree; pinned: boolean };

/** Pinned, then Recent worktrees this Window shows: at most 9, one per ⌥ digit. */
function jumpList(shown: Shown): Jump[] {
  const { pins, recents } = shown.view.sidebar;
  const listed = [
    ...pins.map((path) => ({ path, pinned: true })),
    ...recents.map((path) => ({ path, pinned: false })),
  ];
  return listed
    .flatMap(({ path, pinned }) => {
      const found = findWorktree(shown, path);
      return found ? [{ ...found, pinned }] : [];
    })
    .slice(0, 9);
}

type JumpItemsProps = {
  jumps: Jump[];
  at: At;
  statuses: LevelProps["statuses"];
  goTo: (place: Place) => void;
};

function JumpItems({ jumps, at, statuses, goTo }: JumpItemsProps) {
  const item = (jump: Jump) => {
    const n = jumps.indexOf(jump) + 1;
    const { project, worktree } = jump;
    return (
      <button
        key={worktree.path}
        type="button"
        role="menuitemradio"
        aria-checked={at.kind === "worktree" && at.worktree.path === worktree.path}
        className="fp-item"
        title={worktree.path}
        onClick={() => goTo({ kind: "worktree", path: worktree.path })}
      >
        <ProjectAvatar project={project} small />
        <span className="fp-item-t">
          <span className="fp-item-p">{project.name}</span>
          <span className="fp-item-s">›</span>
          <span className="fp-item-b">{headName(worktree.head)}</span>
        </span>
        <ChangedPill statuses={[statuses.get(worktree.path)]} />
        <kbd>⌥{n}</kbd>
      </button>
    );
  };
  const pinned = jumps.filter((jump) => jump.pinned);
  const recent = jumps.filter((jump) => !jump.pinned);
  return (
    <>
      {pinned.length > 0 && <h3 className="fp-sec">Pinned</h3>}
      {pinned.map(item)}
      {recent.length > 0 && <h3 className="fp-sec">Recent</h3>}
      {recent.map(item)}
      {jumps.length === 0 && <p className="fp-note">Worktrees you open or pin show here.</p>}
      <button
        type="button"
        role="menuitem"
        className="fp-item fp-all"
        onClick={() => goTo({ kind: "projects" })}
      >
        <Icon name="back" />
        All projects
      </button>
    </>
  );
}

function placeLabel(shown: Shown, place: Place): string {
  const at = resolve(shown, place);
  if (at.kind === "project") return at.project.name;
  if (at.kind === "worktree") return `${at.project.name} › ${headName(at.worktree.head)}`;
  return "Projects";
}

function typing(target: EventTarget | null): boolean {
  return target instanceof Element && target.matches("input, textarea, select");
}
