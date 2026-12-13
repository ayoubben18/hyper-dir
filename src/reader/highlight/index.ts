// The Highlighter seam: the only code that knows Shiki (see docs/seams/highlighter.md).
import type { Request, Response } from "./protocol";
import type { Token } from "./roles";

export { type Language, languageOf, languageOfFence } from "./languages";
export type { Role, Token } from "./roles";

/** One text being coloured in the Highlighter's worker. */
export type Highlighting = {
  /** The Tokens of line `index` (from 0), or null while it is not coloured yet: render it plain. */
  line(index: number): Token[] | null;
  /** Called after each chunk of lines is coloured; returns the unsubscribe. */
  subscribe(onChunk: () => void): () => void;
  /** Stops colouring; call when the text or language changes or the view goes. */
  dispose(): void;
};

const PLAIN: Highlighting = { line: () => null, subscribe: () => () => {}, dispose() {} };

let worker: Worker | undefined;
const chunkHandlers = new Map<number, (response: Response) => void>();
let lastId = 0;

/** Starts colouring `text` from line 1, in chunks; a null `language` stays plain. */
export function highlight(text: string, language: string | null): Highlighting {
  if (language === null) return PLAIN;
  if (!worker) {
    worker = new Worker(new URL("./worker.ts", import.meta.url), { type: "module" });
    worker.onmessage = ({ data }: MessageEvent<Response>) => chunkHandlers.get(data.id)?.(data);
  }
  const id = ++lastId;
  const lines: Token[][] = [];
  const subscribers = new Set<() => void>();
  chunkHandlers.set(id, ({ from, lines: chunk }) => {
    chunk.forEach((tokens, i) => {
      lines[from + i] = tokens;
    });
    for (const onChunk of subscribers) onChunk();
  });
  const send = (request: Request) => worker?.postMessage(request);
  send({ type: "highlight", id, text, language });
  return {
    line: (index) => lines[index] ?? null,
    subscribe(onChunk) {
      subscribers.add(onChunk);
      return () => subscribers.delete(onChunk);
    },
    dispose() {
      chunkHandlers.delete(id);
      send({ type: "cancel", id });
    },
  };
}
