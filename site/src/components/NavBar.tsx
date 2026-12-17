import { useEffect, useRef, useState } from "react";
import { HERO, NAV_LINKS, SITE } from "../data/content";
import { ButtonLink } from "./Button";
import { IconArrowRight, IconClose, IconMenu } from "./Icons";
import { Logo } from "./Logo";

/**
 * Sticky nav. The active link is marked by a 2 px rule that slides between
 * links as the section under the nav changes, so the bar reads as a channel
 * indicator rather than five underlined words. Below 860 px the links fold
 * into a sheet that grows out of the toggle.
 */
export function NavBar() {
  const [open, setOpen] = useState(false);
  const [active, setActive] = useState<string>("");
  const sheetRef = useRef<HTMLDivElement>(null);
  const toggleRef = useRef<HTMLButtonElement>(null);

  // Scroll spy: the link whose section has most recently passed the nav.
  useEffect(() => {
    const ids = NAV_LINKS.map((l) => l.href.slice(1));
    const sections = ids
      .map((id) => document.getElementById(id))
      .filter((el): el is HTMLElement => Boolean(el));
    if (!sections.length) return;
    let raf = 0;
    const measure = () => {
      raf = 0;
      const line = window.innerHeight * 0.3;
      let current = "";
      for (const el of sections) {
        if (el.getBoundingClientRect().top <= line) current = `#${el.id}`;
      }
      setActive(current);
    };
    const onScroll = () => {
      if (!raf) raf = requestAnimationFrame(measure);
    };
    measure();
    window.addEventListener("scroll", onScroll, { passive: true });
    return () => {
      window.removeEventListener("scroll", onScroll);
      cancelAnimationFrame(raf);
    };
  }, []);

  // The sheet: Escape closes it, focus moves in, and the page behind it does not scroll.
  useEffect(() => {
    if (!open) return;
    const sheet = sheetRef.current;
    if (!sheet) return;
    const first = sheet.querySelector<HTMLAnchorElement>("a");
    first?.focus({ preventScroll: true });
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        setOpen(false);
        toggleRef.current?.focus();
      }
    };
    document.addEventListener("keydown", onKey);
    document.documentElement.style.overflow = "hidden";
    return () => {
      document.removeEventListener("keydown", onKey);
      document.documentElement.style.overflow = "";
    };
  }, [open]);

  return (
    <nav className="nav" aria-label="Primary">
      <div className="container nav__inner">
        <a className="nav__brand ui-dim ui-focus" href="#top" aria-label={`${SITE.name}, back to top`}>
          <Logo size={28} />
          {SITE.name}
        </a>

        <ul className="nav__links">
          {NAV_LINKS.map((link) => (
            <li key={link.href}>
              <a
                className="nav__link ui-dim ui-focus"
                href={link.href}
                aria-current={active === link.href ? "true" : undefined}
              >
                {link.label}
                <span data-underline="rule" data-on={active === link.href ? "true" : undefined} aria-hidden="true" />
              </a>
            </li>
          ))}
        </ul>

        <div className="nav__cta">
          <ButtonLink href={HERO.primary.href} variant="primary" size="sm">
            Download
          </ButtonLink>
        </div>

        <button
          ref={toggleRef}
          type="button"
          className="nav__toggle ui-press ui-focus"
          aria-expanded={open}
          aria-controls="nav-sheet"
          onClick={() => setOpen((v) => !v)}
        >
          {open ? <IconClose size={18} /> : <IconMenu size={18} />}
          <span className="sr-only">{open ? "Close menu" : "Open menu"}</span>
        </button>
      </div>

      {open && (
        <div className="nav__sheet" id="nav-sheet" ref={sheetRef}>
          {NAV_LINKS.map((link) => (
            <a key={link.href} href={link.href} className="ui-focus" onClick={() => setOpen(false)}>
              {link.label}
              <IconArrowRight size={16} />
            </a>
          ))}
          <a href={HERO.primary.href} className="ui-focus" onClick={() => setOpen(false)}>
            {HERO.primary.label}
            <IconArrowRight size={16} />
          </a>
        </div>
      )}
    </nav>
  );
}
