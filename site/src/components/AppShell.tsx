import { useEffect, useRef } from "react";
import type { ReactNode } from "react";
import { GUI } from "../data/content";
import { Logo } from "./Logo";
import { NavIcon } from "./Icons";
import type { GuiState } from "../types";

type AppShellProps = {
  state: GuiState;
  /** The panel region: QuickChatsPanel, ControlsPanel, ScoreTracker or GameView. */
  children: ReactNode;
  /** Instance suffix for a11y ids so the hero and walkthrough never collide. */
  id: string;
  className?: string;
  saved?: boolean;
  activeIndex: number;
  onSelectNav?: (id: string) => void;
};

const DIVIDERS_BEFORE = new Set(["overlays", "backups"]);

/**
 * The QuickRelay window replica: 8-item sidebar and the 5cqw top bar, both
 * rebuilt to the app's own geometry (220 px sidebar, 48 px topbar, 13 px nav,
 * 11 px mono badges). Everything is sized in cqw so it scales with its screen
 * container instead of being transformed.
 */
export function AppShell({
  state,
  children,
  id,
  className,
  saved = false,
  activeIndex,
  onSelectNav,
}: AppShellProps) {
  const badge = state.paused ? "PAUSED" : "ACTIVE";
  const navRef = useRef<HTMLElement>(null);

  // The active marker is placed from the live row geometry: the app's menu has
  // dividers and a variable row height, so an index-times-a-constant would drift.
  useEffect(() => {
    const nav = navRef.current;
    if (!nav) return;
    const rows = Array.from(nav.querySelectorAll<HTMLElement>(".as__nav-btn"));
    const row = rows[activeIndex];
    const marker = nav.querySelector<HTMLElement>(".as__nav-indicator");
    if (!row || !marker) return;
    marker.style.transform = `translateY(${row.offsetTop}px)`;
    marker.style.height = `${row.offsetHeight}px`;
  }, [activeIndex]);
  return (
    <div className={className ? `as ${className}` : "as"} data-view={state.view}>
      <aside className="as__sidebar" aria-label="Application menu (preview)">
        <div className="as__brand">
          <Logo size={30} />
          <div>
            <div className="as__brand-name">QuickRelay</div>
            <span className="as__brand-sub">{GUI.subtitle}</span>
          </div>
        </div>
        <nav className="as__nav" aria-label="Sections (preview)" ref={navRef}>
          <span
            className="as__nav-indicator"
            aria-hidden="true"
            style={{ transition: "transform var(--duration-medium) var(--ease-out), height var(--duration-medium) var(--ease-out)" }}
          />
          {GUI.nav.map((item) => (
            <div key={item.id}>
              {DIVIDERS_BEFORE.has(item.id) && <div className="as__nav-divider" aria-hidden="true" />}
              <div
                className="as__nav-btn"
                data-active={state.tab === item.id}
                role={onSelectNav ? "button" : undefined}
                tabIndex={onSelectNav ? 0 : undefined}
                onClick={onSelectNav ? () => onSelectNav(item.id) : undefined}
                onKeyDown={
                  onSelectNav
                    ? (e) => {
                        if (e.key === "Enter" || e.key === " ") {
                          e.preventDefault();
                          onSelectNav(item.id);
                        }
                      }
                    : undefined
                }
              >
                <NavIcon label={item.label} size={16} />
                {item.label}
              </div>
            </div>
          ))}
        </nav>
      </aside>

      <div className="as__main">
        <header className="as__topbar">
          <div className="as__topbar-group">
            <span className="as__badge" data-tone={state.paused ? "warn" : "ok"}>
              {badge}
            </span>
            <span className="as__badge">{state.channel}</span>
            <span className="as__badge">{GUI.menu.toUpperCase()} MENU</span>
            <span className="as__preset-name">{GUI.presetName}</span>
          </div>
          <div className="as__topbar-group">
            {saved && (
              <span className="as__badge" data-tone="cyan" id={`${id}-saved`}>
                {GUI.savedNote}
              </span>
            )}
            <span className="as__btn">{state.enabled ? "Pause App" : "Enable App"}</span>
          </div>
        </header>
        <div className="as__content">{children}</div>
      </div>
    </div>
  );
}
