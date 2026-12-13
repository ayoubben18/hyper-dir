import { useCallback, useEffect, useRef, useState } from "react";
import type { Commands, CoreError, EventName, EventPayload, Result } from "./core";
import { useCore } from "./provider";

type AnyCommand = (...args: never[]) => Promise<Result<unknown>>;

export type CommandState<C extends AnyCommand> = {
  run: (...args: Parameters<C>) => ReturnType<C>;
  pending: boolean;
  error?: CoreError;
};

/** Runs one core command; `error` holds the last run's failure until the next run. */
export function useCommand<C extends AnyCommand>(pick: (commands: Commands) => C): CommandState<C> {
  const core = useCore();
  const command = pick(core.commands);
  const [pending, setPending] = useState(false);
  const [error, setError] = useState<CoreError>();

  const run = useCallback(
    async (...args: Parameters<C>) => {
      setPending(true);
      setError(undefined);
      const result = await command(...args);
      setPending(false);
      if (result.status === "error") setError(result.error);
      return result;
    },
    [command],
  ) as CommandState<C>["run"];

  return { run, pending, error };
}

/** Listens to a core event that is a stream, not state, for as long as the component is mounted. */
export function useCoreEvent<K extends EventName>(
  name: K,
  handler: (payload: EventPayload<K>) => void,
) {
  const core = useCore();
  const latest = useRef(handler);
  latest.current = handler;

  useEffect(() => {
    let unlisten: (() => void) | undefined;
    let closed = false;
    void core
      .listen(name, (payload) => latest.current(payload))
      .then((listening) => {
        if (listening.status === "error") return;
        if (closed) listening.data();
        else unlisten = listening.data;
      });
    return () => {
      closed = true;
      unlisten?.();
    };
  }, [core, name]);
}
