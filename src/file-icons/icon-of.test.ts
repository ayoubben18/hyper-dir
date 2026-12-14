import { describe, expect, it } from "vitest";
import { iconOf } from "./icon-of";

describe("iconOf", () => {
  it("names a file by its extension", () => {
    expect(iconOf("main.ts", "file")).toBe("typescript");
    expect(iconOf("app.tsx", "file")).toBe("react_ts");
    expect(iconOf("index.js", "file")).toBe("javascript");
    expect(iconOf("data.json", "file")).toBe("json");
    expect(iconOf("notes.md", "file")).toBe("markdown");
    expect(iconOf("lib.rs", "file")).toBe("rust");
    expect(iconOf("logo.png", "file")).toBe("image");
    expect(iconOf("icon.svg", "file")).toBe("svg");
    expect(iconOf("Geist.woff2", "file")).toBe("font");
  });

  it("prefers the longest extension", () => {
    expect(iconOf("rows.test.ts", "file")).toBe("test-ts");
    expect(iconOf("bindings.d.ts", "file")).toBe("typescript-def");
    expect(iconOf("release.tar.gz", "file")).toBe("zip");
  });

  it("names a file by its exact name before its extension", () => {
    expect(iconOf("package.json", "file")).toBe("nodejs");
    expect(iconOf("tsconfig.json", "file")).toBe("tsconfig");
    expect(iconOf("biome.json", "file")).toBe("biome");
    expect(iconOf("Cargo.toml", "file")).toBe("rust");
    expect(iconOf("pnpm-lock.yaml", "file")).toBe("lock");
    expect(iconOf("Cargo.lock", "file")).toBe("lock");
    expect(iconOf("Dockerfile", "file")).toBe("docker");
    expect(iconOf("README.md", "file")).toBe("readme");
  });

  it("names dotfiles and their families", () => {
    expect(iconOf(".gitignore", "file")).toBe("git");
    expect(iconOf(".env", "file")).toBe("tune");
    expect(iconOf(".env.local", "file")).toBe("tune");
    expect(iconOf("tsconfig.node.json", "file")).toBe("tsconfig");
    expect(iconOf("vite.config.ts", "file")).toBe("vite");
    expect(iconOf(".eslintrc.json", "file")).toBe("json");
  });

  it("ignores case", () => {
    expect(iconOf("SCREEN.PNG", "file")).toBe("image");
    expect(iconOf("dockerfile", "file")).toBe("docker");
    expect(iconOf("Package.JSON", "file")).toBe("nodejs");
  });

  it("falls back to the plain file icon", () => {
    expect(iconOf("notes", "file")).toBe("file");
    expect(iconOf("archive.unknownext", "file")).toBe("file");
    expect(iconOf(".hidden", "file")).toBe("file");
    expect(iconOf("trailing.", "file")).toBe("file");
  });

  it("names folders, open or closed", () => {
    expect(iconOf("src", "folder")).toBe("folder-src");
    expect(iconOf("src", "folder", true)).toBe("folder-src-open");
    expect(iconOf("Docs", "folder")).toBe("folder-docs");
    expect(iconOf("tests", "folder")).toBe("folder-test");
    expect(iconOf(".github", "folder", true)).toBe("folder-github-open");
    expect(iconOf("node_modules", "folder")).toBe("folder-node");
    expect(iconOf("whatever", "folder")).toBe("folder");
    expect(iconOf("whatever", "folder", true)).toBe("folder-open");
  });

  it("never names a file after a folder, or a folder after a file", () => {
    expect(iconOf("src", "file")).toBe("file");
    expect(iconOf("package.json", "folder")).toBe("folder");
  });
});
