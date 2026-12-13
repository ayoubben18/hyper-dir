import { getCurrentWindow } from "@tauri-apps/api/window";
import { commands, events } from "./bindings";
import { type Commands, type Core, ipcError, type Result } from "./core";

function isCoreError(value: unknown): boolean {
  return typeof value === "object" && value !== null && "kind" in value && "message" in value;
}

// A Tauri-level failure (unknown command, bad arguments, ACL denial) either throws or
// arrives as a bare string in the error slot; both become an `ipc` CoreError.
function neverThrows(
  command: (...args: never[]) => Promise<Result<unknown>>,
): (...args: never[]) => Promise<Result<unknown>> {
  return async (...args) => {
    try {
      const result = await command(...args);
      if (result.status === "error" && !isCoreError(result.error)) {
        return { status: "error", error: ipcError(result.error) };
      }
      return result;
    } catch (cause) {
      return { status: "error", error: ipcError(cause) };
    }
  };
}

export function tauriCore(): Core {
  const wrapped = Object.fromEntries(
    Object.entries(commands).map(([name, command]) => [name, neverThrows(command)]),
  ) as Commands;
  // Listening through the Window hears app-wide events and those emitted to this Window
  // only; a bare listen would also hear Window state emitted to other Windows.
  const currentWindow = getCurrentWindow();

  return {
    commands: wrapped,
    async listen(name, handler) {
      try {
        const unlisten = await events[name](currentWindow).listen((event) =>
          handler(event.payload),
        );
        return { status: "ok", data: unlisten };
      } catch (cause) {
        return { status: "error", error: ipcError(cause) };
      }
    },
  };
}
