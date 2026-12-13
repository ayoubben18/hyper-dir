/// <reference lib="webworker" />
// The Highlighter's Web Worker: Shiki with its pure-JS regex engine (no CSP change), grammars
// loaded on first use from the app's own chunks.
import { createHighlighterCore } from "@shikijs/core";
import { createJavaScriptRegexEngine } from "@shikijs/engine-javascript";
import { bundledLanguages } from "shiki/langs";
import type { Request, Response } from "./protocol";
import { ROLE_THEME, roleOf, type Token } from "./roles";

const CHUNK = 500;

const shiki = createHighlighterCore({
  themes: [ROLE_THEME],
  langs: [],
  engine: createJavaScriptRegexEngine({ forgiving: true }),
});
const running = new Set<number>();

self.onmessage = ({ data }: MessageEvent<Request>) => {
  if (data.type === "cancel") {
    running.delete(data.id);
    return;
  }
  running.add(data.id);
  void colour(data.id, data.text, data.language).finally(() => running.delete(data.id));
};

async function colour(id: number, text: string, language: string) {
  const highlighter = await shiki;
  const grammar = bundledLanguages[language as keyof typeof bundledLanguages];
  if (!grammar) return;
  if (!highlighter.getLoadedLanguages().includes(language)) {
    await highlighter.loadLanguage(grammar);
  }
  const lines = text.split(/\r?\n/);
  let grammarState: ReturnType<typeof highlighter.codeToTokens>["grammarState"];
  for (let from = 0; from < lines.length; from += CHUNK) {
    // Yields between chunks so a cancel can arrive.
    await new Promise((resume) => setTimeout(resume));
    if (!running.has(id)) return;
    const result = highlighter.codeToTokens(lines.slice(from, from + CHUNK).join("\n"), {
      lang: language,
      theme: ROLE_THEME.name,
      grammarState,
    });
    grammarState = result.grammarState;
    const response: Response = { id, from, lines: result.tokens.map(merged) };
    self.postMessage(response);
  }
}

// Neighbours of one role become one Token, so a line carries few.
function merged(line: { content: string; color?: string }[]): Token[] {
  const tokens: Token[] = [];
  for (const { content, color } of line) {
    const role = roleOf(color);
    const last = tokens.at(-1);
    if (last?.role === role) last.text += content;
    else tokens.push({ text: content, role });
  }
  return tokens;
}
