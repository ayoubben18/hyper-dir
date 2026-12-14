import { useSyncExternalStore } from "react";
import { type GitStatus, type Letter, type Lines, useCommand, type Worktree } from "../core";
import { Icon } from "../shell/icons";
import { plural } from "../shell/plural";
import { LockedBadge } from "../shell/worktree-row";
import { changedCount, letterClass, operationLabel } from "./changes";
import { checkedAgo } from "./relative-time";
import "./git.css";

const LETTER_WORDS: Record<Letter, string> = {
  M: "Modified",
  A: "Added",
  D: "Deleted",
  R: "Renamed",
  "?": "Untracked",
  U: "Conflict",
};

export function StatusLetter({ letter, side }: { letter: Letter; side?: string }) {
  const word = LETTER_WORDS[letter];
  return (
    <span className={`gs ${letterClass(letter)}`} title={side ? `${word}, ${side}` : word}>
      {letter}
    </span>
  );
}

export function LineCounts({ lines }: { lines: Lines | null }) {
  if (!lines) return null;
  return (
    <span className="cnt">
      <span className="a">+{lines.added}</span>
      <span className="d">−{lines.removed}</span>
    </span>
  );
}

/** Commits to push and to pull against the Upstream; nothing when level or without one. */
export function AheadBehind({ status }: { status: GitStatus | undefined }) {
  const upstream = status?.status.upstream;
  if (!upstream) return null;
  return (
    <>
      {upstream.ahead > 0 && (
        <span className="ab" title={`${plural(upstream.ahead, "commit")} to push`}>
          ↑{upstream.ahead}
        </span>
      )}
      {upstream.behind > 0 && (
        <span className="ab dn" title={`${plural(upstream.behind, "commit")} to pull`}>
          ↓{upstream.behind}
        </span>
      )}
    </>
  );
}

/** "N changed" or "Clean"; nothing before the first status arrives. */
export function ChangedPill({ statuses }: { statuses: (GitStatus | undefined)[] }) {
  if (statuses.some((status) => !status)) return null;
  const changed = statuses.reduce((sum, status) => sum + changedCount(status), 0);
  return changed > 0 ? (
    <span className="pill warn">{changed} changed</span>
  ) : (
    <span className="pill quiet">Clean</span>
  );
}

/** Main, Locked, Detached and the Operation in progress. */
export function WorktreeBadges({
  worktree,
  status,
}: {
  worktree: Worktree;
  status: GitStatus | undefined;
}) {
  return (
    <>
      {worktree.main && (
        <span className="bdg" title="The main checkout, where .git lives">
          Main
        </span>
      )}
      {worktree.locked && <LockedBadge />}
      {worktree.head.kind === "detached" && (
        <span className="bdg det" title="HEAD is not on a branch">
          Detached
        </span>
      )}
      {status?.operation && (
        <span className="bdg op" title="git stopped part-way and waits for you">
          {operationLabel(status.operation)}
        </span>
      )}
    </>
  );
}

/**
 * That git status is live, and Refresh: every Worktree and the Registry. Status is computed
 * again on every change on disk, so an old check (Unix seconds) only means nothing changed:
 * the line names it for its first minute, then says it is watching (the check on hover).
 */
export function CheckedLine({ checked }: { checked: number | null }) {
  const now = useNow();
  const refreshStatus = useCommand((c) => c.gitStatusRefresh);
  const refreshRegistry = useCommand((c) => c.registryRefresh);
  const refreshing = refreshStatus.pending || refreshRegistry.pending;
  const failure = refreshStatus.error ?? refreshRegistry.error;
  const onRefresh = () => {
    void refreshRegistry.run();
    void refreshStatus.run();
  };
  const ago = checked === null ? null : checkedAgo(checked, now);
  return (
    <div
      className="watch"
      title={`Watching every worktree for changes on disk.${ago ? ` Last ${ago.toLowerCase()}.` : ""}`}
    >
      <span className={refreshing ? "live busy" : "live"} />
      <span className="ago">
        {refreshing
          ? "Checking the disk…"
          : checked === null
            ? "Not checked yet"
            : now - checked < 60
              ? ago
              : "Watching for changes"}
      </span>
      <button type="button" className="btn ghost sm" disabled={refreshing} onClick={onRefresh}>
        <Icon name="refresh" />
        Refresh
      </button>
      {failure && <span className="error">Not refreshed: {failure.message}</span>}
    </div>
  );
}

/** Now in Unix seconds, ticking every few seconds: one clock, so every reader agrees. */
export function useNow(): number {
  return useSyncExternalStore(clock.subscribe, clock.now);
}

const clock = (() => {
  let now = Date.now() / 1000;
  const listeners = new Set<() => void>();
  let timer: ReturnType<typeof setInterval> | undefined;
  return {
    now: () => now,
    subscribe(listener: () => void) {
      if (listeners.size === 0) {
        now = Date.now() / 1000;
        timer = setInterval(() => {
          now = Date.now() / 1000;
          for (const each of listeners) each();
        }, 5000);
      }
      listeners.add(listener);
      return () => {
        listeners.delete(listener);
        if (listeners.size === 0) clearInterval(timer);
      };
    },
  };
})();
