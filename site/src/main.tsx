import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { App } from "./App";
// Side-effect import: the kit attaches itself to window.BetterUI.
import "./lib/interaction-kit.js";
import "./styles/index.css";

const container = document.getElementById("root");
if (!container) {
  throw new Error("Missing #root element");
}

// Press feedback, key bloom and segmented controls: one listener set for the whole page.
declare global {
  interface Window {
    BetterUI?: { init: (scope?: Document | HTMLElement) => { destroy: () => void } };
  }
}
window.BetterUI?.init(document);

createRoot(container).render(
  <StrictMode>
    <App />
  </StrictMode>
);
