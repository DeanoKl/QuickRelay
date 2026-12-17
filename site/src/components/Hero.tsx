import { useEffect, useRef, useState } from "react";
import { GUI, HERO, WALKTHROUGH } from "../data/content";
import type { Direction } from "../types";
import { AppStage } from "../app/AppStage";
import { AppWindow } from "../app/AppWindow";
import { ChatsView } from "../app/ChatsView";
import { slotsFor, windowState } from "../app/adapt";
import { ButtonLink } from "./Button";
import { DPad } from "./DPad";
import { IconArrowDown, IconCheck, IconDownload } from "./Icons";

const UP_ROW = GUI.categories[0].slots;
const UP_MESSAGES = UP_ROW.map((s) => s.text);


/**
 * The hero's live window: the real QuickRelay layout at rest, with one thing
 * to press. Clicking the D-Pad's Up arm opens the in-game preview the app
 * would open; pressing again sends the first row into the example chat. The
 * keyboard works too. Nothing moves until the visitor acts, so the first
 * screen stays still enough to read.
 */
export function HeroWindow() {
  const [open, setOpen] = useState(false);
  const [selected, setSelected] = useState(-1);
  const [sends, setSends] = useState(0);
  const [armed, setArmed] = useState<Direction | null>(null);
  const padRef = useRef<HTMLDivElement>(null);

  const press = () => {
    if (!open) {
      setOpen(true);
      setSelected(-1);
      return;
    }
    if (selected < 0) {
      setSelected(0);
      return;
    }
    setSends((n) => n + 1);
    setOpen(false);
    setSelected(-1);
  };

  const pressRef = useRef(press);
  pressRef.current = press;

  // The pad answers the keys the app would listen for, wherever focus is,
  // unless the visitor is typing into a control of their own.
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      const el = document.activeElement as HTMLElement | null;
      const typing = el && (el.tagName === "INPUT" || el.tagName === "TEXTAREA" || el.isContentEditable);
      const onPad = el ? padRef.current?.contains(el) : false;
      if (typing || (el && el !== document.body && !onPad)) return;
      if (e.key !== "ArrowUp" && e.key !== "Enter" && e.key !== " ") return;
      if (e.key === "Enter" && el?.tagName === "A") return;
      e.preventDefault();
      setArmed("Up");
      pressRef.current();
    };
    const onKeyUp = () => setArmed(null);
    window.addEventListener("keydown", onKey);
    window.addEventListener("keyup", onKeyUp);
    return () => {
      window.removeEventListener("keydown", onKey);
      window.removeEventListener("keyup", onKeyUp);
    };
  }, []);

  const heroState = windowState({ state: { tab: "chats", enabled: true, channel: "Team" }, scoreSent: false });


  return (
    <div className="hero-win">
      <div className="hero-win__screen">
        <div className="screen__body">
          {/* The hero shows the real thing: the same ported window the walkthrough
              runs, driven by this section's own Up-press state. */}
          <AppStage className="hero-win__app">
            <AppWindow state={heroState}>
              <ChatsView
                presets={["Ranked", "Casual", "1v1 Duel"]}
                activePreset="Ranked"
                menu="Primary"
                slots={slotsFor(sends > 0 ? ["Up", 0] : null, UP_MESSAGES[selected >= 0 ? selected : 0] ?? null, "Team")}
                editing={sends > 0 ? ["Up", 0] : null}
                channel="Team"
                tokenHint={
                  sends > 0 ? "Click a token to add it where your cursor is." : "Click a message first, then click a token."
                }
              />
            </AppWindow>
          </AppStage>
        </div>
      </div>

      <div className="hero-win__dock" ref={padRef}>
        <button
          type="button"
          className="hero-arm ui-press ui-focus"
          aria-pressed={armed === "Up"}
          aria-label={open ? "Send the first Up message to team chat" : "Open the Up quick chat category"}
          onClick={press}
          onPointerEnter={() => setArmed("Up")}
          onPointerLeave={() => setArmed(null)}
          onFocus={() => setArmed("Up")}
          onBlur={() => setArmed(null)}
        >
          <DPad direction="Up" active={armed === "Up" || open ? "Up" : null} />
        </button>
        <p className="hero-win__caption" aria-live="polite">
          {!open && sends === 0 && (
            <>
              Press <b>Up</b>: the Up category opens over the game.
            </>
          )}
          {open && selected < 0 && <>Four messages. Press again to send Great pass!.</>}
          {open && selected >= 0 && <>Sending…</>}
          {!open && sends > 0 && <>Sent to team chat. Your thumb never left the stick.</>}
        </p>
        {sends > 0 && !open && (
          <button type="button" className="hero-win__reset ui-dim ui-focus" onClick={() => setSends(0)}>
            Reset
          </button>
        )}
      </div>
    </div>
  );
}

/** Hero copy: headline, lede, actions and the two facts that decide a download. */
export function Hero() {
  return (
    <header className="hero">
      <div className="hero__bg" aria-hidden="true" />
      <div className="container hero__grid">
        <div className="hero__copy">
          <p className="hero__install ui-fade">
            <IconDownload size={14} />
            Free for Windows<b>x64</b>
          </p>
          <h1 className="hero__title display">
            {HERO.titleLines.map((line, i) => (
              <span key={line} className="line" data-line={i}>
                <span>{line}</span>
              </span>
            ))}
          </h1>
          <p className="hero__lede">{HERO.lede}</p>
          <div className="hero__actions">
            <ButtonLink href={HERO.primary.href} variant="primary" size="lg" arrow data-hero-cta>
              {HERO.primary.label}
            </ButtonLink>
            <ButtonLink href={HERO.secondary.href} variant="secondary" size="lg">
              {HERO.secondary.label}
            </ButtonLink>
          </div>
          <ul className="hero__meta">
            {HERO.meta.map((m) => (
              <li key={m}>
                <IconCheck size={14} />
                {m}
              </li>
            ))}
          </ul>
        </div>

        <div className="hero__visual">
          <div className="hero__window">
            <HeroWindow />
          </div>
          <p className="hero__replay">
            <IconArrowDown size={14} />
            {WALKTHROUGH.steps.length - 1} more steps, from first launch to kickoff
          </p>
        </div>
      </div>
    </header>
  );
}
