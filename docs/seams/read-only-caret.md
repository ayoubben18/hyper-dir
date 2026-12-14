# Read-only caret

**Interface:**
- `useCaret(ref, on?)` from `src/reader/caret.ts` is the only way a view shows a text caret. It returns `props` to spread on the element `ref` points at (`contentEditable`, no spellcheck or autocorrect, `aria-readonly`, `data-caret`; nothing when `on` is false) and `drawn`, the key for the content under it.
- `VirtualRows`' `caret` prop calls it for the code and Diff views; `MarkdownView` calls it for rendered Markdown.

Invariants:
- The view is editable only so WebKit draws a caret. Every edit is cancelled on `beforeinput`; an IME composition, which cannot be cancelled, is ended by leaving the view, and anything that still lands (`input`) bumps `drawn` so React redraws the content. Never `execCommand("undo")`: the page's one undo stack also holds the Find bar's typing.
- Line numbers, diff marks, buttons, SVGs and images are `-webkit-user-modify: read-only` (`[data-caret]` rules in `reader.css`), so the caret skips them. Links and buttons handle their own clicks and keep the pointer; text shows the I-beam.

**Files:**
- `src/reader/caret.ts` — `useCaret`
- `src/reader/reader.css` — the `[data-caret]` rules

**Callers never:** set `contentEditable` themselves, or spread the props without the hook.
**Check:** `grep -rln 'contentEditable' src | grep -v '^src/reader/caret.ts'`
**Status:** settled
