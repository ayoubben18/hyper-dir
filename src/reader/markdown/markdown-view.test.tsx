// @vitest-environment happy-dom
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";
import {
  CoreProvider,
  fakeCore,
  type OpenTarget,
  type Settings,
  type Split,
  type Theme,
  type ThemeColors,
} from "../../core";
import type { Find } from "../find";
import { MarkdownView } from ".";

const mermaid = vi.hoisted(() => ({
  initialize: vi.fn(),
  render: vi.fn(async (_id: string, text: string) => {
    if (text.includes("oops")) throw new Error("Parse error on line 2");
    return {
      svg: '<svg viewBox="0 0 1000 400"><a href="https://example.com/x"><text>drawn</text></a></svg>',
    };
  }),
}));
vi.mock("mermaid", () => ({ default: mermaid }));
// Fences stay uncoloured here: the Highlighter runs in a Worker, which happy-dom lacks.
vi.mock("../use-highlighting", () => ({ useHighlighting: () => null }));

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

const file = { worktree: "/code/app", path: "README.md" };
const split: Split = {
  tab: file,
  top: 1,
  line: null,
  mode: "rendered",
  view: "file",
  against: "all",
  style: null,
};

function renderMarkdown(text: string, find: Find | null = null) {
  const opened: OpenTarget[] = [];
  const browsed: string[] = [];
  const core = fakeCore({
    themesGet: () => ({ revision: 1, entries: [], light: theme("light"), dark: theme("dark") }),
    settingsGet: () => ({ ...SETTINGS, appearance: "dark" }),
    externalOpen: (url) => {
      browsed.push(url);
      return null;
    },
    // Plain, case-sensitive matching is enough here: the core's matcher has its own tests.
    searchInLines: (lines, query) => ({
      kind: "found",
      matches: lines.flatMap((line, at) =>
        [...line.matchAll(new RegExp(query.text, "g"))].map((m) => ({
          line: at,
          start: m.index,
          end: m.index + query.text.length,
        })),
      ),
    }),
    filesExist: (_worktree, paths) => ({
      revision: 1,
      exist: paths.map((path) => path === "docs/x.md"),
    }),
    windowViewOpen: (target) => {
      opened.push(target);
      return {
        revision: 1,
        expanded: {},
        sidebar: { place: { kind: "projects" }, pins: [], recents: [], openGroups: [] },
        tabs: [],
        splits: [split],
        focused: 0,
        git: { open: false, worktree: null },
        search: {
          open: false,
          query: "",
          namesOnly: false,
          regex: false,
          matchCase: false,
          wholeWord: false,
          scope: { kind: "all" },
        },
        visibility: {
          projects: { kind: "all", hidden: [] },
          worktrees: { kind: "all", hidden: [] },
        },
        shown: [],
      };
    },
  });
  const view = render(
    <CoreProvider core={core}>
      <MarkdownView
        text={text}
        file={file}
        split={split}
        index={0}
        find={find}
        setFind={() => {}}
      />
    </CoreProvider>,
  );
  return {
    opened,
    browsed,
    core,
    article: view.container.querySelector("article") as HTMLElement,
  };
}

const SETTINGS: Settings = {
  appearance: "dark",
  density: "roomy",
  textSize: "small",
  lightTheme: "builtin/light",
  darkTheme: "builtin/dark",
  terminalApp: "",
  diffStyle: "unified",
  searchHotkey: "Ctrl+Alt+Space",
  launchAtLogin: false,
  zoom: 100,
  revision: 1,
};

/** A Theme whose every colour names its kind, so a diagram shows which Theme coloured it. */
function theme(kind: Theme["kind"]): Theme {
  const colors = new Proxy({} as ThemeColors, { get: (_, key) => `${kind}-${String(key)}` });
  return { id: `builtin/${kind}`, name: kind, kind, colors, fonts: { ui: "UI", code: "Code" } };
}

test("a mermaid fence is drawn as a diagram in the shown Theme, and a broken one stays code", async () => {
  const { article } = renderMarkdown(
    [
      "```mermaid",
      "graph LR",
      "  A --> B",
      "```",
      "",
      "```mermaid",
      "graph LR",
      "  oops",
      "```",
    ].join("\n"),
  );

  await waitFor(() => expect(article.querySelector(".mermaid svg")?.textContent).toBe("drawn"));
  expect(mermaid.initialize).toHaveBeenCalledWith(
    expect.objectContaining({
      securityLevel: "strict",
      themeVariables: expect.objectContaining({ primaryTextColor: "dark-text" }),
    }),
  );
  expect(await screen.findByText("Diagram not drawn: Parse error on line 2")).toBeTruthy();
  expect(article.querySelector("pre")?.textContent).toContain("oops");
});

test("a diagram's link opens in the browser, not in the app's window", async () => {
  const { article, browsed } = renderMarkdown("```mermaid\ngraph LR\n  A --> B\n```");

  const label = await waitFor(() => {
    const text = article.querySelector(".mermaid text");
    if (!text) throw new Error("not drawn yet");
    return text;
  });
  const click = new MouseEvent("click", { bubbles: true, cancelable: true });
  label.dispatchEvent(click);

  expect(click.defaultPrevented).toBe(true);
  await waitFor(() => expect(browsed).toEqual(["https://example.com/x"]));
});

test("every render of a diagram takes a new id, so Mermaid never removes the one on screen", async () => {
  mermaid.render.mockClear();
  const { core } = renderMarkdown("```mermaid\ngraph LR\n  A --> B\n```");
  await waitFor(() => expect(mermaid.render).toHaveBeenCalled());

  core.emit("themesChanged", {
    revision: 2,
    entries: [],
    light: theme("light"),
    dark: theme("dark"),
  });

  await waitFor(() => expect(mermaid.render.mock.calls.length).toBeGreaterThan(1));
  const ids = mermaid.render.mock.calls.map(([id]) => id);
  expect(new Set(ids).size).toBe(ids.length);
});

test("raw HTML that could run or restyle the app is removed and details stay", () => {
  const { article } = renderMarkdown(
    [
      "<script>window.ran = true</script>",
      '<iframe src="https://example.com"></iframe>',
      "<style>body { display: none }</style>",
      "",
      "<details><summary>More</summary>",
      "",
      "Inside",
      "",
      "</details>",
    ].join("\n"),
  );

  expect(article.querySelector("script, iframe, style")).toBeNull();
  expect(article.textContent).not.toContain("display: none");
  expect(article.textContent).not.toContain("window.ran");
  expect(article.querySelector("details summary")?.textContent).toBe("More");
});

test("a link to a file in the Worktree opens it beside, at its line, and a missing one is not found", async () => {
  const { opened } = renderMarkdown(
    "See [the plan](docs/x.md), [line twelve](docs/x.md:12) and [gone](docs/missing.md).",
  );

  fireEvent.click(await screen.findByRole("link", { name: "the plan" }));
  fireEvent.click(screen.getByText("line twelve"), { metaKey: true });
  expect(opened).toEqual([
    { worktree: "/code/app", path: "docs/x.md", line: null, split: "beside", keep: true },
    { worktree: "/code/app", path: "docs/x.md", line: 12, split: "here", keep: true },
  ]);

  const gone = screen.getByText("gone");
  expect(gone.closest("a")).toBeNull();
  expect(gone.closest(".missing")?.textContent).toBe("gonenot found");
});

test("Find counts the matches in the rendered text, not the source, and steps through them", async () => {
  const find: Find = { text: "plan", regex: false, matchCase: false, wholeWord: false, asked: 1 };
  renderMarkdown("# The plan\n\nA [plan](https://example.com) and `plan`s.\n\n<!-- plan -->", find);

  const count = await screen.findByText("1 of 3");
  fireEvent.keyDown(screen.getByRole("textbox", { name: "Find in file" }), { key: "Enter" });
  await waitFor(() => expect(count.textContent).toBe("2 of 3"));
});

test("Find brings a match that sits under the Find bar out from under it", async () => {
  // The view is 400px tall; the match is in it, but in the top 40px the Find bar covers.
  const bar = (element: HTMLElement, px: number) => (element.classList.contains("find") ? px : 0);
  vi.spyOn(HTMLElement.prototype, "offsetTop", "get").mockImplementation(function (
    this: HTMLElement,
  ) {
    return bar(this, 8);
  });
  vi.spyOn(HTMLElement.prototype, "offsetHeight", "get").mockImplementation(function (
    this: HTMLElement,
  ) {
    return bar(this, 32);
  });
  vi.spyOn(Element.prototype, "getBoundingClientRect").mockReturnValue(
    DOMRect.fromRect({ x: 0, y: 0, width: 300, height: 400 }),
  );
  vi.spyOn(Range.prototype, "getBoundingClientRect").mockReturnValue(
    DOMRect.fromRect({ x: 20, y: 10, width: 60, height: 20 }),
  );
  const scrolled = vi.spyOn(Element.prototype, "scrollTop", "set");
  const find: Find = { text: "Value", regex: false, matchCase: false, wholeWord: false, asked: 1 };
  renderMarkdown("# Value Score\n\nText.", find);

  await screen.findByText("1 of 1");
  // Scrolled up, so the match moves down past the bar.
  await waitFor(() => expect(scrolled.mock.calls.some(([top]) => top < 0)).toBe(true));
});

test("an @path reference to a file in the Worktree opens it; others stay text", async () => {
  const { opened, article } = renderMarkdown(
    "Read @docs/x.md. Not @gone.md, me@docs/x.md or `@docs/x.md`.",
  );

  fireEvent.click(await screen.findByRole("link", { name: "@docs/x.md" }));
  expect(opened).toEqual([
    { worktree: "/code/app", path: "docs/x.md", line: null, split: "beside", keep: true },
  ]);
  expect(screen.getAllByRole("link")).toHaveLength(1);
  expect(article.textContent).toBe("Read @docs/x.md. Not @gone.md, me@docs/x.md or @docs/x.md.");
  expect(article.querySelector(".missing")).toBeNull();
});
