# Read-only caret

**Interface:**
- `useCaret(ref, on?)` from `src/reader/caret.ts` is the only way a view shows a text caret. It returns the props to spread on the element `ref` points at (`contentEditable`, no spellcheck or autocorrect, `aria-readonly`, `data-caret`), or nothing when `on` is false.
- `VirtualRows`' `caret` prop calls it for the code and Diff views; `MarkdownView` calls it for rendered Markdown.

Invariants:
- The view is editable only so WebKit draws a caret. Every edit is cancelled on `beforeinput`; an IME composition, which cannot be cancelled, is undone on `input`. No edit may reach the DOM React owns.
- Line numbers, diff marks, buttons, SVGs and images are `-webkit-user-modify: read-only` (`[data-caret]` rules in `reader.css`), so the caret skips them. Links and buttons handle their own clicks.

**Files:**
- `src/reader/caret.ts` — `useCaret`
- `src/reader/reader.css` — the `[data-caret]` rules

**Callers never:** set `contentEditable` themselves, or spread the props without the hook.
**Check:** `grep -rln 'contentEditable' src | grep -v '^src/reader/caret.ts'`
**Status:** settled
