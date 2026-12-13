import { useCallback, useEffect, useRef, useSyncExternalStore } from "react";
import type { Commands, Core, CoreError, EventName, EventPayload, Result, Unlisten } from "./core";
import { useCore } from "./provider";

export type Revisioned = { revision: number };

export type ResourceState<T> =
  | { status: "loading" }
  | { status: "ready"; data: T }
  | { status: "error"; error: CoreError };

export type Resource<T extends Revisioned, A, E extends EventName> = {
  read: (commands: Commands, args: A) => Promise<Result<T>>;
  event: E;
} & (
  | {
      /** Turns the event's payload into the resource's new value. */
      apply: (payload: EventPayload<E>, args: A) => T;
    }
  | {
      /** True when the event changed what `read` returns for `args`: it is read again. */
      stale: (payload: EventPayload<E>, args: A) => boolean;
    }
  | {
      /**
       * Merges the event's payload (a patch) into the held value; returns `held` itself to
       * drop it. Patches arriving before the first read lands are folded in after it.
       */
      fold: (held: T, payload: EventPayload<E>, args: A) => T;
    }
);

/** Declares a piece of live core state: how to read it and which event replaces it or marks it stale. */
export function defineResource<T extends Revisioned, E extends EventName, A = void>(
  resource: Resource<T, A, E>,
): Resource<T, A, E> {
  return resource;
}

const LOADING: ResourceState<never> = { status: "loading" };

type Entry = {
  state: ResourceState<Revisioned>;
  subscribers: Set<() => void>;
  unlisten?: Unlisten;
  closed: boolean;
  reading: boolean;
  readAgain: boolean;
  /** Patches held until the first read lands (`fold` resources). */
  patches: unknown[];
};

const entriesByCore = new WeakMap<Core, Map<object, Map<string, Entry>>>();

function entriesOf(core: Core, resource: object): Map<string, Entry> {
  const byResource = entriesByCore.get(core) ?? new Map<object, Map<string, Entry>>();
  entriesByCore.set(core, byResource);
  const entries = byResource.get(resource) ?? new Map<string, Entry>();
  byResource.set(resource, entries);
  return entries;
}

function settle(entry: Entry, next: Result<Revisioned>) {
  const held = entry.state;
  if (next.status === "error") {
    if (held.status === "ready") return;
    entry.state = next;
  } else {
    if (held.status === "ready" && next.data.revision <= held.data.revision) return;
    entry.state = { status: "ready", data: next.data };
  }
  for (const notify of entry.subscribers) notify();
}

// A patch carries its own revisions; `fold` decides what is older, not the held revision.
function foldPatches<T, P, A>(entry: Entry, fold: (held: T, payload: P, args: A) => T, args: A) {
  const held = entry.state;
  const patches = entry.patches;
  entry.patches = [];
  if (held.status !== "ready") return;
  const next = patches.reduce<T>((value, patch) => fold(value, patch as P, args), held.data as T);
  if (next === held.data) return;
  entry.state = { status: "ready", data: next as Revisioned };
  for (const notify of entry.subscribers) notify();
}

// One read at a time: signals during a read queue a single further read, however many arrive.
async function reread(entry: Entry, read: () => Promise<Result<Revisioned>>) {
  if (entry.reading) {
    entry.readAgain = true;
    return;
  }
  entry.reading = true;
  do {
    entry.readAgain = false;
    settle(entry, await read());
  } while (entry.readAgain && !entry.closed);
  entry.reading = false;
}

// The first subscriber opens the Window's one listener, then reads; the last one closes it.
function open<T extends Revisioned, A, E extends EventName>(
  core: Core,
  resource: Resource<T, A, E>,
  args: A,
  key: string,
): Entry {
  const entries = entriesOf(core, resource);
  const existing = entries.get(key);
  if (existing) return existing;

  const entry: Entry = {
    state: LOADING,
    subscribers: new Set(),
    closed: false,
    reading: false,
    readAgain: false,
    patches: [],
  };
  entries.set(key, entry);
  const read = () => resource.read(core.commands, args);
  void (async () => {
    const listening = await core.listen(resource.event, (payload) => {
      if ("apply" in resource) {
        settle(entry, { status: "ok", data: resource.apply(payload, args) });
      } else if ("fold" in resource) {
        entry.patches.push(payload);
        if (entry.state.status === "ready") foldPatches(entry, resource.fold, args);
      } else if (resource.stale(payload, args)) {
        void reread(entry, read);
      }
    });
    if (listening.status === "error") return settle(entry, listening);
    if (entry.closed) return listening.data();
    entry.unlisten = listening.data;
    await reread(entry, read);
    if ("fold" in resource) foldPatches(entry, resource.fold, args);
  })();
  return entry;
}

function close(core: Core, resource: object, key: string, entry: Entry) {
  if (entry.subscribers.size > 0) return;
  entry.closed = true;
  entry.unlisten?.();
  entriesOf(core, resource).delete(key);
}

export function useResource<T extends Revisioned, A, E extends EventName>(
  resource: Resource<T, A, E>,
  ...[args]: A extends void ? [] : [A]
): ResourceState<T> {
  return useResources(resource, [args as A])[0];
}

/** One state per `argsList` item, in order; an item kept across renders is never re-read. */
export function useResources<T extends Revisioned, A, E extends EventName>(
  resource: Resource<T, A, E>,
  argsList: readonly A[],
): ResourceState<T>[] {
  const core = useCore();
  const keys = argsList.map((args) => JSON.stringify(args ?? null));
  const wanted = useRef({ keys, argsList });
  wanted.current = { keys, argsList };
  const held = useRef(new Map<string, Entry>());
  const subscriber = useRef<(() => void) | null>(null);

  const subscribe = useCallback(
    (notify: () => void) => {
      subscriber.current = notify;
      hold(core, resource, held.current, wanted.current, notify);
      return () => {
        subscriber.current = null;
        hold(core, resource, held.current, { keys: [], argsList: [] }, notify);
      };
    },
    [core, resource],
  );
  const joinedKeys = keys.join("\n");
  // biome-ignore lint/correctness/useExhaustiveDependencies: re-holds whenever the keys change.
  useEffect(() => {
    if (subscriber.current) hold(core, resource, held.current, wanted.current, subscriber.current);
  }, [core, resource, joinedKeys]);

  const last = useRef<ResourceState<T>[]>([]);
  const snapshot = () => {
    const entries = entriesOf(core, resource);
    const next = keys.map((key) => (entries.get(key)?.state ?? LOADING) as ResourceState<T>);
    const same =
      next.length === last.current.length && next.every((state, i) => state === last.current[i]);
    if (!same) last.current = next;
    return last.current;
  };
  return useSyncExternalStore(subscribe, snapshot);
}

// Opens the entries `keys` names before closing the ones it no longer names, so an entry
// kept across a change of keys is never closed and read again.
function hold<T extends Revisioned, A, E extends EventName>(
  core: Core,
  resource: Resource<T, A, E>,
  held: Map<string, Entry>,
  { keys, argsList }: { keys: string[]; argsList: readonly A[] },
  notify: () => void,
) {
  keys.forEach((key, i) => {
    if (held.has(key)) return;
    const entry = open(core, resource, argsList[i] as A, key);
    entry.subscribers.add(notify);
    held.set(key, entry);
  });
  for (const [key, entry] of held) {
    if (keys.includes(key)) continue;
    entry.subscribers.delete(notify);
    close(core, resource, key, entry);
    held.delete(key);
  }
}
