import type { Token } from "./roles";

export type Request =
  | { type: "highlight"; id: number; text: string; language: string }
  | { type: "cancel"; id: number };

/** One chunk of coloured lines, `from` the index of its first. */
export type Response = { id: number; from: number; lines: Token[][] };
