/// <reference types="vitest/config" />
import react from "@vitejs/plugin-react";
import { defineConfig } from "vite";

// Tauri expects a fixed port and must see Rust compile errors in the terminal.
export default defineConfig({
  plugins: [react()],
  clearScreen: false,
  server: { port: 1420, strictPort: true, watch: { ignored: ["**/src-tauri/**"] } },
  build: { target: "safari16" },
  // ES workers can split: the Highlighter's grammars load as chunks of their own.
  worker: { format: "es" },
  test: { include: ["src/**/*.test.{ts,tsx}"], passWithNoTests: true },
});
