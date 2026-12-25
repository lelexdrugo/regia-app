---
name: regia
description: A control room for projects worked on by coding agents, designed as an editing room after dark.
colors:
  ground: "#14120f"
  surface: "#1b1815"
  raised: "#25211c"
  active: "#2d2822"
  border: "#2f2a24"
  rule: "#26221d"
  line-control: "#766c5d"
  text: "#efebe4"
  muted: "#c0b7a9"
  faint: "#a59c8e"
  lamp: "#e9a23b"
  lamp-ink: "#14120f"
  grease-pencil: "#efebe4"
  grease-pencil-ink: "#14120f"
  positive: "#86d0a5"
  negative: "#f08878"
  pill-accent-bg: "#2e2414"
  pill-accent-ink: "#edb052"
  pill-neutral-bg: "#2a2620"
  pill-neutral-ink: "#cfc7ba"
typography:
  title:
    fontFamily: "Schibsted Grotesk, system-ui, -apple-system, Segoe UI, sans-serif"
    fontSize: "22px"
    fontWeight: 600
    lineHeight: "28px"
    letterSpacing: "-0.01em"
  section:
    fontFamily: "Schibsted Grotesk, system-ui, -apple-system, Segoe UI, sans-serif"
    fontSize: "15px"
    fontWeight: 600
    lineHeight: "20px"
  body:
    fontFamily: "Schibsted Grotesk, system-ui, -apple-system, Segoe UI, sans-serif"
    fontSize: "13px"
    fontWeight: 400
    lineHeight: "18px"
  label:
    fontFamily: "Schibsted Grotesk, system-ui, -apple-system, Segoe UI, sans-serif"
    fontSize: "12px"
    fontWeight: 500
  mono:
    fontFamily: "IBM Plex Mono, ui-monospace, Cascadia Mono, Menlo, monospace"
    fontSize: "12px"
    fontWeight: 400
  wordmark:
    fontFamily: "Newsreader, Georgia, serif"
    fontWeight: 500
rounded:
  card: "6px"
  control: "4px"
  chip: "3px"
spacing:
  gap: "16px"
  pad: "24px"
  sidebar: "196px"
  row-compact: "30px"
  row-comfortable: "40px"
  control-compact: "28px"
  control-comfortable: "34px"
components:
  button:
    textColor: "{colors.text}"
    rounded: "{rounded.control}"
    padding: "3px 10px"
    height: "{spacing.control-compact}"
  button-hover:
    backgroundColor: "{colors.raised}"
  button-primary:
    backgroundColor: "{colors.grease-pencil}"
    textColor: "{colors.grease-pencil-ink}"
    rounded: "{rounded.control}"
    padding: "3px 10px"
  nav-item:
    textColor: "{colors.muted}"
    rounded: "{rounded.control}"
    height: "{spacing.row-compact}"
    padding: "0 6px"
  nav-item-hover:
    backgroundColor: "{colors.surface}"
    textColor: "{colors.text}"
  pill-decision:
    backgroundColor: "{colors.pill-accent-bg}"
    textColor: "{colors.pill-accent-ink}"
    rounded: "{rounded.chip}"
    height: "18px"
    padding: "0 5px"
  notice:
    backgroundColor: "{colors.surface}"
    textColor: "{colors.text}"
    rounded: "{rounded.card}"
    width: "340px"
---

# Design System: regia

This file is the visual system of the desktop app, for anyone who adds or changes a screen, person or agent. Two companions cover what a visual system can't:

- [`docs/design/writing.md`](docs/design/writing.md): how the app speaks, every string in both languages.
- [`docs/design/patterns.md`](docs/design/patterns.md): how the app behaves as a desktop app (notices, dialogs, updates, states, keyboard).

The tokens above are the default look, *Dark* (in the code, `montaggio`: the editing room). The values of all three looks live in [`app/ui/src/tokens.css`](app/ui/src/tokens.css), which is the normative source; `prove/contrast.js` checks every pair in every look.

## Overview

**Creative North Star: "The editing room, after dark"**

regia is an editing table in a dark room with a single lamp. Everything is warm black; the lamp marks only three things: what asks for your decision, what is selected, and time. The person who opens it several times a day comes to decide in minutes, often early or late, so the room is quiet and the lamp is found from across it.

It is a working tool, not a showcase. Fast scanning and trust in what you read come first, so the surfaces are flat, the radii tight, the type a newspaper grotesk that stays crisp at 13 px, and nothing performs an entrance. Two other looks exist for other light: *Light* (`foglio`), a neutral paper with dark amber for bright days, and *Black* (`nero`), pure black with white strokes and a cool accent.

**Key Characteristics:**
- Warm blacks, one hue: the lamp.
- Flat surfaces, one tonal step apart; a shadow only on what floats.
- One filled action per screen, in grease-pencil white.
- Labels, not an icon bar: someone who opens the app once a week must read where each item goes.
- Movement answers a gesture and nothing else.

## Colors

Almost everything is warm black; saturated colour is a signal, never a decoration.

### Primary
- **The lamp** (`lamp`): what asks for a decision, the current selection, and time (timecodes, counts). Measured on the five key screens it covers 0.3–0.5 % of the pixels. That rarity is its meaning.
- **Grease pencil** (`grease-pencil`): the one filled action on a screen, with `grease-pencil-ink` on it.

### Neutral
- **Ground** (`ground`): the room itself, behind everything.
- **Surface** (`surface`) and **Raised** (`raised`): panels and options, one tonal step each; **Active** (`active`) for the chosen row.
- **Border** (`border`) and **Rule** (`rule`): dividers. **Control line** (`line-control`): the outline of buttons and fields, kept at 3:1 or more.
- **Text** (`text`), **Muted** (`muted`), **Faint** (`faint`): primary, secondary and meta text, all at 4.5:1 or more on every surface.

### Signals
- **Positive** (`positive`) and **Negative** (`negative`): outcomes. Red is a mark next to what was cut and a quota over its threshold, never a band.
- **Pills** (`pill-*-bg` with `pill-*-ink`): the state of a task: decision (lamp), positive, negative, neutral.

### Named Rules
**The One Lamp Rule.** The lamp lights only what asks for a decision, what is selected, and time. Amber on every button would take its meaning away.

**The Mark, Not a Band Rule.** Red appears as an icon or a figure next to what it qualifies. A red band is the largest colour on the screen and asks nothing.

## Typography

**Body Font:** Schibsted Grotesk (with system-ui, Segoe UI)
**Mono Font:** IBM Plex Mono (with Cascadia Mono, Menlo)
**Wordmark:** Newsreader, in the wordmark only

**Character:** a grotesk with a newspaper's character, fit for a memo you read and decide on, crisp at 13 px. The mono has one job: timecodes, issue numbers, paths and commands.

### Hierarchy
- **Title** (600, 22 px, 28 px): the one heading of a screen.
- **Section** (600, 15 px, 20 px): a group inside a screen.
- **Body** (400, 13 px on 18 px compact; 14 px on 21 px comfortable): everything else. Prose stops at 72ch.
- **Label** (500, 12 px): metadata, notes, pills (11.5 px).
- **Mono** (400, 12 px): only for code, numbers that line up, paths.

### Named Rules
**The Tabular Where It Lines Up Rule.** `tabular-nums` goes only where digits form a column. On running text it widens Schibsted's punctuation.

**The No Default Face Rule.** Inter and Geist are every kit's face. The app keeps its own.

## Layout

A fixed sidebar (196 px) with labelled sections, and one screen beside it with a title row on top. Spacing runs on a 4 px base with one gutter (16 px) and one screen padding (24 px). The minimum window is 1024 × 700; below that, or at 200 % zoom, the sidebar closes and panels stack.

Density moves three measures together: compact is 13 px type, 30 px rows and 28 px controls; comfortable is 14 px, 40 px and 34 px. Setup asks how often the app will be used and picks one; Settings changes it.

## Elevation & Depth

Flat by default: surfaces differ by one tonal step, never by shadow. Only what floats above the screen has a shadow: the help dialog, the notices in the corner, and the moviola's card of the moment under the pointer.

### Shadow Vocabulary
- **Floating** (`box-shadow: 0 12px 32px rgba(0, 0, 0, 0.4)`): dialogs, corner notices and the moviola's card of a moment, with a 1 px `border`. That card lies over the stage, which is a `surface`, so its background is `raised`.

### Named Rules
**The Only What Floats Rule.** A shadow means "this is above the screen and will go away". Cards, panels and rows that stay in the page don't have one; the moviola's card of a moment does, because it comes and goes with the pointer.

## Shapes

Tight radii, chosen once: 6 px for cards and floating panels, 4 px for controls, 3 px for chips. Soft, large radii belong to consumer apps and are out. Selection is a 1 px line in the lamp's colour under the label, as wide as the label, everywhere.

## Components

### Buttons
- **Shape:** 4 px corners, height of a control for the density.
- **Default:** transparent, text colour, a 1 px control-line outline. Hover raises the background one step; press moves it down 1 px (90 ms).
- **Primary:** grease-pencil fill. One per screen, for the action the screen is for.
- **Disabled:** 60 % opacity, default cursor.

### Navigation
- **Style:** labelled items in muted text, an icon drawn as a CSS mask, a row high.
- **Hover:** text colour on the surface step. **Current:** text colour and the lamp's 1 px line under the label.
- A section appears only once its screen exists.

### Pills
- **Style:** 3 px corners, 18 px high, 11.5 px 500. Decision is the lamp's pill; positive, negative and neutral follow their signals.

### Settings rows
- **Style:** a two-column row: the setting's name on the left (320 px at most), its choices on the right. Radio groups and checkboxes use the system controls with the lamp as accent colour.
- No help line under a setting unless it answers a question the name can't (see the writing guide).

### Corner notice
- **Style:** a floating panel in the bottom-right corner, 340 px wide, surface background, 1 px border, 6 px corners, the floating shadow.
- **Content:** a short title, at most one line of text, then its actions: at most one primary, and a way to dismiss.
- See [patterns.md](docs/design/patterns.md#notices) for when to use it.

### Help dialog
- **Style:** a modal `<dialog>` on a 50 % black backdrop, surface background, 6 px corners, the floating shadow. Esc closes it, focus returns where it was.

## Do's and Don'ts

### Do:
- **Do** keep the lamp for decisions, selection and time.
- **Do** keep one filled action per screen.
- **Do** give every block its empty, loading and error state.
- **Do** keep focus rings visible: 2 px in the lamp's colour.
- **Do** check every new colour pair with `prove/contrast.js` in all three looks.

### Don't:
- **Don't** add a shadow to anything that doesn't float.
- **Don't** animate an entrance. Movement is feedback: 90, 120 or 160 ms, ease-out.
- **Don't** put amber on buttons, or red on a band.
- **Don't** use icons alone where a label fits, or monospace as decoration.
- **Don't** draw a section, a block or a screen that isn't built yet.
