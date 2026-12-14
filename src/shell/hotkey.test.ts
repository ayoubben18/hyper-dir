import { expect, test } from "vitest";
import { acceleratorOf, glyphsOf } from "./hotkey";

const press = (
  code: string,
  held: Partial<Record<"ctrl" | "alt" | "shift" | "meta", true>> = {},
) => ({
  code,
  ctrlKey: held.ctrl ?? false,
  altKey: held.alt ?? false,
  shiftKey: held.shift ?? false,
  metaKey: held.meta ?? false,
});

test("a key press records its accelerator, and a press of only modifiers records nothing yet", () => {
  expect(acceleratorOf(press("Space", { ctrl: true, alt: true }))).toBe("Ctrl+Alt+Space");
  expect(acceleratorOf(press("KeyA", { meta: true, shift: true }))).toBe("Shift+Super+A");
  expect(acceleratorOf(press("Digit1", { alt: true }))).toBe("Alt+1");
  expect(acceleratorOf(press("AltLeft", { ctrl: true, alt: true }))).toBeNull();
  expect(acceleratorOf(press("MetaRight", { meta: true }))).toBeNull();
});

test("an accelerator shows as macOS writes it", () => {
  expect(glyphsOf("Ctrl+Alt+Space")).toBe("⌃⌥Space");
  expect(glyphsOf("Shift+Super+A")).toBe("⇧⌘A");
});
