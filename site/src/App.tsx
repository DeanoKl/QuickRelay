import { useEffect, useRef } from "react";
import Lenis from "lenis";
import gsap from "gsap";
import { ScrollTrigger } from "gsap/ScrollTrigger";
import { useGSAP } from "@gsap/react";
import { FeatureSheet } from "./components/Features";
import { Hero } from "./components/Hero";
import { HowItWorks } from "./components/HowItWorks";
import { FinalCta, Install, SiteFooter } from "./components/Install";
import { NavBar } from "./components/NavBar";
import { What } from "./components/What";
import { Walkthrough } from "./components/Walkthrough";

gsap.registerPlugin(ScrollTrigger, useGSAP);

function useReducedMotion() {
  const ref = useRef(false);
  if (typeof window !== "undefined") {
    ref.current = window.matchMedia("(prefers-reduced-motion: reduce)").matches;
  }
  return ref.current;
}

export function App() {
  const reduced = useReducedMotion();
  const root = useRef<HTMLDivElement>(null);

  // Lenis drives the scroll position; ScrollTrigger reads it and the page's
  // reveals follow. Both are skipped when the visitor asks for reduced motion.
  useEffect(() => {
    if (reduced) return;
    const lenis = new Lenis({
      duration: 1.05,
      smoothWheel: true,
      wheelMultiplier: 0.95,
    });
    lenis.on("scroll", ScrollTrigger.update);
    const tick = (time: number) => lenis.raf(time * 1000);
    gsap.ticker.add(tick);
    gsap.ticker.lagSmoothing(0);
    return () => {
      gsap.ticker.remove(tick);
      lenis.destroy();
    };
  }, [reduced]);

  // Entrance and section reveals: one timeline for first paint, then one
  // batched ScrollTrigger for every section heading and block.
  useGSAP(
    () => {
      if (reduced) return;
      const q = gsap.utils.selector(root);

      const intro = gsap.timeline({ defaults: { ease: "power3.out" } });
      intro
        .from(q(".hero__install"), { y: 10, opacity: 0, duration: 0.5 })
        .from(q(".hero__title .line > span"), { yPercent: 105, duration: 0.85, stagger: 0.08 }, "-=0.3")
        .from(q(".hero__lede"), { y: 14, opacity: 0, duration: 0.6 }, "-=0.5")
        .from(q(".hero__actions > *"), { y: 12, opacity: 0, duration: 0.5, stagger: 0.07 }, "-=0.4")
        .from(q(".hero__meta li"), { y: 8, opacity: 0, duration: 0.4, stagger: 0.05 }, "-=0.35")
        .from(q(".hero__visual"), { y: 28, opacity: 0, duration: 0.9 }, "-=0.75")
        .from(q(".hero__replay"), { opacity: 0, duration: 0.4 }, "-=0.3");

      // The hero visual settles as the page scrolls: the frame tilts back a
      // few degrees and dims, so the walkthrough below becomes the subject.
      gsap.to(q(".hero__visual"), {
        scale: 0.96,
        yPercent: -4,
        ease: "none",
        scrollTrigger: { trigger: ".hero", start: "top top", end: "bottom top", scrub: true },
      });

      // Section headings and lede paragraphs rise in once.
      ScrollTrigger.batch(q(".features__head, .what__statement, .hw__head, .install__head, .cta__side, .wt__heading"), {
        start: "top 82%",
        once: true,
        onEnter: (targets) =>
          gsap.from(targets, {
            y: 22,
            opacity: 0,
            duration: 0.7,
            stagger: 0.08,
            ease: "power3.out",
            overwrite: true,
          }),
      });

      ScrollTrigger.batch(q(".fl__row, .hw-step, .install__aside, .pipeline__row, .cta__manifest div"), {
        start: "top 88%",
        once: true,
        onEnter: (targets) =>
          gsap.from(targets, {
            y: 16,
            opacity: 0,
            duration: 0.55,
            stagger: 0.06,
            ease: "power2.out",
            overwrite: true,
          }),
      });
    },
    { scope: root, dependencies: [reduced] }
  );

  // Refresh after fonts and layout settle so pinned distances are exact.
  useEffect(() => {
    const id = window.setTimeout(() => ScrollTrigger.refresh(), 300);
    document.fonts?.ready.then(() => ScrollTrigger.refresh()).catch(() => undefined);
    return () => window.clearTimeout(id);
  }, []);

  return (
    <div ref={root} id="top">
      <a className="skip-link" href="#main">
        Skip to content
      </a>
      <NavBar />
      <main id="main">
        <Hero />
        <What />
        <Walkthrough reduced={reduced} />
        <FeatureSheet />
        <HowItWorks />
        <Install />
        <FinalCta />
      </main>
      <SiteFooter />
    </div>
  );
}
