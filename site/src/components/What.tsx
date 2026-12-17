import { SITE, WHAT } from "../data/content";
import { IconArrowRight } from "./Icons";

/**
 * The introduction: the argument in one sentence on the left, then the plain
 * answer to "what does it actually do", with the relay's five facts as a
 * ledger rather than five cards.
 */
export function What() {
  return (
    <section className="section section--divided" id="what" aria-labelledby="what-heading">
      <div className="container what">
        <div>
          <p className="eyebrow">What it is</p>
          <h2 id="what-heading" className="what__statement">
            {WHAT.statement}
          </h2>
        </div>

        <div className="what__body">
          {WHAT.body.map((p, i) => (
            <p key={i}>{p}</p>
          ))}

          <div className="pipeline" aria-label={WHAT.pipelineTitle}>
            {WHAT.pipeline.map((row) => (
              <div className="pipeline__row" key={row.label}>
                <span className="pipeline__label">{row.label}</span>
                <span className="pipeline__value">{row.value}</span>
              </div>
            ))}
          </div>

          <p>
            <a href={SITE.github} className="what__link ui-focus">
              {WHAT.sourceLink}
              <IconArrowRight size={14} />
            </a>
          </p>
        </div>
      </div>
    </section>
  );
}
