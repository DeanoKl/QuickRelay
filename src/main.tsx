import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import "./styles/tokens.css";
import { App } from "./App";
import { StatusOverlay } from "./overlays/StatusOverlay";
import { PreviewOverlay } from "./overlays/PreviewOverlay";
import { CounterOverlay } from "./overlays/CounterOverlay";
import { ClockOverlay } from "./overlays/ClockOverlay";
import { RegionPicker } from "./overlays/RegionPicker";
import { SnapGuidesLayer } from "./overlays/SnapGuidesLayer";
import { VignetteOverlay } from "./overlays/VignetteOverlay";

const params = new URLSearchParams(window.location.search);
const overlay = params.get("overlay");

if (overlay) {
  document.documentElement.classList.add("is-overlay");
  document.documentElement.style.background = "transparent";
  document.body.style.background = "transparent";
}

createRoot(document.getElementById("root")!).render(
  <StrictMode>
    {overlay === "status" ? (
      <StatusOverlay />
    ) : overlay === "preview" ? (
      <PreviewOverlay />
    ) : overlay === "counter" ? (
      <CounterOverlay />
    ) : overlay === "clock" ? (
      <ClockOverlay />
    ) : overlay === "picker" ? (
      <RegionPicker />
    ) : overlay === "vignette" ? (
      <VignetteOverlay />
    ) : overlay === "guides" ? (
      <SnapGuidesLayer />
    ) : (
      <App />
    )}
  </StrictMode>
);
