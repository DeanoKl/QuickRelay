import { useCallback, useEffect, useRef, useState } from "react";
import gsap from "gsap";
import { ScrollTrigger } from "gsap/ScrollTrigger";
import { useGSAP } from "@gsap/react";
import { FINAL_CTA, GUI, WALKTHROUGH } from "../data/content";
import { AppStage } from "../app/AppStage";
import { AppWindow, type AppTab } from "../app/AppWindow";
import { ChatsView } from "../app/ChatsView";
import { ControlsView } from "../app/ControlsView";
import { OverlaysView } from "../app/OverlaysView";
import { ScoreView } from "../app/ScoreView";
import { MatchReplica } from "../app/MatchReplica";
import { bindingsFor, sessionMatches, slotsFor, windowState } from "../app/adapt";
import type { Direction } from "../app/slotTokens";
import { ButtonLink } from "./Button";
import { GhostCursor } from "./GhostCursor";
import { IconArrowDown, IconCheck } from "./Icons";
import { LAST_CARD_MS, SCENE_MS, useGuiStory } from "../story/useGuiStory";

gsap.registerPlugin(ScrollTrigger, useGSAP);

const STEPS = WALKTHROUGH.steps;
const VIEW_MODE = ["chats", "chats", "controls", "overlays", "score", "game"] as const;

type StageProps = {
  state: ReturnType<typeof useGuiStory>["state"];
  story: ReturnType<typeof useGuiStory>["story"];
  index: number;
  reduced: boolean;
  setSlotEl?: (el: HTMLElement | null) => void;
  setGhostEl: (el: HTMLElement | null) => void;
};

const VIEW_TAB: Record<string, AppTab> = {
  chats: "chats",
  controls: "controls",
  overlays: "overlays",
  score: "counter",
};

/**
 * One moment of the story, drawn in the app's own window at 1280 x 800.
 *
 * The window, its sidebar, its topbar and each view are the app's components with
 * the app's stylesheet, so this is a 1:1 render rather than a lookalike. The story
 * only decides which tab is open and what the controls hold.
 */
function Stage({ state: _state, story, index, reduced, setGhostEl }: StageProps) {
  const view = VIEW_MODE[index] ?? "chats";

  if (view === "game") {
    return (
      <AppStage className="wt__app">
        <MatchReplica story={story} />
      </AppStage>
    );
  }

  const tab = VIEW_TAB[view] ?? "chats";
  const editing: [Direction, number] | null = index === 1 ? ["Right", 0] : null;
  const typed = index === 1 ? story.typedText : null;

  return (
    <AppStage className="wt__app">
      <AppWindow state={{ ...windowState(story), tab, channel: story.channelTeam ? "Team" : "Private", reveal: view === "controls" ? "secondary-menu" : undefined }}>
        {view === "chats" && (
          <ChatsView
            presets={["Ranked", "Casual", "1v1 Duel"]}
            activePreset="Ranked"
            menu="Primary"
            slots={slotsFor(editing, typed, story.channelTeam ? "Team" : "Inherit")}
            editing={editing}
            channel={story.channelTeam ? "Team" : "Private"}
            tokenHint={
              story.slotState === "idle"
                ? "Click a message first, then click a token."
                : "Click a token to add it where your cursor is."
            }
          />
        )}
        {view === "controls" && (
          <ControlsView
            presetName="Ranked"
            bindings={bindingsFor(story.bindListen, story.bindKey, story.mode)}
            controllers={["Xbox Wireless Controller (XInput)"]}
          />
        )}
        {view === "score" && <ScoreView score={story.score} matches={sessionMatches(story.score, story.scoreSent)} sent={story.scoreSent} />}
        {view === "overlays" && (
          <OverlaysView unlocked={!story.overlayLocked} selected={story.overlayDir} focus={index === 3 ? "lock" : null} />
        )}
      </AppWindow>
      <GhostCursor
        x={story.cursor.x}
        y={story.cursor.y}
        phase={story.cursor.phase}
        reduced={reduced}
        rootRef={(el) => setGhostEl(el)}
      />
    </AppStage>
  );
}
type WalkthroughProps = { reduced: boolean };

/**
 * The walkthrough. On desktop the whole stage is pinned for the length of the
 * story, and scroll position is the playhead: through each step the scene runs
 * its script once, then the next step's screen is swapped in under a mask. The
 * rail, the copy and the progress rule all read from the same index, so
 * scrolling back up replays everything in reverse.
 */
export function Walkthrough({ reduced }: WalkthroughProps) {
  const [index, setIndex] = useState(0);
  const [endCard, setEndCard] = useState(false);
  const [progress, setProgress] = useState(0);
  const [pinned, setPinned] = useState(false);
  const rootRef = useRef<HTMLDivElement>(null);
  const stageRef = useRef<HTMLDivElement>(null);
  const copyRef = useRef<HTMLDivElement>(null);
  const screenRef = useRef<HTMLDivElement>(null);
  const progressBarRef = useRef<HTMLSpanElement>(null);
  /** The pin trigger, so "go to step" uses its real start and length. */
  const pinRef = useRef<ScrollTrigger | null>(null);

  // The story runs live only when the stage is actually pinned; below that the
  // stacked layout hands each step a settled frame instead.
  useEffect(() => {
    const mq = window.matchMedia("(min-width: 1024px) and (min-height: 40rem)");
    const sync = () => setPinned(mq.matches);
    sync();
    mq.addEventListener("change", sync);
    return () => mq.removeEventListener("change", sync);
  }, []);

  const live = pinned && !reduced;
  const story = useGuiStory(index, live ? "live" : "still", reduced);
  const { tick, setVisible, story: frame, setSlotEl, setGhostEl } = story;

  // Drive the playhead from the pin's own progress, in scene-local time.
  const onUpdate = useCallback(
    (value: number) => {
      const p = Math.min(0.9999, Math.max(0, value));
      setProgress(p);
      const total = SCENE_MS.length;
      const scene = Math.min(total - 1, Math.floor(p * total));
      const local = (p * total - scene) * SCENE_MS[scene];
      setIndex(scene);
      setEndCard(false);
      tick(local);
      const lastLocal = (p * total - (total - 1)) * SCENE_MS[total - 1];
      setEndCard(lastLocal > SCENE_MS[total - 1] - LAST_CARD_MS);
    },
    [tick]
  );

  useGSAP(
    () => {
      if (reduced) return;
      const root = rootRef.current;
      const stage = stageRef.current;
      if (!root || !stage) return;

      const mm = gsap.matchMedia();

      mm.add("(min-width: 1024px) and (min-height: 40rem)", () => {
        const total = SCENE_MS.length;
        const st = ScrollTrigger.create({
          trigger: stage,
          start: "top top",
          end: () => `+=${window.innerHeight * total * 0.92}`,
          pin: stage,
          pinSpacing: true,
          scrub: true,
          anticipatePin: 1,
          invalidateOnRefresh: true,
          onUpdate: (self) => onUpdate(self.progress),
          onEnter: () => setVisible(true),
          onLeave: () => setVisible(false),
          onEnterBack: () => setVisible(true),
          onLeaveBack: () => setVisible(false),
        });
        // The rail sits inside the fixed stage; keep its clearance under the nav.
        pinRef.current = st;
        return () => {
          if (pinRef.current === st) pinRef.current = null;
          st.kill();
        };
      });

      // Below the pin breakpoint the stage is a static stack; step each card in as it arrives.
      mm.add("(max-width: 1023px), (max-height: 39.999rem)", () => {
        const steps = gsap.utils.toArray<HTMLElement>(".wt-mobile__step", root);
        const triggers = steps.map((el) =>
          ScrollTrigger.create({
            trigger: el,
            start: "top 80%",
            once: true,
            onEnter: () =>
              gsap.from(el, { y: 20, opacity: 0, duration: 0.6, ease: "power2.out", overwrite: true }),
          })
        );
        return () => triggers.forEach((t) => t.kill());
      });

      return () => mm.revert();
    },
    { scope: rootRef, dependencies: [reduced, onUpdate] }
  );

  // Copy and screen change: a short mask lift and fade, not a slide, so the eye stays put.
  useGSAP(
    () => {
      if (reduced) return;
      const copy = copyRef.current;
      const screen = screenRef.current;
      const targets = [copy, screen].filter(Boolean) as HTMLElement[];
      gsap.fromTo(
        targets,
        { opacity: 0.15, y: 10, filter: "blur(3px)" },
        { opacity: 1, y: 0, filter: "blur(0px)", duration: 0.55, ease: "power2.out", overwrite: true, stagger: 0.05 }
      );
    },
    { dependencies: [index] }
  );

  // Progress rule: written straight to the transform, no re-render per pixel.
  useEffect(() => {
    const bar = progressBarRef.current;
    if (!bar) return;
    if (reduced) {
      bar.style.transform = `scaleX(${(index + 1) / STEPS.length})`;
      return;
    }
    bar.style.transform = `scaleX(${progress})`;
  }, [progress, index, reduced]);

  const goTo = (i: number) => {
    const pin = pinRef.current;
    const target = pin
      ? pin.start + (pin.end - pin.start) * ((i + 0.02) / SCENE_MS.length)
      : (document.getElementById(`step-${i}`)?.getBoundingClientRect().top ?? 0) + window.scrollY - 96;
    window.scrollTo({ top: target, behavior: reduced ? "auto" : "smooth" });
  };

  const step = STEPS[index] ?? STEPS[0];
  const isLast = index === STEPS.length - 1;

  return (
    <section className="wt" id="walkthrough" ref={rootRef} aria-labelledby="wt-heading">
      <div className="container wt__heading">
        <p className="eyebrow">{WALKTHROUGH.heading}</p>
        <h2 id="wt-heading" className="display">
          {STEPS.length} screens from install to kickoff.
        </h2>
        <p className="lede">{WALKTHROUGH.lede}</p>
      </div>

      {/* Desktop: the pinned stage */}
      <div className="wt__stage" ref={stageRef}>
        <div className="wt__grid">
          <div className="wt__rail" role="group" aria-label="Walkthrough steps">
            <div className="wt__progress" aria-hidden="true">
              <span ref={progressBarRef} style={{ transform: `scaleX(${(index + 1) / STEPS.length})` }} />
            </div>
            {STEPS.map((s, i) => (
              <button
                key={s.id}
                type="button"
                className="rail-step ui-focus"
                aria-current={i === index ? "step" : undefined}
                data-done={i < index ? "true" : undefined}
                onClick={() => goTo(i)}
              >
                <span className="rail-step__time">{s.time}</span>
                <span className="rail-step__label">{s.title}</span>
                <span className="rail-step__bar" aria-hidden="true" />
              </button>
            ))}
            <p className="wt__hint">
              <IconArrowDown size={14} />
              {WALKTHROUGH.hint}
            </p>
          </div>

          <div className="wt__main">
            <div className="wt__caption" ref={copyRef} aria-live="polite">
              <h3 className="step-copy__title">{step.title}</h3>
              <div className="step-copy">
                <p className="step-copy__body">{step.body[0]}</p>
                <ul className="step-copy__points">
                  {step.points.map((p) => (
                    <li key={p}>
                      <IconCheck size={12} />
                      {p}
                    </li>
                  ))}
                </ul>
              </div>
            </div>

            <div className="wt__screen-wrap" ref={screenRef}>
              <Stage
                state={story.state}
                story={frame}
                index={index}
                reduced={reduced}
                setSlotEl={setSlotEl}
                setGhostEl={setGhostEl}
              />

              {endCard && (
                <div className="endcard" role="group" aria-label="Install QuickRelay">
                  <div className="endcard__inner">
                    <p className="endcard__status">
                      {isLast ? "End of the walkthrough" : "Next up"}
                    </p>
                    <h3 className="endcard__title">{FINAL_CTA.title}</h3>
                    <p className="endcard__lede">{FINAL_CTA.lede}</p>
                    <div className="endcard__actions">
                      <ButtonLink href={FINAL_CTA.primary.href} variant="primary">
                        {FINAL_CTA.primary.label}
                      </ButtonLink>
                      <ButtonLink href={FINAL_CTA.secondary.href} variant="secondary">
                        {FINAL_CTA.secondary.label}
                      </ButtonLink>
                    </div>
                    <p className="endcard__hint">{WALKTHROUGH.end.hint}</p>
                  </div>
                </div>
              )}
            </div>
          </div>
        </div>

        <div className="wt__legend" aria-hidden="true">
          <span>{GUI.process}</span>
          <span>foreground only</span>
          <span>{GUI.sendKeys.chatKey} · team chat key</span>
          <span>{step.nav}</span>
        </div>
      </div>

      {/* Below the pin breakpoint: the same six moments, stacked, one screen each */}
      <div className="container wt-mobile">
        <div className="wt-mobile__intro">
          <p className="step-copy__body">
            Each step shows one screen of the app. Tap a step to jump to it; the picture below
            each title is the screen at that moment.
          </p>
        </div>
        <div className="wt-mobile__list">
          {STEPS.map((s, i) => (
            <article className="wt-mobile__step" key={s.id} id={`step-${i}`} data-step={i}>
              <div className="wt-mobile__index">
                <b>{String(i + 1).padStart(2, "0")}</b>
                <span>{s.time}</span>
                <span>{s.nav}</span>
              </div>
              <h3 className="step-copy__title">{s.title}</h3>
              <div className="wt-mobile__screen screen">
                <div className="screen__body">
                  <MobileStage index={i} reduced={reduced} />
                </div>
              </div>
              <div className="wt-mobile__step-copy step-copy">
                <p className="step-copy__body">{s.body[0]}</p>
                <ul className="step-copy__points">
                  {s.points.map((p) => (
                    <li key={p}>
                      <IconCheck size={12} />
                      {p}
                    </li>
                  ))}
                </ul>
              </div>
            </article>
          ))}
        </div>
        <div className="endcard__inline">
          <h3 className="endcard__title">{FINAL_CTA.title}</h3>
          <p className="endcard__lede">{FINAL_CTA.lede}</p>
          <div className="endcard__actions">
            <ButtonLink href={FINAL_CTA.primary.href} variant="primary">
              {FINAL_CTA.primary.label}
            </ButtonLink>
            <ButtonLink href={FINAL_CTA.secondary.href} variant="secondary">
              {FINAL_CTA.secondary.label}
            </ButtonLink>
          </div>
        </div>
      </div>
    </section>
  );
}

/** One settled frame per step for the stacked layout, shared by narrow screens
 * and by reduced motion. No loop: the story engine lays down the finished scene. */
function MobileStage({ index, reduced }: { index: number; reduced: boolean }) {
  const story = useGuiStory(index, "still", true);
  return (
    <Stage
      state={story.state}
      story={story.story}
      index={index}
      reduced={reduced}
      setSlotEl={() => undefined}
      setGhostEl={() => undefined}
    />
  );
}
