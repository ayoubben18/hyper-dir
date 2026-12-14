import { diffWordsWithSpace } from "diff";
import type { Span } from "../../core";

/** Past this many characters a line is not word-diffed: the cost grows with the square. */
const LONGEST_LINE = 500;

/** The changed words of a removed line and the added line paired with it, as UTF-16 spans. */
export type WordMarks = { old: Span[]; new: Span[] };

/**
 * The words that differ between a removed line and its paired added line; null when either
 * is too long, or when over half the words differ (the lines were rewritten, not edited).
 */
export function wordMarks(oldLine: string, newLine: string): WordMarks | null {
  if (oldLine.length > LONGEST_LINE || newLine.length > LONGEST_LINE) return null;
  const marks: WordMarks = { old: [], new: [] };
  let same = 0;
  let differ = 0;
  let atOld = 0;
  let atNew = 0;
  for (const part of diffWordsWithSpace(oldLine, newLine)) {
    const length = part.value.length;
    if (part.removed) {
      marks.old.push({ start: atOld, end: atOld + length });
      atOld += length;
      differ += wordsIn(part.value);
    } else if (part.added) {
      marks.new.push({ start: atNew, end: atNew + length });
      atNew += length;
      differ += wordsIn(part.value);
    } else {
      atOld += length;
      atNew += length;
      same += 2 * wordsIn(part.value);
    }
  }
  return differ > same ? null : marks;
}

/** Whitespace is a token to the word diff but no word: counting it would hide a rewrite. */
function wordsIn(text: string): number {
  return text.split(/\s+/).filter(Boolean).length;
}
