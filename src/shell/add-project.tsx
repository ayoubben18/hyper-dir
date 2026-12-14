import { useEffect, useState } from "react";
import { type Candidate, type ResolvedFrom, useCommand } from "../core";
import { Icon } from "./icons";
import { plural } from "./plural";
import { BranchName, LockedBadge } from "./worktree-row";

/**
 * The add card: choose a folder, see the Worktrees git found, untick the ones to add hidden,
 * then confirm. The Project is shown in this Window. A `folder` given (one the core could not
 * open) is filled in and inspected at once, so the card shows why.
 */
export function AddProject({ folder: asked, onClose }: { folder?: string; onClose: () => void }) {
  const [folder, setFolder] = useState(asked ?? "");
  const [candidate, setCandidate] = useState<Candidate | null>(null);
  /** Worktree paths unticked: added hidden in this Window. */
  const [unticked, setUnticked] = useState<Set<string>>(new Set());
  const [refusal, setRefusal] = useState<string>();
  const pick = useCommand((c) => c.registryPickFolder);
  const inspect = useCommand((c) => c.registryInspect);
  const add = useCommand((c) => c.registryAdd);
  const adopt = useCommand((c) => c.windowViewAdopt);

  const find = async (path: string) => {
    setRefusal(undefined);
    const result = await inspect.run(path);
    if (result.status === "error") return setRefusal(result.error.message);
    if (result.data.alreadyRegistered) {
      return setRefusal(`${result.data.name} is already registered.`);
    }
    setUnticked(new Set());
    setCandidate(result.data);
  };
  const choose = async () => {
    const result = await pick.run();
    if (result.status === "error") return setRefusal(result.error.message);
    if (!result.data) return;
    setFolder(result.data);
    await find(result.data);
  };
  const confirm = async (path: string) => {
    setRefusal(undefined);
    const result = await add.run(path);
    if (result.status === "error") return setRefusal(result.error.message);
    // Registered either way; a failure here only leaves it as this Window's view decides.
    await adopt.run(path, [...unticked]);
    onClose();
  };
  // biome-ignore lint/correctness/useExhaustiveDependencies: inspects the asked folder once, on mount.
  useEffect(() => {
    if (asked) void find(asked);
  }, []);
  const tick = (worktree: string, ticked: boolean) => {
    const next = new Set(unticked);
    if (ticked) next.delete(worktree);
    else next.add(worktree);
    setUnticked(next);
  };

  if (candidate) {
    return (
      <div className="addc">
        <h3>
          <Icon name="check" />
          Found {plural(candidate.worktrees.length, "worktree")}
        </h3>
        {candidate.resolvedFrom && <p>{resolveNote(candidate.resolvedFrom, candidate.name)}</p>}
        <p>
          Git knows these worktrees of <b>{candidate.name}</b>. Untick one to add it hidden. New
          worktrees show up when you press Refresh.
        </p>
        <div className="addc-found">
          {candidate.worktrees.map((worktree) => (
            <label key={worktree.path} className="pm-w">
              <input
                type="checkbox"
                checked={!unticked.has(worktree.path)}
                onChange={(event) => tick(worktree.path, event.target.checked)}
              />
              <BranchName head={worktree.head} />
              {worktree.locked && <LockedBadge />}
              <span className="pth">{worktree.path}</span>
            </label>
          ))}
        </div>
        {refusal && (
          <p className="error" role="alert">
            {refusal}
          </p>
        )}
        <div className="row">
          <button
            type="button"
            className="btn primary"
            disabled={add.pending || adopt.pending}
            onClick={() => void confirm(candidate.path)}
          >
            <Icon name="plus" />
            Add {candidate.name}
          </button>
          <button
            type="button"
            className="btn"
            onClick={() => {
              setCandidate(null);
              setRefusal(undefined);
            }}
          >
            Back
          </button>
        </div>
      </div>
    );
  }

  const busy = pick.pending || inspect.pending;
  return (
    <form
      className="addc"
      onSubmit={(event) => {
        event.preventDefault();
        void find(folder);
      }}
    >
      <h3>Add a project</h3>
      <p>
        Choose the folder of a git repository. Git then finds every worktree it has on this Mac.
      </p>
      <div className="row">
        <button type="button" className="btn" disabled={busy} onClick={() => void choose()}>
          <Icon name="folder" />
          Choose folder…
        </button>
      </div>
      <label className="s-field">
        <Icon name="folder" />
        <input
          type="text"
          value={folder}
          onChange={(event) => setFolder(event.target.value)}
          placeholder="or type its path: ~/code/…"
          aria-label="Folder path"
          autoComplete="off"
          autoCapitalize="none"
          autoCorrect="off"
          spellCheck={false}
        />
      </label>
      {refusal && (
        <p className="error" role="alert">
          {refusal}
        </p>
      )}
      <div className="row">
        <button type="submit" className="btn primary" disabled={busy || !folder.trim()}>
          <Icon name="search" />
          {inspect.pending ? "Finding worktrees…" : "Find worktrees"}
        </button>
        <button type="button" className="btn" onClick={onClose}>
          Cancel
        </button>
      </div>
    </form>
  );
}

function resolveNote(from: ResolvedFrom, name: string): string {
  const chosen = from.folder.slice(from.folder.lastIndexOf("/") + 1);
  const relation = from.kind === "linkedWorktree" ? "a worktree of" : "inside";
  return `${chosen} is ${relation} ${name}; adding ${name}.`;
}
