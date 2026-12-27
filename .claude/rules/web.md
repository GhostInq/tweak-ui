---
paths:
  - "web/**"
---

# Web kit

- `web/ui` (`@tweak/ui`, source only), `web/theme` (`@tweak/theme`: the theme crate's `css` as WASM), `web/gallery`
  (Storybook): a pnpm workspace with its own lockfile. Decisions: `DESIGN.md` (Web kit).
- The spec is the GPUI kit and `DESIGN.md`; the code is ported from a Vue kit an app already has. A component comes
  when an app needs it, checked against its GPUI counterpart (look, states, motion); no parity for its own sake.

## Surface

- `@tweak/ui`: the `Tw*` components, `useToast`, `applyTheme`, `setWords`, `setGlyphs` and `glyphs`, `dismissTop` (a
  host's back gesture closes the top layer as Escape would), `TONES` and `SIZES`, their types; `styles.css`, imported after the app's `@import "tailwindcss"`; `@tweak/ui/vite` (`tweakUi()`:
  the kit as source, never pre-bundled, and its icons).
- Its CSS for an app: the faces (`tw-panel`, `tw-pop`, `tw-bar`, `tw-field`), `type-*` (`type-dialog` for modal and drawer titles), the theme's colors (`text-fg-1`,
  `bg-tone-soft` under a `data-tone`), the density scale on any spacing utility (`p-u-4`, `-mt-u-1`), `layer-*`,
  `safe-*`, `touch-target`, `touch-row`, the `touch:` and `motion-full:` variants.
- `@tweak/theme`: `loadTheme(wasm?)`, a theme file's text to `[name, value][]`.
- A page reads the theme's names (`DESIGN.md`, Names); `tokens.css` maps Tailwind's onto them.

## Options

One grammar for every component (`DESIGN.md`, Web kit, Options):
- `tone` and `size` are `Tone` and `Size` (`options.ts`), never a component's own list; a `tone` defaults to neutral.
- `label` is a caption one sees, `title` a block's heading, `description` the line under either; a slot replaces the
  prop of its name. `icon` is a glyph (`TwIcon` alone takes `name`); `#leading` replaces the leading visual, `#actions`
  holds the buttons.
- `TwButton` fills a pressed glyph by default. `:solid="false"` keeps the leading glyph outlined when its inner strokes matter.
- `TwTextarea` uses native `rows`, not a single-line control height. Enter inserts a newline, including inside forms.
- A name for assistive tech only is the `aria-label` attribute, which reaches the element that takes the focus.
- A part the kit draws is named by `<part>Label` (`closeLabel`, `offLabel`) or the app's `setWords`; an opt-in one takes
  `boolean | string` (`reveal`, `clear`, as `error`). With no word it is left out, but a toast's close.
- `persistent`: what must be answered; no close is drawn on it. Reka tracks swipes and resolves snaps; the kit animates the offsets (`DESIGN.md`, TwDrawer). Reka's registered lengths do not inherit into pseudo-elements.

## Rules

- The kit derives no color, size or font: a name it lacks goes into `tweak_theme::css` first, then the bless.
- A tint is `data-tone` with `--tone-*` (`base.css`); the prop is `tone`.
- `class` and `style` dress the visible root (a field's frame, a switch's row, a dialog's card); other attributes go to
  reka's root where there is one (its options and events stay open), else to the control. A renderless root takes
  `inheritAttrs: false`. The kit's defaults bind before the caller's attributes, so the caller's win.
- A glyph the kit draws is a key of `glyphs` (`components/icon/glyphs.ts`), never a literal in a component.
- Distance moves through `--travel` (0 when motion is reduced); a loop runs only under `motion-full:`.
- Hover looks sit under `@media (hover: hover)`: a tap would leave them lit.
- Every component gets a story file, `web/gallery/stories/<kind>/<Component>.stories.ts`: `component`, a Playground whose
  args drive the Controls, then Variants and States that draw every prop and slot, not only as a control
  (`stories.test.ts`; `UNDRAWN` lists what draws nothing); made of kit components only, naming no app.
- `web/ui/tests` hold the rest (copy, literals, layers, glyphs, scales, where component CSS lives, the density scale,
  where attributes land, every option in a story); a rule they enforce stays there.

## Generated, committed

- `web/ui/src/theme.generated.css`: `TWEAK_BLESS=1 cargo test -p tweak-theme css`.
- `web/theme/dist`: `pnpm --dir web/theme build` after a change under `theme/` or `web/theme/src`; a test compares
  the sources' hash. Committed, so a git install builds no Rust.

## Traps

- A plain `@theme inline` redeclares the theme's names in `:root`; `@theme inline reference` does not.
- A role in the `font` shorthand outranks `text-control-*`: `type.css` writes longhands.
- An SFC `<style>` lands before Tailwind's layer order, so its `@layer components` sinks under `base`.
- Tailwind sorts one property's utilities by name: a caller's `w-48` loses to the kit's `w-full` on the same element.
  The caller writes `w-48!`.
- A density step off the scale (`--spacing-u-*` in `tokens.css`) draws nothing; a test lists every one the kit names.
- Reka's portals draw only once mounted: no server render reaches a dialog, so `attrs.test.ts` mounts in jsdom.
- Interrupting a modal drawer's exit can retain its layer through Reka's pointer guard. A host with an inert background can use `modal="trap-focus"`.
- The icon plugin takes every literal `icon-[set--glyph]`, comments included.
- The engine's exports carry `tw_`: a bare `free` replaces libc's in the native build clippy runs.
- Reka sets `--reka-*` at runtime: the contract test exempts them.
