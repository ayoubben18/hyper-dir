// @vitest-environment happy-dom
import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, expect, test } from "vitest";
import { CoreProvider, fakeCore, type OpenTarget, type Split } from "../../core";
import { MarkdownView } from ".";

afterEach(cleanup);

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

function renderMarkdown(text: string) {
  const opened: OpenTarget[] = [];
  const core = fakeCore({
    filesExist: (_worktree, paths) => ({
      revision: 1,
      exist: paths.map((path) => path === "docs/x.md"),
    }),
    windowViewOpen: (target) => {
      opened.push(target);
      return {
        revision: 1,
        projects: {},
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
          collapsed: [],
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
        find={null}
        setFind={() => {}}
      />
    </CoreProvider>,
  );
  return { opened, article: view.container.querySelector("article") as HTMLElement };
}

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
    { worktree: "/code/app", path: "docs/x.md", line: null, where: "beside", keep: true },
    { worktree: "/code/app", path: "docs/x.md", line: 12, where: "here", keep: true },
  ]);

  const gone = screen.getByText("gone");
  expect(gone.closest("a")).toBeNull();
  expect(gone.closest(".missing")?.textContent).toBe("gonenot found");
});
