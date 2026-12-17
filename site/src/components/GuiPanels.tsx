import { GUI } from "../data/content";
import type { Direction } from "../types";
import { DPad } from "./DPad";
import { IconCheck, IconGamepad, IconKeyboard, IconLock, IconSend, IconUnlock } from "./Icons";
import { NumberRoll } from "./NumberRoll";

const STANDARD_SPLIT = new Map<string, Direction>([
  ["Direction Up", "Up"],
  ["Direction Down", "Down"],
  ["Direction Left", "Left"],
  ["Direction Right", "Right"],
]);

type ControlsPanelProps = {
  listen: "idle" | "listening" | "captured";
  capturedKey: string;
  /** The row the walkthrough edits (index into GUI.bindings) and its mode while the story plays. */
  editRow: number;
  mode: "Single" | "Double" | "Triple" | "Hold";
};

/**
 * Buttons & Keys: one controller strip across the top, then the binding table
 * on the left and the chat-key / target facts on the right. The row layout is
 * the app's ControlsView: action, trigger, press mode, remove.
 */
export function ControlsPanel({ listen, capturedKey, editRow, mode }: ControlsPanelProps) {
  return (
    <div className="ck">
      <div className="ck__controllers as__panel">
        <span className="ck__controllers-group">
          <IconGamepad size={16} />
          {GUI.controller}
        </span>
        <span className="ck-chip" data-tone={listen === "captured" ? "captured" : undefined}>
          {listen === "captured" ? capturedKey : "Connected"}
        </span>
      </div>

      <div className="ck__grid">
        <div className="as__panel ck__list">
          <header className="ck__list-head">
            <h3 className="as__panel-title">Bindings</h3>
            <span
              className="ck-chip"
              data-tone={listen === "listening" ? "listen" : listen === "captured" ? "captured" : undefined}
            >
              {listen === "listening" ? "Listening…" : listen === "captured" ? capturedKey : "Listen"}
            </span>
          </header>
          <div className="ck-row ck-row--head" aria-hidden="true">
            <span />
            <span>Action</span>
            <span />
            <span>Trigger</span>
            <span>Mode</span>
            <span />
          </div>
          {GUI.bindings.map((b, i) => {
            const editing = i === editRow;
            const actionDir = STANDARD_SPLIT.get(b.action);
            const trigger = editing && capturedKey ? capturedKey : b.key;
            const activeMode = editing ? mode : b.mode;
            return (
              <div key={b.id} className="ck-row" data-highlight={editing && capturedKey ? "true" : undefined}>
                {actionDir ? <DPad direction={actionDir} active={actionDir} tone="app" /> : <span />}
                <span className="ck-row__action">{b.action}</span>
                <span className="ck-row__arrow" aria-hidden="true">
                  ·
                </span>
                <span className="ck-row__trigger">
                  {trigger ? (
                    <span className="ck-chip" data-tone={editing && capturedKey ? "captured" : undefined}>
                      {trigger}
                    </span>
                  ) : (
                    <span className="ck-chip" data-tone="listen">
                      Not bound
                    </span>
                  )}
                  {b.device === "Keyboard" ? <IconKeyboard size={14} /> : <IconGamepad size={14} />}
                </span>
                <span className="ck-seg" aria-hidden="true">
                  {(["Single", "Double", "Triple", "Hold"] as const).map((m) => (
                    <span key={m} data-active={m === activeMode ? "true" : undefined}>
                      {m}
                    </span>
                  ))}
                </span>
                <span className="as__close" aria-hidden="true">
                  ×
                </span>
              </div>
            );
          })}
        </div>

        <div className="ck__side">
          <section className="as__panel">
            <h3 className="as__panel-title">Game chat keys</h3>
            <div className="ck-keys" aria-hidden="true">
              {GUI.chatKeys.map((k) => (
                <label key={k.label} className="ck-key">
                  <span className="as__label">{k.label}</span>
                  <span className="as__input">{k.key}</span>
                </label>
              ))}
            </div>
          </section>

          <section className="ck-fact">
            <div className="ck-fact__row">
              <span>Target process</span>
              <b>{GUI.process}</b>
            </div>
            <div className="ck-fact__row">
              <span>Chat open delay</span>
              <b>{GUI.chatOpenDelay}</b>
            </div>
            <div className="ck-fact__row">
              <span>Foreground</span>
              <b className="ok">In game only</b>
            </div>
          </section>
        </div>
      </div>
    </div>
  );
}

type ScoreTrackerProps = {
  value: number;
  sent: boolean;
  reduced?: boolean;
};

/** Score Tracker: the session counter, streaks, and the match history the app keeps. */
export function ScoreTracker({ value, sent, reduced = false }: ScoreTrackerProps) {
  const s = GUI.score;
  const rows = sent ? [s.newRow, ...s.history] : [...s.history];
  return (
    <div className="st">
      <header className="st__score as__panel">
        <span className="st__score-label">{s.label}</span>
        <span className="st__number">
          <NumberRoll id="session-score" value={value} signed={false} reduced={reduced} />
        </span>
        {sent && <span className="st__delta" data-sent="true">+1</span>}
        <p className="st__caption">
          {sent ? s.captionAfter : s.captionBefore}
        </p>
        <div className="st__form" aria-hidden="true">
          <span className="as__input" data-state={sent ? "saved" : "idle"}>
            {sent ? "saved" : "+1"}
          </span>
          <span className="keycap">Enter</span>
        </div>
      </header>

      <div className="st__streak">
        <span className="st__streak-text">
          <b>{s.currentStreak}</b> {s.streakLabel.toLowerCase()}
        </span>
        <span className="st__streak-row" aria-hidden="true">
          {[...s.streakPips, ...(sent ? (["W"] as const) : [])].map((r, i) => (
            <span
              key={`${r}-${i}`}
              className="st__pip"
              data-result={r}
              data-new={sent && i === s.streakPips.length ? "true" : undefined}
            >
              {r}
            </span>
          ))}
          <span className="st__streak-text" style={{ marginLeft: "auto" }}>
            <b>{s.bestStreak}</b> {s.bestLabel.toLowerCase()}
          </span>
        </span>
      </div>

      <div className="st__history">
        <div className="st__table">
          <div className="st__tr st__tr--head" aria-hidden="true">
            <span>When</span>
            <span>Preset</span>
            <span>Result</span>
            <span>Δ</span>
          </div>
          {rows.map((r, i) => (
            <div key={`${r.when}-${i}`} className={`st__tr${sent && i === 0 ? " st__tr--new" : ""}`}>
              <span className="data">{r.when}</span>
              <span>{r.preset}</span>
              <span data-tone={r.result}>{r.result === "W" ? "Won" : "Lost"}</span>
              <span className="data">{r.delta > 0 ? `+${r.delta}` : r.delta}</span>
            </div>
          ))}
        </div>
        <div className="st__export" aria-hidden="true">
          <span className="as__btn">Export CSV</span>
        </div>
      </div>
    </div>
  );
}

type OverlaysPanelProps = {
  /** Whether overlays are unlocked for dragging in the layout preview. */
  unlocked: boolean;
  /** Show the snap guides in the cards' mini previews (only while unlocked). */
  guides: boolean;
};

/** A 16:9 mini stage inside each overlay card, drawn to the app's own overlay layouts. */
function OverlayThumb({ index, unlocked }: { index: number; unlocked: boolean }) {
  const guides = unlocked ? (
    <>
      <span className="thumb-guide" data-center="true" style={{ left: "50%" }} />
      <span className="thumb-guide" data-center="true" style={{ top: "50%", bottom: "auto", right: 0, height: 1 }} />
    </>
  ) : null;
  if (index === 0) {
    return (
      <span className="ov-card__thumb" aria-hidden="true">
        {guides}
        <span className="thumb-status">
          <b>QuickRelay</b>
          <i />
        </span>
      </span>
    );
  }
  if (index === 1) {
    return (
      <span className="ov-card__thumb" aria-hidden="true">
        {guides}
        <span className="thumb-preview">
          <em>PRIMARY MENU</em>
          <u />
          <u />
          <u />
        </span>
      </span>
    );
  }
  if (index === 2) {
    return (
      <span className="ov-card__thumb" aria-hidden="true">
        {guides}
        <span className="thumb-counter">
          <em>SESSION SCORE</em>
          <b>+3</b>
        </span>
      </span>
    );
  }
  return (
    <span className="ov-card__thumb" aria-hidden="true">
      {guides}
      <span className="thumb-clock">
        <b>1:12</b>
        <i>3 - 2</i>
      </span>
    </span>
  );
}

/** In-Game Overlays: the layout mode, the toggles, and the four overlay cards. */
export function OverlaysPanel({ unlocked }: OverlaysPanelProps) {
  const o = GUI.overlays;
  return (
    <div className="ov">
      <header className="ov__head">
        <h3 className="as__panel-title">{o.title}</h3>
        <div className="ov__lead">
          <p>{o.lead}</p>
        </div>
      </header>

      <div className="ov__toggles" aria-hidden="true">
        {o.toggles.map((t) => (
          <span key={t.label} className="ov__toggle">
            <span className="as__check" data-checked={t.checked}>
              {t.checked && <IconCheck size={10} />}
            </span>
            {t.label}
          </span>
        ))}
      </div>

      <p className="ov__note">{o.note}</p>

      <div className="ov__grid">
        {o.cards.map((c, i) => (
          <div key={c.title} className="ov-card">
            <div>
              <div className="ov-card__head">
                <span className="ov-card__title">{c.title}</span>
                <span className="ov-card__enabled">
                  <span className="as__check" data-checked={c.enabled}>
                    {c.enabled && <IconCheck size={10} />}
                  </span>
                  {c.enabled ? "On" : "Off"}
                </span>
              </div>
              <div className="ov-card__sliders">
                <div className="ov-slider">
                  <span>Opacity</span>
                  <span className="ov-slider__track">
                    <span className="ov-slider__knob" style={{ left: c.opacity }} />
                  </span>
                  <span className="ov-slider__value">{c.opacity}</span>
                </div>
              </div>
            </div>
            <OverlayThumb index={i} unlocked={unlocked} />
          </div>
        ))}
      </div>
    </div>
  );
}

type ChatLine = { from: string; text: string; tone?: "ally" | "enemy" | "system" };

const SECOND_PRESS: Direction[] = ["Up", "Down", "Left", "Right"];

type GameViewProps = {
  /** In-game chat lines, bottom left, oldest first. */
  chat: ChatLine[];
  /** The quick chat preview overlay: null while it is closed. */
  overlay: null | {
    direction: Direction | null;
    selected: number;
    locked: boolean;
  };
  guides: boolean;
  toast?: string | null;
  /** Session score on the counter overlay. */
  score: number;
  clock: string;
};

/**
 * The match: a replay screen with the app's overlays floating over it at the
 * size they really are. Every overlay here is rebuilt from the app's own
 * markup: the preview's PRIMARY MENU header, the amber "Press direction…"
 * prompt that turns into four Ready rows, the SESSION SCORE / LOCKED header,
 * and the clock's cyan-amber scoreline.
 */
export function GameView({ chat, overlay, guides, toast, score, clock }: GameViewProps) {
  const reading = GUI.scoreStrip;
  return (
    <div className="gv">
      <div className="gv__field" aria-hidden="true">
        <span className="gv__touchline" />
        <span className="gv__circle" />
        <span className="gv__circle gv__circle--small" />
        <span className="gv__car" />
        <span className="gv__ball" />
        <span className="gv__scorestrip">
          <b>{reading.blue}</b>
          <span>{reading.clock}</span>
          <b>{reading.orange}</b>
        </span>
        <span className="gv__boost-label">100</span>
        <span className="gv__note">Overlays drawn at their real size</span>
      </div>

      {guides && (
        <div className="snap-guides" data-on="true" aria-hidden="true">
          {[50, 33.33, 66.66, 25, 75].map((x) => (
            <span key={`x${x}`} className="snap-guides__guide" data-axis="x" data-center={x === 50} style={{ left: `${x}%` }} />
          ))}
          {[50, 33.33, 66.66].map((y) => (
            <span key={`y${y}`} className="snap-guides__guide" data-axis="y" data-center={y === 50} style={{ top: `${y}%` }} />
          ))}
          <span className="snap-guides__label">16 px snap</span>
        </div>
      )}

      <div className="ovl ovl-status" aria-hidden="true">
        <div className="ovl-status__row">
          <span className="ovl-status__name">{GUI.status.name}</span>
          <span className="ovl-status__line">
            <span className="ovl-status__dot" data-on="true" />
            {GUI.status.state}
          </span>
        </div>
        <span className="ovl-status__line">
          {GUI.status.preset} · Team · Y
        </span>
      </div>

      {overlay && (
        <div className="ovl ovl-preview" data-locked={overlay.locked} aria-label="Quick chat preview overlay">
          <div className="ovl-preview__head">
            <span className="ovl-preview__title">PRIMARY MENU</span>
            <span className="ovl-preview__dir" data-empty={overlay.direction === null}>
              {overlay.direction ? (
                <>
                  <DPad direction={overlay.direction} active={overlay.direction} tone="app" />
                  {overlay.direction}
                </>
              ) : (
                "Press direction…"
              )}
            </span>
          </div>
          <div className="ovl-preview__rows">
            {SECOND_PRESS.map((dir, i) => (
              <div key={dir} className="ovl-preview__row" data-selected={overlay.direction !== null && i === overlay.selected}>
                <DPad direction={dir} active={null} tone="app" />
                <span>{overlay.direction ? GUI.overlay.rows[i] : GUI.overlay.readyLabel}</span>
              </div>
            ))}
          </div>
          <div className="ovl-preview__hold" aria-hidden="true">
            <div className="ovl-preview__hold-track">
              <span style={{ transform: `scaleX(${overlay.direction && overlay.selected > 0 ? 0.62 : 0})` }} />
            </div>
            <span className="ovl-preview__hold-label">{GUI.overlay.holdLabel}</span>
          </div>
          <span className="ovl__lock" data-locked={overlay.locked}>
            {overlay.locked ? <IconLock size={10} /> : <IconUnlock size={10} />}
            {overlay.locked ? "Click-through" : "Draggable"}
          </span>
        </div>
      )}

      <div className="ovl ovl-counter" aria-hidden="true">
        <div className="ovl-counter__row">
          <span className="ovl-counter__label">SESSION SCORE</span>
          <span className="ovl-counter__state">LOCKED</span>
        </div>
        <span className="ovl-counter__value">{score >= 0 ? `+${score}` : score}</span>
      </div>

      <div className="ovl ovl-clock" aria-hidden="true">
        <span className="ovl-clock__time">{clock}</span>
        <span className="ovl-clock__score">
          <b data-tone="blue">{reading.blue}</b>
          <span>-</span>
          <b data-tone="amber">{reading.orange}</b>
        </span>
      </div>

      <ol className="gv__chat" aria-label="In-game chat">
        {chat.map((line, i) => (
          <li key={`${line.from}-${i}`} className="gv__chat-line" data-tone={line.tone ?? "ally"} data-new={i === chat.length - 1 && toast ? "true" : undefined}>
            <b>{line.from}</b>
            <span>{line.text}</span>
          </li>
        ))}
      </ol>

      {toast ? (
        <div className="sent-toast" role="status">
          <IconSend size={14} />
          <span>{toast}</span>
        </div>
      ) : null}

      <div className="gv__hud" aria-hidden="true">
        <span className="gv__corners" />
        <span className="gv__boost">
          <span />
        </span>
      </div>
    </div>
  );
}

