# QuickRelay site: design record

Why the page looks the way it does, what the rules are, and what was measured rather than guessed.
Read this before changing a token, a section order, or the walkthrough.

## The brief in one line

QuickRelay is a Tauri utility that sits beside Rocket League and turns a D-Pad into 32 quick chats.
The page has to make that legible in seconds and then let a visitor watch the app work, not read a
list of claims about it.

## Art direction: the steel floor, on air

The app is a dark utility window, so the page keeps a dark ground; anything else reads like a
template pasted over a product. But the page is not a copy of the app, or it would look like a
screenshot wrapper. Two decisions separate them.

**Steel, not slate.** The ground is near-black with a cool cast (`#0e1116`), the panels a shade
lighter (`#16202b`), and the page reserves true black for the replica's screen, so the app reads as a
light source sitting on a dark floor.

**Amber is the page's voice; cyan belongs to the app.** A working D-Pad demo, a primary button, an
active step: amber (`#ffc145`), the colour of a stadium light at night. The app's own cyan appears
only inside the replica, so at any moment a visitor can tell which surface speaks for QuickRelay and
which surface *is* QuickRelay. That split is the single most useful rule in the file.

What was deliberately avoided: gradients used as decoration, glows behind headline text, a rounded
card for every paragraph, floating 3D geometry, eyebrow labels over every section, and any icon
drawn as a generic shape. Icons are hand-written SVG paths in `Icons.tsx`.

## Type

- **Display: Barlow Semi Condensed.** A condensed grotesque: it sets like a stadium scoreboard, holds
  up at 76 px, and never wraps a headline into three lines. Used for headlines, section titles, and
  the replica's window title.
- **Text: Barlow.** Body copy and UI labels. Same family, wider cut, so the page reads as one voice
  rather than two typefaces meeting in the middle.
- **Data: Cascadia Code** (with `Consolas` and `ui-monospace` behind it). Timestamps, key names
  (`T`, `Y`, `U`, `F13`), clocks, scores, and the token syntax (`{time}`, `{score_diff}`). Cascadia
  ships with Windows, the app's own platform, so the replica's data looks like the app's data with
  no extra font request; monospace is the fallback everywhere else.

Scale and spacing are tokens in `tokens.css`. Headlines use fluid `clamp()`, so no breakpoint has
to restate them.

## Layout

One column of content at a fixed reading measure, with a full-bleed band for the walkthrough. The
page rhythm alternates: statement, then proof. Each feature states its claim in one line and, when
opened, shows a demo of that exact claim running in place.

```
Hero            headline, live replica, working D-Pad
What it is      three facts that make the app unusual
Walkthrough     the pinned, scroll-driven run through the app   <- the centrepiece
Features        six claims, each with its own live demo
How it works    three presses, in order
Install         requirements, first run, uninstall
Final CTA       download
Footer          source, licence, release
```

## The walkthrough

The centrepiece is not a device mockup next to text. It is the app, rebuilt in DOM, driven by scroll,
and it changes screen six times:

| # | Screen | What the visitor sees happening |
| --- | --- | --- |
| 1 | Quick Chats | The Primary 4 × 4 grid beside the Secondary one; a preset is chosen and Category Up is pressed |
| 2 | Quick Chats, slot editor | A slot is opened and typed into; a token chip is inserted; it is saved |
| 3 | Buttons & Keys | Listen is pressed, a physical pad button is caught and bound to a row |
| 4 | In-Game Overlays | An overlay is placed, nudged onto the 16 px snap guides, and locked |
| 5 | Score Tracker | A score is added; the counter overlay confirms it |
| 6 | The match | The game gets the message: chat line, toast, and the quick-chat overlay working in game |

Rules that keep it honest:

- **The replica is the app.** Nav items, badges, menu labels, key names, the `RocketLeague.exe`
  target, the 40 ms chat-open delay, the two 4 × 4 grids (Primary and Secondary, 32 slots), the four
  overlays, the 16 px snap, and the nine tokens are all read from `content.ts`, and all of them are
  things the app really has. No feature is drawn that the app does not ship.
- **One story, driven by time.** `useGuiStory` exposes `sceneAt(index, progress)`: each scene is a
  pure function of its own progress, so the walkthrough is scrubbable and jumps between steps
  correctly. React renders at a throttled rate; typed text and the cursor are written straight to
  the DOM so the scroll stays at frame rate.
- **The match has no window chrome.** In the real app the overlays are separate always-on-top
  windows over the game, so step 6 drops the sidebar and topbar and shows the game with the
  overlays on it. Keeping the sidebar there would have been a lie about how the app works.
- **Frames, not images.** Everything is sized in `cqw` inside a `container-type: inline-size`
  frame, so the replica is sharp at any width and never a stretched screenshot.

## Motion

Three libraries, each with a job, and nothing else:

- **GSAP + ScrollTrigger** for the pinned walkthrough (scrubbed, not time-based), the intro
  timeline, and the scroll reveals. This is what pinning and scrubbing are for.
- **Lenis** for the scroll itself, kept in sync with ScrollTrigger's update loop. It is skipped
  entirely under reduced motion.
- **Motion** for component-level state changes: the feature demos opening, the mobile sheet, the
  small in-place transitions.

Every press, hover, focus ring, and release comes from `interaction-kit.css`, so a button behaves
like a button wherever it appears. Hover is a fill or colour step, never a jump in layout; release
springs back rather than snapping.

## Reduced motion

With `prefers-reduced-motion: reduce`, the pinned stage is removed, the intro timeline and reveals
are skipped, Lenis never starts, and the walkthrough renders as a stacked list: the same six
screens, the same copy, in the same order, with no scroll-driven animation. The rule is restated
after the width test so that it cannot be overridden by a wide viewport. Nothing is lost but the
animation.

The pinned walkthrough starts at 1440 CSS px: the app replica and its step rail need that width to
fit without clipping. Below it, the same six screens render as a readable stack.

## Colour and measured contrast

Roles, not raw colours, are what components use: `--ink`, `--ink-2`, `--ink-3` for text weight,
`--accent` / `--on-accent` for action, `--line` / `--line-2` for edges, `--canvas` / `--panel` /
`--card` for grounds.

Text pairs, measured (WCAG ratio):

| Pair | Ratio | AA |
| --- | --- | --- |
| `--ink` on canvas / panel / card | 17.28 / 15.05 / 13.84 | pass |
| `--ink-2` on canvas / panel / card | 8.40 / 7.31 / 6.73 | pass |
| `--ink-3` on canvas / panel / card | 5.76 / 5.01 / 4.61 | pass (small text ≥ 4.5) |
| `--accent` on canvas / panel / card | 11.68 / 10.16 / 9.35 | pass |
| `--on-accent` text on `--accent` | 11.68 | pass |

`--ink-3` was `#7e8a98` and measured 4.31 on `--card`, just under AA; it was lifted to `#848f9d`.
Re-measure after changing any ground or text token.

## Performance

The page is one HTML file, one CSS file, and one JS bundle (≈ 573 kB, ≈ 171 kB gzip) with no
Three.js, no image assets in the replica, and no webfont that is not used. The replica is DOM and
CSS, so it costs nothing to load and stays sharp. Typing and cursor motion bypass React to keep the
pinned section at frame rate.
