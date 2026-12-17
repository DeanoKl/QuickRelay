import { useEffect, useRef, type ReactNode } from "react";
import "./app-replica.css";

/**
 * Renders the app window once, at its own 1280 x 800, and scales that whole window
 * to fit the space it is given. Scaling (rather than re-laying out) is what makes
 * this a 1:1 render: every measurement inside is the app's, and the visitor sees the
 * app at 1280 x 800 shrunk uniformly, exactly as it would look on a smaller display.
 *
 * The scale factor is written straight to the DOM on resize so it never costs a render.
 */
export function AppStage({ children, className }: { children: ReactNode; className?: string }) {
  const wrapRef = useRef<HTMLDivElement>(null);
  const shotRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    const wrap = wrapRef.current;
    const shot = shotRef.current;
    if (!wrap || !shot) return;

    const fit = () => {
      // offsetWidth/Height are the box's own size, unaffected by the transform this
      // function writes. getBoundingClientRect would report the scaled result and
      // feed the next measurement a shrinking box.
      const width = wrap.clientWidth;
      const height = wrap.clientHeight;
      if (!width || !height) return;
      const scale = Math.min(width / 1280, height / 800);
      shot.style.transform = `scale(${scale})`;
      // Centre the window in whatever room is left over.
      shot.style.left = `${(width - 1280 * scale) / 2}px`;
      shot.style.top = `${(height - 800 * scale) / 2}px`;
    };

    fit();
    const observer = new ResizeObserver(fit);
    observer.observe(wrap);
    return () => observer.disconnect();
  }, []);

  return (
    <div className={`qr-stage ${className ?? ""}`} ref={wrapRef}>
      <div className="qr-shot" ref={shotRef} data-qr-shot="">
        {children}
      </div>
    </div>
  );
}
