# QuickRelay site

The product page for QuickRelay: one static page, built with Vite, React, and TypeScript.

It is a separate npm project from the app on purpose. The app builds through Tauri on Windows; this
page is plain web and can be built on any machine, including CI runners without Rust.

## Run it

```powershell
cd site
npm install
npm run dev
```

`npm run dev` prints a localhost URL. The page needs no backend and no game running.

## Build it

```powershell
npm run build          # typecheck, then write dist/
npm run build:deploy   # typecheck, then build through Node only
npm run preview        # serve the last build
```

Both builds write the same `dist/` folder. `build:deploy` runs Vite through `deploy.ts` instead of
the `vite` executable, so it works where running a native binary from `node_modules` is restricted.
It prints `Site built: N files in dist/`, or the build error.

Edit `site.css` while `vite preview` is serving and the process can crash with `EBUSY` on Windows;
rebuild and preview again instead of running `dev` and `preview` at once.

## Deploy it

Upload `site/dist` to any static host. The build uses relative asset paths, so a GitHub Pages
subfolder, Netlify, or Cloudflare Pages needs no configuration.

## The page

| Section | Component | What it does |
| --- | --- | --- |
| Hero | `Hero.tsx` | Headline, the live replica window, a working D-Pad demo |
| What it is | `What.tsx` | The three facts that make the app unusual, stated plainly |
| Walkthrough | `Walkthrough.tsx` | The centrepiece: a pinned, scroll-driven run through the app |
| Features | `Features.tsx` | Six features, each with a demo that runs in place |
| How it works | `HowItWorks.tsx` | The three presses that send one message |
| Install | `Install.tsx` | Requirements, first run, uninstall |
| Final CTA, footer | `Install.tsx` | Download and the project links |

The walkthrough is the part to read first. Six steps, each a function of scroll progress, each
rendering a different screen of the app. On a narrow or short viewport, or with reduced motion
requested, the same six steps render as a stacked list with the same screens and copy instead of a
pinned stage, so nothing is lost when the animation cannot play.

## Layout

```
site/
  index.html              page shell, fonts, meta tags
  src/
    App.tsx               section order, Lenis, intro timeline, scroll reveals
    types.ts              GuiState, Channel, Story, and the demo state shapes
    components/
      AppShell.tsx        the replica's chrome: topbar, menu, badges, Pause
      GuiPanels.tsx       ControlsPanel, ScoreTracker, OverlaysPanel, GameView
      QuickChatsPanel.tsx the 4 x 4 quick-chat grid and its slot editor
      Walkthrough.tsx     pinned stage, step rail, step copy, end card, mobile stack
      DPad.tsx            the pad icon; solid for real, traced for ghosts
      GhostCursor.tsx     the animated cursor that presses things
      NavBar.tsx          site navigation with scroll-spy and a mobile sheet
      Features.tsx        the feature list and its six demos
    data/content.ts       all page copy, the GUI replica's strings, feature rows
    story/useGuiStory.ts  one story, driven by scroll: sceneAt(index, progress)
    styles/
      tokens.css          colour, type, space, motion tokens; measured contrast
      interaction-kit.css press, bloom, hover, focus, spring release
      site.css            base, site chrome, then sections in reading order
  deploy.ts               build runner for Node-only environments
  DESIGN.md               the design system and why it looks like this
```

## Edit the content

Copy lives in `src/data/content.ts`, not in the components: `SITE`, `HERO`, `WHAT`, `WALKTHROUGH`,
`FEATURES`, `HOW`, `INSTALL`, `CTA`, `GUI`, and the footer columns. Change a string there and it
changes everywhere it is used.

Colours and type are custom properties in `src/styles/tokens.css`. The page has its own palette: a
near-black steel floor, a light ink, and amber for anything the visitor should act on. The app's own
cyan appears only inside the replica of the app, so the page and the product each keep their own
voice.

## Accessibility

- Every control is reachable and visible by keyboard; focus rings come from the interaction kit.
- `prefers-reduced-motion: reduce` removes the pinned walkthrough, the intro timeline, and the
  scroll reveals, and renders a static stack instead.
- Text pairs are measured for WCAG AA against each ground they sit on. The ratios are in
  `DESIGN.md`; re-measure after changing a colour token.
- The replica is decorative: its labels are real, but it is not a substitute for the app and is not
  announced as an interactive region.
