import { expect, test } from "vitest";
import type { Span } from "../../core";
import { wordMarks } from "./words";

const marked = (line: string, spans: Span[]) =>
  spans.map(({ start, end }) => line.slice(start, end));

test("a removed line and its paired added line mark only the words that differ", () => {
  const removed = "let total = price * count;";
  const added = "let total = price * amount;";

  const marks = wordMarks(removed, added);

  expect(marks && marked(removed, marks.old)).toEqual(["count"]);
  expect(marks && marked(added, marks.new)).toEqual(["amount"]);
});

test("word marks are skipped on a line over 500 characters and on a pair rewritten more than half", () => {
  const long = `${"word ".repeat(100)}end`;

  expect(wordMarks(long, `${long}s`)).toBeNull();
  expect(wordMarks("one two three four", "five six seven four")).toBeNull();
});
