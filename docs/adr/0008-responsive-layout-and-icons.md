# 0008 — Responsive layout with a minimum window threshold

- Status: accepted
- Date: 2026-12-29

## Context

The GUI is a desktop application, but it must remain usable when tiled,
maximized, resized, or displayed on a small screen. A fixed `760×520` minimum
with a fixed `244 px` sidebar, fixed `24 px` content padding, horizontal form
rows, and a fixed `260 px` MIME column causes overflow and wasted space below
roughly 900 logical pixels.

Iced has no CSS percentage layout. Fluid behaviour comes from `Fill` /
`FillPortion`, min/max constraints, and explicit width breakpoints. Text,
buttons, inputs, radii, and icons must remain readable rather than shrinking
with the window.

## Decision

All GUI work follows a responsive layout with an explicit minimum window size
and breakpoints. This is a permanent GUI policy, recorded here as the required
reference.

### Window threshold and breakpoints

- Main-window minimum: `640×480` logical pixels.
- Default window: `1080×720` logical pixels.
- Wide: width `>= 900 px`.
  - Full `244 px` text sidebar, `24 px` content padding.
  - Content card maximum width `1040 px`, centered on very wide screens.
- Compact: `760 <= width < 900 px`.
  - Sidebar collapses to a `64 px` vertical icon rail with localized tooltips,
    active highlight, scrollable navigation, and a fixed footer.
  - Content padding `16 px`; form rows remain horizontal.
- Narrow: width `< 760 px`.
  - Same icon rail.
  - Content padding `12 px`; form rows stack label above control; fixed-width
    MIME columns become stacked rows.
- Main-window width is tracked from iced `Opened`/`Resized` events; child
  windows keep their own `260×160` minimum and never change the main layout
  mode.

### Fluid sizing rules

- Use `Fill` / `FillPortion` for content, cards, inputs, pick lists, and
  scrollable regions.
- Use fixed px only for readable controls, design tokens, and minimum sizes.
- No all-percentage layout; no fixed-width table columns in narrow mode.
- Scroll vertically when content exceeds available height.

### Navigation rail icons

- Until a richer icon set is adopted, the compact rail uses monochrome
  Unicode glyph icons tinted by the theme palette, with localized tooltip
  labels and active-primary state.
- TODO: evaluate symbolic SVG icons through iced's `svg` feature (`resvg`
  dependency) or a small subset icon font. Keep navigation icons monochrome and
  theme-tinted; avoid emoji, fixed-colour bitmap icons, and per-app palette
  duplication.
- Icons and tooltips stay in sync with the full sidebar through one shared
  navigation-entry source.

## Consequences

- Narrow/tiled windows remain usable without horizontal overflow.
- Wide layouts stay readable through the centered content maximum width.
- GUI changes must preserve the breakpoints, minimum window size, and fluid
  rules; tests cover breakpoint selection, resize handling, and view
  construction in every mode.
- The icon-rail representation remains replaceable without changing the
  navigation model or layout breakpoints.
