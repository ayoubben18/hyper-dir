/** Modifiers in the global-shortcut syntax, in the order macOS shows them, with their glyphs. */
const MODIFIERS = [
  ["ctrlKey", "Ctrl", "⌃"],
  ["altKey", "Alt", "⌥"],
  ["shiftKey", "Shift", "⇧"],
  ["metaKey", "Super", "⌘"],
] as const;

const GLYPHS: Record<string, string> = {
  CTRL: "⌃",
  CONTROL: "⌃",
  ALT: "⌥",
  OPTION: "⌥",
  SHIFT: "⇧",
  SUPER: "⌘",
  CMD: "⌘",
  COMMAND: "⌘",
  CMDORCTRL: "⌘",
  CMDORCONTROL: "⌘",
  COMMANDORCTRL: "⌘",
  COMMANDORCONTROL: "⌘",
};

type KeyPress = Pick<KeyboardEvent, "code" | "ctrlKey" | "altKey" | "shiftKey" | "metaKey">;

/**
 * The accelerator a key press records, in the global-shortcut syntax (`Ctrl+Alt+Space`), or
 * `null` while only modifiers are down. The key is the physical one (`event.code`), so the
 * keyboard layout and Option's dead keys don't change it.
 */
export function acceleratorOf(press: KeyPress): string | null {
  const { code } = press;
  if (/^(Shift|Control|Alt|Meta|OS)(Left|Right)$|^(Fn|CapsLock)$/.test(code)) return null;
  const key = code.replace(/^(Key|Digit)(?=.$)/, "");
  const modifiers = MODIFIERS.filter(([held]) => press[held]).map(([, name]) => name);
  return [...modifiers, key].join("+");
}

/** An accelerator as macOS shows it: `Ctrl+Alt+Space` → `⌃⌥Space`. */
export function glyphsOf(accelerator: string): string {
  return accelerator
    .split("+")
    .map((part) => GLYPHS[part.toUpperCase()] ?? part)
    .join("");
}
