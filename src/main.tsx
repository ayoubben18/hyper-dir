import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { CoreProvider, tauriCore } from "./core";
import { Shell } from "./shell/shell";
import { ThemeRoot } from "./theme";

const root = document.getElementById("root");
if (!root) throw new Error("index.html has no #root");

createRoot(root).render(
  <StrictMode>
    <CoreProvider core={tauriCore()}>
      <ThemeRoot>
        <Shell />
      </ThemeRoot>
    </CoreProvider>
  </StrictMode>,
);
