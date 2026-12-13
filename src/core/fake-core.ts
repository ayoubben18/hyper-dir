import type {
  CommandData,
  CommandName,
  Commands,
  Core,
  CoreError,
  EventName,
  EventPayload,
} from "./core";

type Handlers = {
  [K in CommandName]?: (...args: Parameters<Commands[K]>) => CommandData<K>;
};

export type FakeCore = Core & {
  /** Delivers a core event to every listener, as the real core would. */
  emit<K extends EventName>(name: K, payload: EventPayload<K>): void;
  /** Every later call of `command` returns `error`, until called again with `null`. */
  fail(command: CommandName, error: CoreError | null): void;
};

/** An in-memory core for tests: `seed` answers commands; a command without one fails as `ipc`. */
export function fakeCore(seed: Handlers = {}): FakeCore {
  const failures = new Map<CommandName, CoreError>();
  const listeners = new Map<EventName, Set<(payload: never) => void>>();

  const commands = new Proxy({} as Commands, {
    get:
      (_, name: CommandName) =>
      async (...args: never[]) => {
        const failure = failures.get(name);
        if (failure) return { status: "error", error: failure };
        const handler = seed[name] as ((...a: never[]) => unknown) | undefined;
        if (!handler) {
          return { status: "error", error: { kind: "ipc", message: `fakeCore has no ${name}` } };
        }
        return { status: "ok", data: handler(...args) };
      },
  });

  return {
    commands,
    async listen(name, handler) {
      const set = listeners.get(name) ?? new Set();
      listeners.set(name, set);
      set.add(handler as (payload: never) => void);
      return { status: "ok", data: () => set.delete(handler as (payload: never) => void) };
    },
    emit(name, payload) {
      for (const handler of listeners.get(name) ?? []) handler(payload as never);
    },
    fail(command, error) {
      if (error) failures.set(command, error);
      else failures.delete(command);
    },
  };
}
