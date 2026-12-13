import { expect, test } from "vitest";
import { findInLines } from "./match";

const lines = ["const Find = find(a.b);", "FIND (find) a+b", "nothing here"];

test("a lowercase query matches any case, every match on a line, in reading order", () => {
  expect(findInLines(lines, "find")).toEqual([
    { line: 0, start: 6, end: 10 },
    { line: 0, start: 13, end: 17 },
    { line: 1, start: 0, end: 4 },
    { line: 1, start: 6, end: 10 },
  ]);
});

test("an uppercase letter in the query makes it case-sensitive", () => {
  expect(findInLines(lines, "Find")).toEqual([{ line: 0, start: 6, end: 10 }]);
});

test("regex metacharacters in the query match themselves", () => {
  expect(findInLines(lines, "a.b")).toEqual([{ line: 0, start: 18, end: 21 }]);
  expect(findInLines(lines, "a+b")).toEqual([{ line: 1, start: 12, end: 15 }]);
  expect(findInLines(lines, "(find)")).toEqual([{ line: 1, start: 5, end: 11 }]);
});
