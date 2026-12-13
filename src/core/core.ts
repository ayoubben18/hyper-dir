import type { CoreError, commands, events } from "./bindings";

export type { CoreError };

export type Result<T> = { status: "ok"; data: T } | { status: "error"; error: CoreError };

/** Every core command, named and typed by the generated bindings. Never rejects. */
export type Commands = typeof commands;
export type CommandName = keyof Commands;
export type CommandData<K extends CommandName> =
  Awaited<ReturnType<Commands[K]>> extends infer R
    ? R extends { status: "ok"; data: infer D }
      ? D
      : never
    : never;

export type EventName = keyof typeof events;
export type EventPayload<K extends EventName> = Parameters<
  Parameters<(typeof events)[K]["listen"]>[0]
>[0]["payload"];

export type Unlisten = () => void;

/** What the UI needs from the core; `tauriCore()` in the app, `fakeCore()` in tests. */
export type Core = {
  commands: Commands;
  /** Resolves once the listener is registered, so a read made afterwards cannot miss a change. */
  listen<K extends EventName>(
    name: K,
    handler: (payload: EventPayload<K>) => void,
  ): Promise<Result<Unlisten>>;
};

export function ipcError(cause: unknown): CoreError {
  return { kind: "ipc", message: cause instanceof Error ? cause.message : String(cause) };
}
