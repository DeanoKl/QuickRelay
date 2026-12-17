import { GUI } from "../data/content";
import type { Direction } from "../types";
import { DPad } from "./DPad";
import { IconCheck, IconChevronDown } from "./Icons";

type QuickChatsPanelProps = {
  /** Rendered slot text for the edited slot; null keeps the data value. */
  slotText: string | null;
  slotRef?: (el: HTMLElement | null) => void;
  slotState: "idle" | "focus" | "typed" | "saved";
  tokenActive: boolean;
  channelTeam: boolean;
  /** Which slot is being highlighted (the one under discussion). */
  highlightEdit?: boolean;
  id: string;
};

/** Split "text {clock} text" into pieces so tokens render in the accent colour. */
function renderWithTokens(text: string) {
  const parts = text.split(/(\{\w+\})/g);
  return parts.map((part, i) =>
    /^\{\w+\}$/.test(part) ? (
      <span key={i} className="token-inline">
        {part}
      </span>
    ) : (
      <span key={i}>{part}</span>
    )
  );
}

const SECOND_PRESS: Direction[] = ["Up", "Down", "Left", "Right"];

/**
 * The Quick Chats view: preset rail, Primary/Secondary menu tabs, the token
 * insert bar and four category panels of four slots (D-Pad second press, text,
 * channel, enable, remove) mirroring the app's EditChatsView.
 */
export function QuickChatsPanel({
  slotText,
  slotRef,
  slotState,
  tokenActive,
  channelTeam,
  highlightEdit = false,
  id,
}: QuickChatsPanelProps) {
  const edit = GUI.editSlot;
  return (
    <div className="qc" id={id}>
      <aside className="qc__presets as__panel">
        <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center", marginBottom: "0.6cqw" }}>
          <h3 className="as__panel-title" style={{ fontSize: "1.35cqw" }}>
            Presets ({GUI.presets.length})
          </h3>
        </div>
        <div style={{ display: "flex", flexDirection: "column", gap: "0.3cqw" }}>
          {GUI.presets.map((p, i) => (
            <div key={p.name} className="qc__preset" data-active={i === 0}>
              <span>{p.name}</span>
              <span className="qc__preset-count">{p.count}</span>
            </div>
          ))}
        </div>
      </aside>

      <div className="qc__main">
        <div className="qc__head">
          <div className="qc__menu-tabs" aria-hidden="true">
            {(["Primary", "Secondary"] as const).map((m) => (
              <span key={m} className="qc__menu-tab" data-active={m === "Primary"}>
                {m === "Primary" && (
                  <span
                    className="qc__menu-pill"
                    style={{ left: "0.25cqw", width: "calc(50% - 0.25cqw)", transition: "left var(--duration-medium) var(--ease-out)" }}
                  />
                )}
                <span>
                  {m === "Primary" ? "Primary menu" : "Secondary menu"} · Ctrl+{m === "Primary" ? "1" : "2"}
                </span>
              </span>
            ))}
          </div>
          <div className="qc__toolbar">
            <span className="as__btn">New preset</span>
            <span>Copy as Share Code</span>
            <span className="as__label">Import</span>
          </div>
        </div>

        <div className="qc__grid">
          {GUI.categories.map((cat, ci) => (
            <section key={cat.first} className="qc-cat" data-first={cat.first} aria-label={`${cat.first} category`}>
              <header className="qc-cat__head">
                <DPad direction={cat.first} tone="app" />
                <h4 className="qc-cat__title">
                  <span className="qc-cat__first">{cat.first}</span>
                  <span className="qc-cat__hint"> Press</span>
                </h4>
                <span className="qc-cat__count">4</span>
              </header>
              {cat.slots.map((slot, ri) => {
                const isEdit = ci === edit.category && ri === edit.row;
                const text = isEdit && slotText !== null ? slotText : slot.text;
                const channel = isEdit && channelTeam ? "Team" : slot.channel;
                return (
                  <div
                    key={`${cat.first}-${ri}`}
                    className="qc-slot"
                    data-disabled={!slot.enabled}
                    data-highlight={highlightEdit && isEdit ? "true" : undefined}
                  >
                    <DPad direction={SECOND_PRESS[ri] ?? "Up"} tone="app" />
                    <span className="as__input" data-state={isEdit ? slotState : "idle"}>
                      {/* The story writes this slot's text and toggles the caret's `hidden`
                          attribute directly, so the caret renders here and React leaves it alone. */}
                      <span ref={isEdit ? slotRef : undefined} className="qc-slot__text">
                        {renderWithTokens(text || " ")}
                        {isEdit && <span className="caret" hidden={slotState !== "focus" && slotState !== "typed"} />}
                      </span>
                    </span>
                    <span className="as__select" data-change={isEdit && channelTeam ? "true" : undefined}>
                      {channel}
                      <IconChevronDown size={10} />
                    </span>
                    <span className="as__check" data-checked={slot.enabled}>
                      {slot.enabled && <IconCheck size={10} />}
                    </span>
                    <span className="as__close">×</span>
                  </div>
                );
              })}
            </section>
          ))}
        </div>

        <div className="qc__tokens">
          <span className="qc__tokens-label">Insert</span>
          {GUI.tokenBar.map((token) => (
            <span key={token} className="qc-token" data-active={tokenActive && token === "{clock}"}>
              {token}
            </span>
          ))}
        </div>
      </div>
    </div>
  );
}

