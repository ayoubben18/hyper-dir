import { type CSSProperties, useEffect, useRef, useState } from "react";
import { type Opening, useCommand, useResource, windows } from "../core";
import { labelOf, sameFile } from "../reader/labels";
import { Icon, type IconName } from "./icons";
import { plural } from "./plural";
import { useShown } from "./shown";
import "./window-popover.css";

/** Marks the button that toggles the popover, so a press on it is not a press outside. */
export const WINDOW_BUTTON = "data-window-button";

/** The New window popover beside the rail: what a new Window shows, and the open Windows. */
export function WindowPopover({ onClose }: { onClose: () => void }) {
  const shown = useShown();
  const list = useResource(windows);
  const open = useCommand((c) => c.windowOpen);
  const focus = useCommand((c) => c.windowFocus);
  const [chosen, setChosen] = useState<ReadonlySet<string>>(new Set());
  const root = useRef<HTMLDivElement>(null);
  const latestClose = useRef(onClose);
  latestClose.current = onClose;

  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      if (event.key === "Escape") latestClose.current();
    };
    const onPress = (event: PointerEvent) => {
      const target = event.target as Element;
      if (!root.current?.contains(target) && !target.closest(`[${WINDOW_BUTTON}]`)) {
        latestClose.current();
      }
    };
    document.addEventListener("keydown", onKey);
    document.addEventListener("pointerdown", onPress);
    root.current?.querySelector("button")?.focus();
    return () => {
      document.removeEventListener("keydown", onKey);
      document.removeEventListener("pointerdown", onPress);
    };
  }, []);

  if (shown.status !== "ready") return null;
  const { registry, view } = shown.data;
  const focused = view.splits[view.focused]?.tab ?? null;
  const tab = view.tabs.find((t) => sameFile(t.file, focused));
  const label = tab ? labelOf(registry, tab) : null;
  const launch = async (opening: Opening) => {
    if ((await open.run(opening)).status === "ok") onClose();
  };
  const tick = (path: string, on: boolean) => {
    const next = new Set(chosen);
    if (on) next.add(path);
    else next.delete(path);
    setChosen(next);
  };

  return (
    <div className="pop" role="dialog" aria-label="New window" ref={root}>
      <div className="pop-h">
        <b>New window</b>
        <kbd>⌘N</kbd>
      </div>
      <Option
        icon="window"
        title="Everything"
        detail="All projects"
        onClick={() => void launch({ kind: "everything" })}
      />
      <Option
        icon="folder"
        title="This project"
        detail={label ? `${label.project}, all worktrees` : "No file is open"}
        onClick={tab ? () => void launch({ kind: "project", path: tab.project }) : undefined}
      />
      <Option
        icon="branch"
        title="This worktree"
        detail={label ? `${label.project} › ${label.worktree}` : "No file is open"}
        onClick={tab ? () => void launch({ kind: "worktree", path: tab.file.worktree }) : undefined}
      />
      <Option
        icon="files"
        title="This file"
        detail={label ? `${label.worktree} › ${tab?.file.path}` : "No file is open"}
        onClick={tab ? () => void launch({ kind: "file", ...tab.file }) : undefined}
      />
      <div className="pop-o static">
        <Icon name="group" />
        <span>
          <b>Chosen projects</b>
        </span>
      </div>
      <div className="grp">
        {registry.projects.map((project) => (
          <label
            key={project.path}
            className="ck"
            style={{ "--pc": `var(--p${project.colour})` } as CSSProperties}
          >
            <input
              type="checkbox"
              checked={chosen.has(project.path)}
              onChange={(event) => tick(project.path, event.target.checked)}
            />
            <span className="pdot" />
            {project.name}
          </label>
        ))}
        <button
          type="button"
          className="btn sm"
          disabled={chosen.size === 0}
          onClick={() => void launch({ kind: "projects", paths: [...chosen] })}
        >
          {chosen.size === 0
            ? "Tick projects to open together"
            : `Open ${plural(chosen.size, "project")} in a new window`}
        </button>
      </div>
      {open.error && <p className="error">{open.error.message}</p>}
      <div className="pop-sub">Open windows</div>
      {list.status === "ready" &&
        list.data.windows.map((window) => (
          <button
            type="button"
            key={window.label}
            className="win-row"
            onClick={() => {
              void focus.run(window.label);
              onClose();
            }}
          >
            <Icon name="window" />
            <span>{window.title}</span>
          </button>
        ))}
    </div>
  );
}

function Option({
  icon,
  title,
  detail,
  onClick,
}: {
  icon: IconName;
  title: string;
  detail: string;
  /** Unset: the option is shown disabled. */
  onClick?: () => void;
}) {
  return (
    <button type="button" className="pop-o" disabled={!onClick} onClick={onClick}>
      <Icon name={icon} />
      <span>
        <b>{title}</b>
        <small>{detail}</small>
      </span>
    </button>
  );
}
