import type { EntryKind } from "../core";

// Ids are Material Icon Theme file stems; the choices follow its own manifest
// (material-icon-theme/dist/material-icons.json), except that every lockfile shows `lock`.

/** Folder names, lower case. */
const FOLDER_NAMES = {
  src: "folder-src",
  source: "folder-src",
  lib: "folder-lib",
  docs: "folder-docs",
  doc: "folder-docs",
  test: "folder-test",
  tests: "folder-test",
  __tests__: "folder-test",
  spec: "folder-test",
  ".github": "folder-github",
  ".git": "folder-git",
  ".vscode": "folder-vscode",
  node_modules: "folder-node",
  public: "folder-public",
  assets: "folder-resource",
  static: "folder-resource",
  components: "folder-components",
  scripts: "folder-scripts",
  dist: "folder-dist",
  build: "folder-dist",
  out: "folder-dist",
  target: "folder-target",
  config: "folder-config",
  images: "folder-images",
  img: "folder-images",
  styles: "folder-css",
  hooks: "folder-hook",
  utils: "folder-utils",
  "src-tauri": "folder-src-tauri",
} as const;

/** Whole file names, lower case; they win over extensions. */
const FILE_NAMES = {
  "package.json": "nodejs",
  ".nvmrc": "nodejs",
  ".npmrc": "npm",
  "tsconfig.json": "tsconfig",
  "jsconfig.json": "jsconfig",
  "biome.json": "biome",
  "biome.jsonc": "biome",
  "cargo.toml": "rust",
  "rust-toolchain.toml": "rust",
  "tauri.conf.json": "tauri",
  "go.mod": "go-mod",
  "go.sum": "go-mod",
  "pyproject.toml": "python-misc",
  "requirements.txt": "python-misc",
  "package-lock.json": "lock",
  "pnpm-lock.yaml": "lock",
  "yarn.lock": "lock",
  "bun.lock": "lock",
  "bun.lockb": "lock",
  "cargo.lock": "lock",
  ".gitignore": "git",
  ".gitattributes": "git",
  ".gitmodules": "git",
  ".gitkeep": "git",
  dockerfile: "docker",
  ".dockerignore": "docker",
  "docker-compose.yml": "docker",
  "docker-compose.yaml": "docker",
  "compose.yml": "docker",
  "compose.yaml": "docker",
  ".editorconfig": "settings",
  ".prettierrc": "prettier",
  makefile: "makefile",
  "favicon.ico": "favicon",
} as const;

/** Families of names a fixed name can't list. */
const NAME_PATTERNS = [
  [/^\.env(\..+)?$/, "tune"],
  [/^tsconfig\..+\.json$/, "tsconfig"],
  [/^vite\.config\.[cm]?[jt]s$/, "vite"],
  [/^vitest\.config\.[cm]?[jt]s$/, "vitest"],
  [/^\.prettierrc\./, "prettier"],
  [/^readme(\.|$)/, "readme"],
  [/^licen[cs]e(\.|$)/, "license"],
  [/^changelog(\.|$)/, "changelog"],
] as const;

/** Extensions without the dot, lower case; the longest that matches wins (`test.ts` over `ts`). */
const EXTENSIONS = {
  ts: "typescript",
  mts: "typescript",
  cts: "typescript",
  "d.ts": "typescript-def",
  tsx: "react_ts",
  js: "javascript",
  mjs: "javascript",
  cjs: "javascript",
  jsx: "react",
  "test.ts": "test-ts",
  "spec.ts": "test-ts",
  "test.tsx": "test-jsx",
  "spec.tsx": "test-jsx",
  "test.js": "test-js",
  "spec.js": "test-js",
  json: "json",
  jsonc: "json",
  json5: "json",
  md: "markdown",
  markdown: "markdown",
  mdx: "mdx",
  css: "css",
  scss: "sass",
  sass: "sass",
  less: "less",
  html: "html",
  htm: "html",
  xml: "xml",
  plist: "xml",
  rs: "rust",
  py: "python",
  go: "go",
  yaml: "yaml",
  yml: "yaml",
  toml: "toml_light",
  ini: "settings",
  conf: "settings",
  cfg: "settings",
  sh: "console",
  bash: "console",
  zsh: "console",
  fish: "console",
  bat: "console",
  sql: "database",
  png: "image",
  jpg: "image",
  jpeg: "image",
  gif: "image",
  webp: "image",
  avif: "image",
  bmp: "image",
  ico: "image",
  icns: "image",
  svg: "svg",
  lock: "lock",
  woff: "font",
  woff2: "font",
  ttf: "font",
  otf: "font",
  eot: "font",
  pdf: "pdf",
  zip: "zip",
  tar: "zip",
  gz: "zip",
  tgz: "zip",
  bz2: "zip",
  xz: "zip",
  "7z": "zip",
  rar: "zip",
  txt: "document",
  log: "log",
  csv: "table",
  tsv: "table",
  pem: "key",
  key: "key",
  crt: "certificate",
  c: "c",
  h: "h",
  cpp: "cpp",
  cc: "cpp",
  hpp: "cpp",
  java: "java",
  kt: "kotlin",
  swift: "swift",
  rb: "ruby",
  php: "php",
  lua: "lua",
  vue: "vue",
  svelte: "svelte",
  graphql: "graphql",
  gql: "graphql",
  wasm: "webassembly",
  diff: "diff",
  patch: "diff",
} as const;

type Values<T> = T[keyof T];
type FolderIconId = "folder" | Values<typeof FOLDER_NAMES>;
type FileIconId =
  | "file"
  | Values<typeof FILE_NAMES>
  | Values<typeof EXTENSIONS>
  | (typeof NAME_PATTERNS)[number][1];

/** A Material Icon Theme icon this app bundles. */
export type IconId = FileIconId | FolderIconId | `${FolderIconId}-open`;

const folderNames = new Map<string, FolderIconId>(Object.entries(FOLDER_NAMES));
const fileNames = new Map<string, FileIconId>(Object.entries(FILE_NAMES));
const extensions = new Map<string, FileIconId>(Object.entries(EXTENSIONS));

/**
 * The icon for a file or folder, from its name alone (no path, no contents), ignoring case.
 * A file is matched by its whole name, then a name family, then its longest known extension,
 * else `file`; a folder by its name, else `folder`, with the `-open` variant when `open`.
 */
export function iconOf(name: string, kind: EntryKind, open = false): IconId {
  const lower = name.toLowerCase();
  if (kind === "folder") {
    const folder = folderNames.get(lower) ?? "folder";
    return open ? `${folder}-open` : folder;
  }
  const named = fileNames.get(lower) ?? NAME_PATTERNS.find(([pattern]) => pattern.test(lower))?.[1];
  if (named) return named;
  // Every dot after the first character starts a candidate extension, longest first.
  for (let dot = lower.indexOf(".", 1); dot !== -1; dot = lower.indexOf(".", dot + 1)) {
    const icon = extensions.get(lower.slice(dot + 1));
    if (icon) return icon;
  }
  return "file";
}
