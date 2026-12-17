import { GUI, HOW } from "../data/content";
import { DPad } from "./DPad";
import { IconArrowRight } from "./Icons";

/**
 * How it works: the same press sequence three times, each step showing the
 * presses accumulated so far and where the message has reached. The strip at
 * the end is the line as team chat prints it.
 */
export function HowItWorks() {
  return (
    <section className="section section--divided" id="how" aria-labelledby="how-heading">
      <div className="container hw">
        <header className="hw__head">
          <p className="eyebrow">How it works</p>
          <h2 id="how-heading" className="display">
            {HOW.heading}
          </h2>
          <p className="lede">{HOW.lede}</p>
        </header>

        <ol className="hw__list">
          {HOW.steps.map((s, i) => (
            <li key={s.title} className="hw-step">
              <h3 className="hw-step__title">{s.title}</h3>
              <p className="hw-step__pads" aria-hidden="true">
                {s.pads.map((dir, k) => (
                  <DPad key={`${dir}-${k}`} direction={dir} active={dir} />
                ))}
                <span className="hw-step__count">
                  {s.pads.length} {s.pads.length === 1 ? "press" : "presses"}
                </span>
              </p>
              <p className="hw-step__body">{s.body}</p>
              <p className="hw-step__keys">
                <kbd className="keycap">{i === 2 ? GUI.sendKeys.enter : `D-Pad ${s.pads[s.pads.length - 1]}`}</kbd>
                <IconArrowRight size={14} />
                {i === 2 ? `${GUI.sendKeys.chatKey}, then Enter` : i === 1 ? "into the preview overlay" : "opens the overlay"}
              </p>
            </li>
          ))}
        </ol>

        <div className="hw__strip">
          <p className="hw__strip-title">{HOW.stripTitle}</p>
          <p className="hw__chat">
            <span className="hw__chat-name">You</span>
            <span className="hw__chat-body">{HOW.chatLine}</span>
            <span className="hw__chat-team">{HOW.chatNote}</span>
          </p>
        </div>
      </div>
    </section>
  );
}
