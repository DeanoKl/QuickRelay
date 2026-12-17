import { useState, type ReactElement } from "react";
import {
  FEATURES,
  FEATURES_HEADING,
  MODE_DEMO,
  OCR_DEMO,
  THEMES,
  TOKEN_DEMO,
  type FeatureId,
} from "../data/content";
import { IconCheck, IconChevronDown } from "./Icons";

/* --- Demos: each performs the claim beside it, using the app's own strings. --- */

function TokensDemo() {
  const [slot, setSlot] = useState<number | null>(null);
  return (
    <div className="demo-tokens">
      <p className="demo-tokens__out">
        <span>Enemy rotating in, </span>
        <span className="token">{slot === 1 ? "3:58" : "{clock}"}</span>
        <span> left, </span>
        <span className="token">{slot === 2 ? "+1" : "{score_diff}"}</span>
        <button
          type="button"
          className="demo-tokens__mode ui-dim ui-focus"
          onClick={() => setSlot((s) => (s === null ? 1 : s === 1 ? 2 : null))}
        >
          {slot === null ? "as typed" : slot === 1 ? "clock readable" : TOKEN_DEMO.fallbackNote}
        </button>
      </p>
      <div className="demo-tokens__bar" role="group" aria-label="Insert a token">
        {TOKEN_DEMO.tokens.map((t, i) => (
          <button
            key={t}
            type="button"
            className="demo-tokens__chip"
            aria-pressed={slot === i || (slot === 1 && t === "clock")}
            onClick={() => setSlot(i === 0 ? 1 : null)}
          >
            {`{${t}}`}
          </button>
        ))}
      </div>
    </div>
  );
}

function ModesDemo() {
  const [mode, setMode] = useState<(typeof MODE_DEMO.modes)[number]>("Double");
  return (
    <div className="demo-modes">
      <span
        className="demo-modes__pill"
        aria-hidden="true"
        style={{
          width: `calc((100% - 2 * var(--space-1)) / 4)`,
          left: `calc(var(--space-1) + ${MODE_DEMO.modes.indexOf(mode)} * (100% - 2 * var(--space-1)) / 4)`,
          transition: "left var(--duration-small) var(--ease-out)",
        }}
      />
      {MODE_DEMO.modes.map((m) => (
        <button
          key={m}
          type="button"
          className="demo-modes__btn"
          aria-pressed={m === mode}
          onClick={() => setMode(m)}
        >
          {m}
        </button>
      ))}
      <p className="demo-modes__readout">
        <span className="data">Direction Up</span>
        <span>{MODE_DEMO.readout[mode]}</span>
      </p>
    </div>
  );
}

function OverlayDemo() {
  const [px, setPx] = useState(18);
  return (
    <div className="demo-drag">
      <span className="demo-drag__guide" data-center="true" style={{ left: "50%" }} />
      <span className="demo-drag__guide" data-center="true" style={{ top: "50%", bottom: "auto", height: 1, right: 0 }} />
      <span className="demo-drag__guide" style={{ left: "33.333%" }} />
      <span className="demo-drag__guide" style={{ left: "66.666%" }} />
      <span
        className="demo-drag__pad"
        style={{
          left: `calc(50% - 20% + ${px}px)`,
          top: "calc(50% - 22%)",
          transition: px <= 16 || px >= 400 ? "left 260ms var(--ease-snap)" : undefined,
        }}
        aria-hidden="true"
      >
        <span className="demo-drag__pad-title">PRIMARY MENU</span>
        <span>Great pass!</span>
        <span>All yours.</span>
      </span>
      <span className="demo-drag__hint">centre · thirds · quarters · golden</span>
      <label className="demo-drag__controls">
        <span className="sr-only">Overlay offset from the centre line in pixels</span>
        <input
          type="range"
          min={0}
          max={360}
          step={2}
          value={px}
          onChange={(e) => setPx(Number(e.target.value))}
        />
        <span className="demo-drag__value">{px <= 16 ? "snapped · centre" : `${px} px from centre`}</span>
      </label>
    </div>
  );
}

function ThemesDemo() {
  const [i, setI] = useState(0);
  const theme = THEMES[i] ?? THEMES[0];
  return (
    <div className="demo-themes">
      <div
        className="demo-theme-card"
        style={{
          background: theme.canvas,
          borderColor: theme.accent,
          color: theme.ink,
        }}
      >
        <span className="demo-theme-card__line" style={{ background: theme.panel }} />
        <span className="demo-theme-card__line demo-theme-card__line--short" style={{ background: theme.panel }} />
        <span className="demo-theme-card__swatch" style={{ background: theme.accent }} />
      </div>
      <div className="demo-themes__row">
        <span className="demo-themes__name">{theme.name}</span>
        <button type="button" className="demo-themes__next" onClick={() => setI((n) => (n + 1) % THEMES.length)}>
          Next theme
        </button>
      </div>
      <div className="demo-themes__dots" role="group" aria-label="Theme">
        {THEMES.map((t, idx) => (
          <button
            key={t.name}
            type="button"
            className="demo-themes__dot"
            style={{ background: t.accent }}
            aria-pressed={idx === i}
            aria-label={t.name}
            onClick={() => setI(idx)}
          />
        ))}
      </div>
    </div>
  );
}

function OcrDemo() {
  const [armed, setArmed] = useState(true);
  return (
    <div className="demo-score">
      <div className="demo-score__strip" aria-hidden="true">
        <span data-team="blue">{armed ? 3 : "?"}</span>
        <span className="demo-score__clock">{armed ? "1:12" : "--:--"}</span>
        <span data-team="orange">{armed ? 2 : "?"}</span>
      </div>
      <div className="demo-score__form">
        <button type="button" className="demo-themes__next" aria-pressed={armed} onClick={() => setArmed((v) => !v)}>
          {armed ? "Reading on" : "Reading off"}
        </button>
        <p className="demo-score__msg">
          {armed ? (
            <>
              <span className="token">+1</span>
              <span> left, 1:12</span>
            </>
          ) : (
            <>
              <span className="token">{"{score_diff}"}</span>
              <span> left, </span>
              <span className="token">{"{clock}"}</span>
              <span> · {OCR_DEMO.note}</span>
            </>
          )}
        </p>
      </div>
    </div>
  );
}

function DesktopDemo() {
  return (
    <ul className="demo-build">
      <li className="demo-build__row">
        <IconCheck size={14} />
        <b>QuickRelay_x64-setup.exe</b>
        <span>installs for you only</span>
      </li>
      <li className="demo-build__row">
        <IconCheck size={14} />
        <b>portable.flag</b>
        <span>data folder beside the exe</span>
      </li>
      <li className="demo-build__row">
        <IconCheck size={14} />
        <b>QuickRelay</b>
        <span>in the system tray</span>
      </li>
      <li className="demo-build__row" data-off="true">
        <IconCheck size={14} />
        <b>admin rights</b>
        <span>never asked for</span>
      </li>
    </ul>
  );
}

const DEMOS: Record<FeatureId, () => ReactElement> = {
  tokens: TokensDemo,
  modes: ModesDemo,
  overlays: OverlayDemo,
  themes: ThemesDemo,
  ocr: OcrDemo,
  desktop: DesktopDemo,
};

/**
 * The features sheet: a specification list, not a card grid. Each row states
 * the feature and its measured spec, and opens one demo that performs the
 * claim. Only the open row mounts its demo, so the page runs one live widget
 * at a time.
 */
export function FeatureSheet() {
  const [open, setOpen] = useState<FeatureId | null>("tokens");
  return (
    <section className="section section--divided" id="features" aria-labelledby="features-heading">
      <div className="container">
        <header className="features__head">
          <p className="eyebrow">Features</p>
          <h2 id="features-heading" className="display">
            {FEATURES_HEADING.title}
          </h2>
          <p className="lede">{FEATURES_HEADING.lede}</p>
        </header>

        <div className="fl">
          {FEATURES.map((f) => {
            const Demo = DEMOS[f.id];
            const isOpen = open === f.id;
            return (
              <div key={f.id} className="fl__row" data-open={isOpen || undefined}>
                <button
                  type="button"
                  className="fl__head"
                  aria-expanded={isOpen}
                  aria-controls={isOpen ? `demo-${f.id}` : undefined}
                  onClick={() => setOpen(isOpen ? null : f.id)}
                >
                  <span className="fl__name">{f.name}</span>
                  <span className="fl__spec">{f.spec}</span>
                  <IconChevronDown size={18} className="fl__toggle" />
                </button>
                <p className="fl__desc">{f.desc}</p>
                {isOpen && (
                  <div className="fl__demo" id={`demo-${f.id}`}>
                    <Demo />
                  </div>
                )}
              </div>
            );
          })}
        </div>
      </div>
    </section>
  );
}
