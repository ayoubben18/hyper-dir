import { useState } from "react";
import { type Candidate, type ResolvedFrom, useCommand } from "../core";
import { Icon } from "./icons";
import { plural } from "./plural";
import { WorktreeRow } from "./worktree-row";

/** The add card: choose a folder, see the Worktrees git found, then confirm. */
export function AddProject({ onClose }: { onClose: () => void }) {
  const [folder, setFolder] = useState("");
  const [candidate, setCandidate] = useState<Candidate | null>(null);
  const [refusal, setRefusal] = useState<string>();
  const pick = useCommand((c) => c.registryPickFolder);
  const inspect = useCommand((c) => c.registryInspect);
  const add = useCommand((c) => c.registryAdd);

  const find = async (path: string) => {
    setRefusal(undefined);
    const result = await inspect.run(path);
    if (result.status === "error") return setRefusal(result.error.message);
    if (result.data.alreadyRegistered) {
      return setRefusal(`${result.data.name} is already registered.`);
    }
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
    if (result.status === "ok") onClose();
    else setRefusal(result.error.message);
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
          Git knows these worktrees of <b>{candidate.name}</b>. New worktrees show up when you press
          Refresh.
        </p>
        <div className="found">
          {candidate.worktrees.map((worktree) => (
            <WorktreeRow key={worktree.path} worktree={worktree} />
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
            disabled={add.pending}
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
