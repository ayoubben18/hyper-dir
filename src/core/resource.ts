import { useCallback, useRef, useSyncExternalStore } from "react";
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
  };
  entries.set(key, entry);
  const read = () => resource.read(core.commands, args);
  void (async () => {
    const listening = await core.listen(resource.event, (payload) => {
      if ("apply" in resource) {
        settle(entry, { status: "ok", data: resource.apply(payload, args) });
      } else if (resource.stale(payload, args)) {
        void reread(entry, read);
      }
    });
    if (listening.status === "error") return settle(entry, listening);
    if (entry.closed) return listening.data();
    entry.unlisten = listening.data;
    await reread(entry, read);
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
  const core = useCore();
  const key = JSON.stringify(args ?? null);
  const latestArgs = useRef(args as A);
  latestArgs.current = args as A;

  const subscribe = useCallback(
    (notify: () => void) => {
      const entry = open(core, resource, latestArgs.current, key);
      entry.subscribers.add(notify);
      return () => {
        entry.subscribers.delete(notify);
        close(core, resource, key, entry);
      };
    },
    [core, resource, key],
  );
  const snapshot = () => (entriesOf(core, resource).get(key)?.state ?? LOADING) as ResourceState<T>;
  return useSyncExternalStore(subscribe, snapshot);
}
