import { languageNames } from "@shikijs/langs";

/** A Shiki grammar's name, as `languageOf` returns it. */
export type Language = string;

const NAMES = new Set(languageNames);

// Extensions and file names that are not themselves a grammar's name.
const BY_EXTENSION: Record<string, Language> = {
  ts: "typescript",
  mts: "typescript",
  cts: "typescript",
  js: "javascript",
  mjs: "javascript",
  cjs: "javascript",
  rs: "rust",
  py: "python",
  rb: "ruby",
  md: "markdown",
  yml: "yaml",
  sh: "shellscript",
  bash: "shellscript",
  zsh: "shellscript",
  h: "c",
  hpp: "cpp",
  cc: "cpp",
  cxx: "cpp",
  cs: "csharp",
  kt: "kotlin",
  kts: "kotlin",
  ex: "elixir",
  exs: "elixir",
  hs: "haskell",
  jl: "julia",
  ps1: "powershell",
  tf: "terraform",
  htm: "html",
  gql: "graphql",
  clj: "clojure",
  erl: "erlang",
  ml: "ocaml",
  proto: "protobuf",
  svg: "xml",
  plist: "xml",
  m: "objective-c",
  pl: "perl",
  lock: "toml",
};

const BY_NAME: Record<string, Language> = {
  dockerfile: "docker",
  makefile: "make",
  "cmakelists.txt": "cmake",
  gemfile: "ruby",
  rakefile: "ruby",
  ".env": "dotenv",
  ".bashrc": "shellscript",
  ".zshrc": "shellscript",
  "package-lock.json": "json",
  "pnpm-lock.yaml": "yaml",
  "yarn.lock": "yaml",
};

/** The grammar for `path` by its file name or extension; null for plain text. */
export function languageOf(path: string): Language | null {
  const name = path.slice(path.lastIndexOf("/") + 1).toLowerCase();
  const dot = name.lastIndexOf(".");
  const extension = dot > 0 ? name.slice(dot + 1) : "";
  const found =
    BY_NAME[name] ??
    (name.startsWith(".env.") ? "dotenv" : undefined) ??
    BY_EXTENSION[extension] ??
    extension;
  return NAMES.has(found) ? found : null;
}

/** The grammar for a fenced code block's info word (`ts`, `rust`, `sh`, …); null for plain text. */
export function languageOfFence(info: string): Language | null {
  return languageOf(`fence.${info}`);
}
