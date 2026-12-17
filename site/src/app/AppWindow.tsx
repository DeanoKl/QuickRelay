import { useEffect, useRef, type ReactNode } from "react";
import { AppLogo } from "./AppLogo";
import "./app-tokens.css";
import "./app-replica.css";

/**
 * The app window, rebuilt from `src/App.tsx` with the same class names, the same
 * nav items, the same icons, and the same inline styles, so it is a 1:1 render
 * and not an interpretation of the app. The only additions are the `qr-shot`
 * wrapper (a fixed 1280x800 stage that the page scales) and `data-focus`
 * attributes the walkthrough uses to point at a control.
 *
 * Anything driven by the story (the active tab, the badges, the save note,
 * whether the app is paused) comes in as props. Nothing here is invented.
 */

export type AppTab =
  | "chats"
  | "controls"
  | "counter"
  | "overlays"
  | "options"
  | "backups"
  | "wizard"
  | "logs";

export const NAV_ITEMS: Array<{ id: AppTab; label: string; icon: string }> = [
  { id: "chats", label: "Quick Chats", icon: "M4 5h16v10H9l-5 4V5z" },
  { id: "controls", label: "Buttons & Keys", icon: "M6 9h12a3 3 0 0 1 3 3v1a3 3 0 0 1-3 3H6a3 3 0 0 1-3-3v-1a3 3 0 0 1 3-3zM8 11v3M6.5 12.5h3M16 12h.01M18 13.5h.01" },
  { id: "counter", label: "Score Tracker", icon: "M5 20V10M12 20V4M19 20v-7" },
  { id: "overlays", label: "In-Game Overlays", icon: "M3 5h18v12H3zM8 21h8M12 17v4" },
  { id: "options", label: "Look & Feel", icon: "M12 3a9 9 0 1 0 0 18c1 0 1.5-.8 1.5-1.5 0-.9-.7-1.2-.7-2 0-.8.7-1.5 1.5-1.5H17a4 4 0 0 0 4-4c0-5-4-9-9-9zM7.5 11h.01M10 7.5h.01M14.5 7.5h.01" },
  { id: "backups", label: "Backups", icon: "M4 7h16v13H4zM4 7l2-3h12l2 3M10 12h4" },
  { id: "wizard", label: "Setup Guide", icon: "M12 3l2.5 5 5.5.8-4 3.9.9 5.5L12 15.6 7.1 18.2l.9-5.5-4-3.9 5.5-.8z" },
  { id: "logs", label: "Activity Log", icon: "M5 4h14v16H5zM8 8h8M8 12h8M8 16h5" },
];

export type AppWindowState = {
  tab: AppTab;
  enabled: boolean;
  channel: string;
  menu: "Primary" | "Secondary";
  presetName: string;
  saveNote: string | null;
  progress: number;
  /** Scrolls the named row into view as the story follows the control it binds. */
  reveal?: string;
};

type Props = {
  state: AppWindowState;
  children: ReactNode;
  /** The region the walkthrough is pointing at, for the focus ring. */
  focus?: string | null;
};

export function AppWindow({ state, children, focus }: Props) {
  const scrollRef = useRef<HTMLDivElement>(null);

  // The app scrolls its own content area; the story follows the control it is
  // describing the way a person would, rather than cropping the window. Computed
  // from the live box so it holds at every stage size.
  useEffect(() => {
    const el = scrollRef.current;
    if (!el || !state.reveal) return;
    const target = el.querySelector<HTMLElement>(`[data-reveal="${state.reveal}"]`);
    if (!target) return;
    const elBox = el.getBoundingClientRect();
    const rowBox = target.getBoundingClientRect();
    const wanted = el.scrollTop + (rowBox.top - elBox.top) - (elBox.height - rowBox.height) / 2;
    el.scrollTop = Math.max(0, Math.min(el.scrollHeight - el.clientHeight, wanted));
  }, [state.reveal]);

  return (
    <div className="qr-shot" data-focus-region={focus ?? undefined}>
      <div className="app-shell">
        <aside className="sidebar">
          <div className="sidebar-brand" style={{ display: "flex", alignItems: "center", gap: "10px" }}>
            <AppLogo size={30} />
            <div>
              <h1>QuickRelay</h1>
              <span style={{ fontSize: "11px", color: "var(--text-secondary)" }}>
                Local Quick-Chat Utility
              </span>
            </div>
          </div>

          {NAV_ITEMS.map((item, idx) => (
            <div key={item.id}>
              {(idx === 3 || idx === 5) && <div className="nav-divider" />}
              <button className={`nav-btn ${state.tab === item.id ? "active" : ""}`} data-focus={focus === `nav-${item.id}` ? "target" : undefined}>
                <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.8" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
                  <path d={item.icon} />
                </svg>
                {item.label}
              </button>
            </div>
          ))}
        </aside>

        <div className="main-area">
          <header className="topbar">
            <div style={{ display: "flex", alignItems: "center", gap: "10px" }}>
              <span className={`badge ${state.enabled ? "badge-ok" : "badge-warn"}`}>
                {state.enabled ? "ACTIVE" : "PAUSED"}
              </span>
              <span className="badge badge-muted">{state.channel}</span>
              <button
                type="button"
                className={`badge ${state.menu === "Secondary" ? "badge-ok" : "badge-muted"}`}
                style={{ border: "none", cursor: "pointer" }}
                title="Click to switch between Primary and Secondary quick-chat menus"
              >
                {state.menu.toUpperCase()} MENU
              </button>
              <span style={{ color: "var(--text-secondary)", fontSize: "12px" }}>{state.presetName}</span>
            </div>

            <div style={{ display: "flex", alignItems: "center", gap: "10px" }}>
              {state.saveNote && (
                <span style={{ fontSize: "11px", color: "var(--accent-cyan)" }}>{state.saveNote}</span>
              )}
              <button className={`btn ${state.enabled ? "" : "btn-primary"}`} data-focus={focus === "pause" ? "target" : undefined}>
                {state.enabled ? "Pause App" : "Enable App"}
              </button>
            </div>
          </header>

          <div className="content-scroll" ref={scrollRef}>{children}</div>
        </div>
      </div>
    </div>
  );
}
