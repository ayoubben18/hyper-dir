import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { App } from "./App";
import { CoreProvider, tauriCore } from "./core";

const root = document.getElementById("root");
if (!root) throw new Error("index.html has no #root");

createRoot(root).render(
  <StrictMode>
    <CoreProvider core={tauriCore()}>
      <App />
    </CoreProvider>
  </StrictMode>,
);
