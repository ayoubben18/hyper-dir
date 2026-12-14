// @vitest-environment happy-dom
import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, expect, test } from "vitest";
import { Seg } from "./seg";

afterEach(cleanup);

test("a two-way switch with compact options also comes as one toggle, which picks the other option", () => {
  const picked: string[] = [];
  const seg = (value: "rendered" | "source") => (
    <Seg
      label="Show as"
      name="mode-0"
      value={value}
      options={[
        ["rendered", "Rendered", { short: "R", title: "Rendered" }],
        ["source", "Source", { short: "S", title: "Source" }],
      ]}
      onChange={(option) => picked.push(option)}
    />
  );
  const { rerender } = render(seg("rendered"));

  fireEvent.click(screen.getByRole("button", { name: "Show Source" }));
  rerender(seg("source"));
  fireEvent.click(screen.getByRole("button", { name: "Show Rendered" }));
  expect(picked).toEqual(["source", "rendered"]);
});

test("a switch without compact options has no toggle", () => {
  render(
    <Seg
      label="What to match"
      name="kind"
      value="all"
      options={[
        ["names", "Names only"],
        ["all", "Names and contents"],
      ]}
      onChange={() => {}}
    />,
  );
  expect(screen.queryByRole("button")).toBeNull();
});
