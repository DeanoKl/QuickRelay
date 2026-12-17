import { useState } from "react";
import { INSTALL, SITE } from "../data/content";
import { ButtonLink } from "./Button";
import { IconCheck, IconCopy, IconTerminal, IconUsb } from "./Icons";
import { Logo } from "./Logo";

const BUILD_LINES = [
  "git clone https://github.com/DeanoKl/QuickRelay",
  "cd QuickRelay",
  "npm install",
  "npm run tauri build",
];

function CopyButton({ text, label }: { text: string; label: string }) {
  const [copied, setCopied] = useState(false);
  const copy = async () => {
    try {
      await navigator.clipboard.writeText(text);
      setCopied(true);
      window.setTimeout(() => setCopied(false), 1600);
    } catch {
      setCopied(false);
    }
  };
  return (
    <button type="button" className="copy-btn ui-press--surface" data-copied={copied || undefined} onClick={copy}>
      {copied ? <IconCheck size={14} /> : <IconCopy size={14} />}
      {copied ? "Copied" : label}
    </button>
  );
}

/**
 * Install. The visitor's decision is "installer or portable", so it is two
 * answers side by side: the download and the facts that decide it on the left,
 * the portable folder as a tree and the build commands on the right.
 */
export function Install() {
  return (
    <section className="section section--divided install" id="download" aria-labelledby="download-heading">
      <div className="container">
        <div className="install__grid">
          <div className="install__head">
            <p className="eyebrow">Install</p>
            <h2 id="download-heading" className="display">
              {INSTALL.heading}
            </h2>
            <p className="lede">{INSTALL.lede}</p>
            <div className="install__actions">
              <ButtonLink href={INSTALL.primary.href} variant="primary" size="lg" arrow>
                {INSTALL.primary.label}
              </ButtonLink>
              <ButtonLink href={INSTALL.secondary.href} variant="secondary" size="lg">
                {INSTALL.secondary.label}
              </ButtonLink>
            </div>

            <ul className="install__facts">
              {INSTALL.facts.map((f) => (
                <li className="install__fact" key={f.text}>
                  <IconCheck size={18} />
                  {f.text}
                </li>
              ))}
            </ul>
          </div>

          <div className="install__aside">
            <div className="portable">
              <p className="portable__title">
                <IconUsb size={20} />
                {INSTALL.portableTitle}
              </p>
              <p className="portable__body">{INSTALL.portableBody}</p>
              <div className="portable__tree" aria-hidden="true">
                <span data-file="flag">portable.flag</span>
                <span>data/</span>
                <span>{"  "}presets.json</span>
                <span>{"  "}settings.json</span>
                <span>{"  "}backups/</span>
              </div>
            </div>

            <div className="code">
              <div className="code__head">
                <span className="code__title">
                  <IconTerminal size={14} />
                  {INSTALL.buildHeading}
                </span>
                <CopyButton text={BUILD_LINES.join("\n")} label="Copy" />
              </div>
              <pre className="code__pre">
                {BUILD_LINES.map((cmd) => (
                  <span className="code__line" key={cmd}>
                    <span className="code__prompt" aria-hidden="true">
                      ›
                    </span>
                    <span className="code__cmd">{cmd}</span>
                  </span>
                ))}
              </pre>
            </div>
            <p className="code__note">{INSTALL.buildNote}</p>
          </div>
        </div>
      </div>
    </section>
  );
}

/** The closing call to action with the manifest a visitor wants at a glance. */
export function FinalCta() {
  return (
    <section className="cta" aria-labelledby="cta-heading">
      <div className="container cta__grid">
        <div className="cta__side">
          <p className="eyebrow">{SITE.name}</p>
          <h2 id="cta-heading" className="cta__title display">
            Keep your thumbs on the sticks.
          </h2>
          <p>
            Install it before your next match. It takes about a minute, needs no admin rights, and it stays
            out of your way until a game is in front of you.
          </p>
          <div className="cta__actions">
            <ButtonLink href={SITE.installer} variant="primary" size="lg" arrow>
              Download installer (.exe)
            </ButtonLink>
            <ButtonLink href={SITE.portable} variant="secondary" size="lg">
              Download portable ZIP
            </ButtonLink>
          </div>
        </div>

        <dl className="cta__manifest">
          <div>
            <dt>Platform</dt>
            <dt>Windows 10 / 11, x64</dt>
          </div>
          <div>
            <dt>Price</dt>
            <dt>Free</dt>
          </div>
          <div>
            <dt>Licence</dt>
            <dt>Apache 2.0</dt>
          </div>
          <div>
            <dt>Admin rights</dt>
            <dt>Not required</dt>
          </div>
          <div>
            <dt>Account</dt>
            <dt>None</dt>
          </div>
        </dl>
      </div>
    </section>
  );
}

/** Footer: one rule, the links by job, then the legal text. */
export function SiteFooter() {
  return (
    <footer className="footer">
      <div className="container footer__grid">
        <div className="footer__brand">
          <p className="footer__mark">
            <Logo size={28} />
            {SITE.name}
          </p>
          <p>{SITE.tagline}</p>
        </div>
        {SITE.columns.map((col) => (
          <nav className="footer__links" key={col.title} aria-label={col.title}>
            <p className="eyebrow">{col.title}</p>
            {col.links.map((l) => (
              <a key={l.label} className="footer__link" href={l.href}>
                {l.label}
              </a>
            ))}
          </nav>
        ))}
        <div className="footer__legal">
          {SITE.legal.map((line) => (
            <p key={line.slice(0, 28)}>{line}</p>
          ))}
        </div>
      </div>
    </footer>
  );
}
