# Design engine and UI kit

## Goals

- Any look is a file: no rebuild, no code. `oled` is one preset, the default; the web's is another.
- One kit for many GPUI apps; an app's plugins can draw their UI through it, as data.
- Speed and memory first: whatever can be done once per theme change is never done per frame.

## Status

Done:

- Theme: `theme/` is `tweak-theme`, no GPUI: knobs in OKLCH, source overrides, the file as a patch over a preset
  (`version`, `extends`, migration, a bad key skipped), presets `oled`, `hud`, `web` and `winter` parsed once, single-edit validation
  (`edit`), resolution to plain data. The kit maps it to GPUI once per change, skipping `gpui-component` updates and
  stage rebuilds when their projected fields stay equal. The kit's `look` is the look's one owner: the app's
  non-persistent defaults (`look::set_defaults`), the app's file as a patch, a run's keys over it (the gallery's
  `TWEAK_KNOBS`), never saved, and the stage's suggested accent; the app reads and writes the file (`look::open` takes
  its text and a `save`). The tweaks UI is the app's own, on `look::tweak`.
- Surfaces: bars, panels and pops by one recipe; washes over them; `flat`, `subtle`, `glass` with `veil`, `frost`,
  `lens`, and a pop's own veil and frost.
- Style: `soft` and `hud` characters, text roles, control heights, live tweaks, copy and paste of the theme file.
- Renderer support and limits: see `vendor/README.md`.
- Per-frame costs: the fork's and the kit's hot paths, cached parts of a view (see Measured).
- Stage `image` and `video`, `accent: auto` (see Stage).
- Tours: the kit's runner, anchors and data; the gallery's Tour story (see Tours).
- Noses: a pop points at its target with a sharp nose (`pop_toward`), drawn as part of the pop's outline, so a flat,
  subtle or glass face has its fill, border, blur, edge and shadow clip follow it (see Noses).

## Theme file

Three layers, each partial, each over the one before:

1. Preset (`extends`): a built-in file, `hud` by default.
2. Knobs: a few values that generate every token.
3. Overrides: a source color set by hand when a knob is not enough (`"text": "#F2F5EE"`): `page`, `text`, `success`,
   `warning`, `danger`, `info`. The accent is a knob already.

```json
{ "version": 1, "extends": "hud", "text": 16, "contrast": 1.2, "overrides": { "page": "#1A1D19" } }
```

A missing key is the layer below; a bad or unknown value is skipped with a log, never the whole file. What is saved
is the patch the user wrote, never the resolved result: a value left out keeps following its preset, and a change
writes only the knobs it changed against the knobs on screen (defaults included). The file carries a `version`; an older
one is migrated on load, a newer one read as far as it is understood. No file, or a broken one, is the base preset.

When resolved in `look`, four layers stack in order: built-in preset (`extends`), optional app defaults
(`look::set_defaults`), the saved file, and the run's `session`. Defaults sit above the preset and below file and
session: `extends` and `version` in a defaults patch are ignored (the file names the preset), `overrides` merge key by
key as in any layer, and defaults are never written by `look::json` or `save` and survive `pick`, `paste`, and file
replacement. Setting an equal defaults patch publishes nothing; a different one republishes once.

### Knobs

| Knob | Values | Status |
| --- | --- | --- |
| `accent` | `"#RRGGBB"`, OKLCH `l`, `c`, `h`, or `auto`: from the stage's file or the host's current artwork | done |
| `mode` | `dark`, `light`, `system` | done, no `system` |
| `contrast` | how strongly text, strokes and washes stand off the page: 1 the web's, 0.9 `hud`'s, more for readability | done |
| `ground` | the page's lightness within its mode (OLED black to dim); every layer is a step off it | done |
| `lift` | how far panels stand off the page: 1 the web's cards, 0.25 `hud`'s hairline panels | done |
| `tint` | 0 to 1: how much of the accent's hue the greys take | done |
| `surface` | `flat`, `subtle`, `glass` | done |
| `veil` | how much a translucent face's own color (`lift`'s step) covers the stage: a dim in dark, a mist in light | done |
| `frost` | px of blur behind a translucent face | done |
| `lens` | px glass bends at its edge | done |
| `pop_veil`, `pop_frost` | the same for what opens over the page: menus, popovers, dialogs | done |
| `pop_lift` | `lift` of what opens over the page: 1 the web's step, 0.4 `hud`'s | new |
| `stage` | `plain`, `clean`, `noisy`, `grid`, `image`, `video`, `artwork`, `snow`; `animated` for blobs that drift | done, no `animated` |
| `decor` | `none`, `new-year`: decorations over the page on any stage | done |
| `media`, `blur`, `dim`, `fps` | an image or video stage's file, px of blur (an image's), the page's color over it, frames a second at most (a video's); one file for both stages, kept across the others, dropped by `set_stage` between `image` and `video` | done |
| `density` | `compact`, `comfortable`, `spacious`: paddings and gaps | done |
| `scale` | the whole UI's zoom, controls included | new |
| `radius` | px of the largest step | done |
| `text` | body px; every step scales with it | done |
| `font`, `mono` | families (`system-ui` the platform's) | done |
| `fallbacks` | families tried in order for a glyph `font` and `mono` lack, one per script they do not cover (Cyrillic, han); `hud` has `Exo 2`, `Microsoft YaHei UI` | new |
| `style` | `soft` (the web), `hud` (square, capitals): the widgets' character | done |
| `caps` | `all`, `captions`: a `hud` with only its captions in capitals sets names bold in sentence case; a page's own list's group titles (`Text::Group`) keep them | new |
| `motion` | `none`, `reduced`, `full`: what moves (see Motion) | new |
| `nose` | `true`, `false`: a pop points at its target with a nose (see Noses) | done |
| `popup` | `fade`, `rise`, `pour`: how a popup comes out of what it was opened from, at full motion (see Popups in Motion) | done |

`style` resolves to a struct (`Character`): the text roles' table, the controls' heights and captions by size, a
filled or washed pick, pills or squares, ticks for a stepped slider, a featured panel's brackets. Only `style` is in
the file for now: a field becomes patchable once it is independent of the others (a filled pick should not also
decide the switch's shape).

## Tokens

Resolution runs on a change only, in three steps, before any adapter reads the result:

1. Knobs to sources: the page, text, accent and status colors, fonts, sizes.
2. The file's overrides replace sources: an overridden page replaces `ground`, an overridden text leads the lesser
   text too.
3. Everything derived from sources: tones (hover, soft, ink), text levels, faces (fill, stroke, shadows, backdrop),
   the stage. An override therefore reaches every face that draws it.

- Widgets read tokens, never knobs or literals; control heights follow `style` and `scale`, paddings and gaps
  `density`.
- Every fill is a face or a wash. `surface` draws every face by one recipe: the chrome (bars), panels and pops are
  one material that differ only by their step off the page. What covers the page's text (`chrome`, `plate`) is that
  material over the page's color, opaque, as a translucent one would show the text. A wash (hover, selected, a well, strokes, a tone's soft)
  is translucent over that material, so a field reads the same in a bar and in a card. The stage is the page, the
  same under every surface. Only a control's own mark is opaque: a solid fill, a thumb, a tick, an accent corner.
  Media is the exception: art fades into the page's color, and a control over it sits on a scrim of bounded alpha.
- Text roles are tokens, one table per style. Both use a 14 px base and `text` scales every step.
  Soft pairs regular rows with semibold headings at the same size. DirectWrite can map intermediate weights
  to the next heavier face. The character picks the dialog title (`type-dialog`), bar title, compact name and note roles.
  `markdown_as` sets the role for paragraphs and minor headings together. A field takes a role's family and size only: the caret
  follows no case or tracking.
  `badge` is a tag in a role's wash; `badge_outline` is a tag in a hairline of the role's color with an optional glyph, for a
  state a value is in (it reads as no button). `tile` is a square in a role's wash and edge holding an initial or a glyph
  in its ink; `dot` a round mark of a color before what it marks.
- Readability is checked after overrides, on the pairs of paint the kit draws (a role's text on each material it is
  allowed on, a variant's caption on its fill, hover included); a caller who repaints owns the contrast. Text over
  media (an image or video stage) needs an opaque face or a scrim of bounded alpha: no check can know a video's
  pixels.
- The theme crate knows no GPUI: its own color and size types, converted once in the adapter. Tests run without a
  window, and the same crate writes the web kit's CSS custom properties: one source for both (see Web kit).
- One snapshot is published per change; a theme change snaps. Scoped tokens, later: a subtree with its own accent
  (a game page in its art's color) resolves a second snapshot and lends it to the children it builds.

## Component model

`widgets::WidgetAssets` embeds the glyphs the controls draw themselves. Browser hosts can use it without fetching icons on first paint. A host with overrides supplies one asset source: its own files first, then `WidgetAssets`. The host owns its fonts and other art.

GPUI already is the reactive layer (`Entity`, `notify`, `Render`); the kit adds conventions, not a second framework.
A view is a function of a view model: the owner's logic projects its state into plain data, the view renders it and
sends commands back, nothing else.

1. Primitives: functions that return a styled `Div` (a surface's face, a text role, a row's look). Visual only; the
   caller chains anything. Rows edge to edge in a panel are `rows()`: it draws the hairlines between them and rounds
   the outer rows to the panel's inside, since GPUI clips by rectangles only. Flush children use `panel_inner_radius`
   or `pop_inner_radius` on the corners they share with the face. `rounded_grid` trims just the lines that meet
   those corners. A row draws no border of its own;
   `flush()` drops the panel for a host that frames the rows already (a dock, a pop). `Rows::uniform` reserves the
   full height of an equal-height run inside a scrolling page. It builds the visible rows, one neighbor each way and
   both ends for keyboard entry. `Rows::measured` lays out wrapping rows at the page width, correcting estimated heights
   against the page's scroll handle. Pass sorted indices of rows with tab stops and retain any open triggers. A
   `Row::memo` in it stays as drawn until an entity it read or its revision changes. Both keep focus and its keyboard
   neighbors mounted by stable key. The page owns scrolling and focus reveal. GPUI
   clamps a corner to half a box's shorter side, so with a radius over about half a row's height an outer row's wash
   shows a px or two past the panel's corner; a CSS clamp needs the quad SDF to pick its corner by distance.
2. Controls: a function that returns a `Stateful<Div>` made a control by `control`: an accessible role and name,
   and a focus ring shown only on keyboard focus (outside the box; inside for a collection's item, edge to edge with
   its neighbors). The caller's `on_press` makes it a tab stop and its one callback, which a click, Enter, Space and
   assistive tech all reach, so a look-only sample or an unavailable control never takes focus; `.keeps_focus()`
   leaves the focus where it is on a pointer's press (an action beside a field, or one that removes itself), its tab
   stop kept. Names are required.
   Every control is an element: its caller's style, handlers, focus and `.tip(..)` work on it as on a `Div` (a builder
   holds its `root` and `element!` forwards to it; `element_tests` lists them), so none is wrapped to get one.
   A select is `Dropdown` over a face of the current label (`select`, whose label is a text or a glyph and a text in a row; `quiet_select`, no face at rest, for a value at a row's end; or the caller's own): it owns the trigger's role, name, value
   and availability. A collection's item takes `on_activate`: the same callback, its collection keeping the stops;
   `ListBox` is that collection for rows in the caller's box, headings between them as plain children (a field that
   drives such a list is `drives_grouped`, told where the headings are, so it scrolls to the row); `.menu()` makes
   it a menu of commands. `ListBox::windowed` uses the page's scroll for one run of options of known heights.
   It shares viewport layout with `Rows::uniform`, keeping the current tab stop and focused neighbors by key.
   `Dropdown::windowed` shares the labels across draws. Long flat menus have a fixed width and make only mounted
   rows, including their `details` (metadata and actions). A new snapshot resets the filtered list.
   `Dropdown::windowed_multi(id, name, MultiSelection, width, on_event, cx)` is a multiselect on that list. `MultiSelection::new(options,
   selected, empty)` is a cheap `Clone` over the shared options (`empty` is the localized placeholder and value for no picks,
   never an option): a bit per option, so a row's check is an indexed `contains`, and the accessible value (the picked
   labels in option order) and the face's chips are made at `toggle`, never at a draw. The face is a `select` of up to two
   clipped chips and `+N`, plain text with no button inside. The owner toggles on `Pick(index)` and closes on
   `Open(false)` only. `set_selected` resets picks on the same snapshot, preserving scroll. `same_options` checks snapshot identity.
   The button describes its picks. Rows are
   `MenuItemCheckBox`es for short and long lists alike, none `selected`, and a pick keeps the focus on
   its row, so Space, Enter and the arrows toggle again and again; it opens on the first pick.
   A `Dropdown`'s list lines up with its trigger's start or end (`.align`), opens scrolled to
   its current option and has a scrollbar; an editable one keeps the focus in its field while the list opens (as the
   user types) until Down or Up moves into the list. `.actions(at, [(glyph, label)])` ends
   option `at` with buttons seen while its row is under the pointer or one of them has the focus (Tab from the row goes
   through them, then out); a press is
   `.on_act`'s `(option, action)`, never a pick. `.footer(at)` makes the options from `at` commands under a rule,
   never the current one. `Dropdown::icon(at, path)` and `Item::icon(path)` put a passive glyph before a row's label,
   leaving checks and actions at the end.
   Commands are `Item`s, each with its own `.on_pick` (`.on_pick_in(&view, ..)` on a view while it is there), in a `Menu` or a `ContextMenu`; a `Dropdown` is for values.
   `Item::act(glyph, name, act)` adds a button at an item's end, as `Dropdown::actions` at an option's (one code, `acts.rs`).
   `Menu::new(name, |open, cx| trigger, |cx| items)` is a button's menu, under it and lined up with its start or end
   (`.align`, `.width`, `.disabled`, `.tip`, `.tipped`); its trigger is made by the caller, who styles it there and may light it
   while `open`; the menu makes it a button of its own name. `ContextMenu::new(name, area, |cx| items)` opens at a right press on `area`, with a backdrop over it: a
   press beside the menu closes it and goes no further. Of areas one in another the innermost opens. Both keep whether they are open themselves (gpui-base's
   `PopoverState`) and make the items only then; `.open(open, on_open)` hands that to the caller, who closes it or draws
   by it. A menu's list shows whole where the window has the room, a branch's scrolls past 300 px. The first item takes the focus; Escape, Tab,
   a press outside and a pick close the menu and give the focus back before the pick runs, and a closed menu takes no
   second one. An item is `.checked(on)` (a checkbox), `.current(..)`
   (one of a few), `.danger()`, `.disabled(..)`, `.stays()` (the menu is left open by its pick), has an `.icon`, in a
   color of its own with `.tint`, words at its end (`.meta`), and starts a group with a
   `.rule()` or under a head (`.group(head)`), neither ruled when first. `.branch(items)` opens a list beside the row (the
   pointer over it, Right or a press; Left and Escape go back to the row, another row takes it away) on its current item;
   a checkbox in it leaves the menu open and the focus on it, for the next pick. The keys pressed in a menu stay in it.
   A disabled `Dropdown` is
   dimmed like any unavailable control. `keycap_button(id, text, name, cx)` is a `keycap` that presses (a button, a ring,
   a pointer and a stronger border under it); `capped_with(face, cap, variant, role, size, cx)` ends a control with such a cap (`capped` is it with a look-only one), and a press on the cap is its alone, never the face's: a `toggle` takes one the same way (`toggle_look(on)` gives the variant and role it draws); `grid(step, color)` fills a `relative` box with the stage's grid.
   `tabs(..)` is a strip along the top, or a rail down the side (`.vertical()`, its mark at the left). `.icons(paths)`
   leads each label with its glyph; a badge at the end gives the tab its accessible description. Each `.live(index)`
   adds a dot to that tab independently of the selection. `.compact()` uses the
   tag's face. A rail tight on height closes up to the control height, then scrolls. A strip along the top wider than
   its box scrolls (except `fill`), revealing the picked tab when it first shows and when the pick changes.
3. Components: `#[derive(IntoElement)]` structs with `RenderOnce` once a control keeps state between frames under its
   id: a segmented pick and a list (their items' focus handles), a slider (its drag and the steps sent ahead of a
   frame), a select (its trigger's focus).
4. Views: an `Entity` that owns state (a select's open list, an input's text, a dialog, a tour).
5. Parts: a region of a view that redraws apart, `part(cx, render)` drawn as `part.clone().cached(style)` by any view
   (one inside a cached view drawn again replays if it painted the last frame): the style carries its
   outer size, its root fills it. A hover in it redraws only it; its view's change reaches it because it read the
   view (the fork dirties a view when an entity it read is notified). A list's rows of one height can be parts too.
   Never change an entity in a render without `notify`; a global changes through `refresh_windows`; no
   `group_hover` across a part's edge (its replayed listener keeps the group's hitbox of an older frame).

Keyboard:

- Tab and Shift-Tab walk the window's tab stops in paint order: the kit's actions, handled on the app's root. A
  handle tracked twice (a number field's wrapper and its editor) is one stop (a fork change: stepping skips the focused id).
- A collection is one tab stop (`roving`): the item focused, else its current one, so Tab leaves from where the keys
  moved and comes back to the current item. An item's focus is kept under its own id: a reorder keeps it. In a radio
  group (segmented) the arrows, Home and End pick and focus; in a list (`ListBox`) they move the focus only, Enter
  and Space pick; a pop's list is no stop, opening it gives the focus. A slider steps by its step,
  else a hundredth of its range, by the arrows and assistive tech's increment, and by the wheel once it is given it.
- A select opens on a press, Down or Up, with the focus on its current option; the list's keys are a list's. A pick
  or Escape closes it with the focus back on the trigger; Tab and Shift-Tab close it and move on from the trigger.
- Escape is the kit's `Dismiss`: the innermost handler around the focus closes its pop, an open list before the app's
  own.
- The kit's Tab, Shift-Tab and Escape are bound in the `Kit` context that `navigable` sets on the root, so a deeper
  context wins: gpui-base's (a textarea's Tab indents) and the app's. A root with a context of its own takes
  `root_context(..)`, since `key_context` replaces.
- Focus moved by the keyboard scrolls into view, its ring included, in every scroll container around it, the least it
  can, to its content box (a fork change: a scroll container takes `request_autoscroll`, so a text field's request
  reaches it too); drawn so a frame later. A pointer's focus does not scroll.
- The ring (`focus_outline`) is drawn after the tree, at its draw priority, in its ancestors' clip grown by the ring:
  no padding for it, and a scroll container's edge does not cut it. What opens over the page goes through `overlay`
  (deferred at priority 1), so it covers the page's rings and its own draw over it.
- A control removed while focused hands the focus back to the app's root (`on_focus_lost`), so its keys still work.

A stateful component takes a stable id from its caller, and keeps its inner state (hover, transition) under that id,
never under its type name or position: two rows of one list must not share or swap state when reordered.

Variants are enums (`Variant`, `Role`, `Size`; `Variant::Link` is text in a line, underlined on hover). Options are data the caller gives (a segmented control's labels and
the picked index), never a trait of the theme's knobs. Text editing, scrolling, tooltips and virtual lists come from
gpui-component, painted from the same tokens (its theme is set from them on each change); the kit owns what is
visible. Glyphs are the app's assets: a kit widget takes an svg path or a made `Svg`, except the few it draws itself
(a checkbox's check and minus, a number field's minus and plus): the stock set's path is the default and a prop
(`.glyphs(..)`) overrides it, so no app edits the kit for an icon.

A control composes like an element, since an app lays it out and decorates it: a function returns a `Div` or a
`Stateful<Div>`, a builder (`Slider`, `Tabs`, `Callout`, `Field`, `Progress`, `Collapsible`, `Rows`, `NumberInput`,
`TextField`, `Textarea`, `CheckTile`, `RadioGroup`, `Dropdown`, `Popover`, `ContextMenu`, `ListBox`, `LongList`; not
`Menu`, whose trigger its caller makes) takes
`Styled` (`.w(..)`, `.mt(..)`, `.opacity(..)`) and handlers on its root, and `Checkbox` and `Switch`, whose root is
gpui-base's primitive, take hover, focus and tab stops from the element at render. Roles and names are set when a
control is made; a caller's handle, tab stops and hover are read back at render (`Focus::of`), so they win, through
`anchor` and `.tip(..)` too. A control over an editor takes `.editor(..)`, run after the kit's options, for any of the
editor's own; `rows()` takes any styled element (`Row::any` the rest); `anchor` and `tipped` forward to their element.

Where a control can be drawn in more than one way, the way is a `Look` enum on its builder, chosen at the call and drawn apart from the
behavior, which is the same for all (`widgets/form/slider/`: `look.rs` draws and says which value a point is, `mod.rs` presses, drags and
steps). The style gives the default only where it already had a say (a ticked style draws a stepped slider in ticks); it has no knob
of its own for a look. `RadioGroup` has `Circles` (labeled circles, `.horizontal()` side by side), `Segmented` (cells in a
track: the accent's wash in a well, or its solid fill in a hairline frame) and `Rows` (a dialog's choice: a row per option,
its mark before its label and `.hints(..)` line, which is also its accessible description); `segmented(..)` is a group with
the second (`.divided()` puts a hairline between the cells of a framed track; a well keeps its gaps). `Slider` has `Rail` (a thin track under a round knob), `Ticks` (a tick per step, which needs `.steps(..)`) and
`Bar` (a thick bar cut at the value, a stick for a knob, a dot per step; the whole slider is the place to press). A bar is as thick as
the slider is tall less its stick's reach, so a caller's `.h(..)` sizes it, and at an end the stick leaves a small tail (`TAIL`, a few px). The pieces of the bar before and after the stick are lit as far as the
value goes (both at the highest, none at the lowest), and each is a slice of the bar's round end, cut by the stick's gap: drawn as a
box as wide as the bar is thick under a mask of what is seen (`Slab`: `cast` and `shown`), because the renderer cuts a corner radius
larger than half its box at the middle, with a step in the edge. `.vertical()` runs it up from the bottom (`Frame` measures a span
`along` it and `across` it, so a look draws once for either way; its bubble is beside the knob, not over it). `.label(..)` puts a
bubble over each knob (both of a range) while the slider is held or has the keyboard (not on hover: `.tip(..)` is that, and any look takes one); it is a pop beside the knob (`place::beside`) with no
nose (`pop_bare`: the fork leaves a nose out of an edge shorter than its wedge, so a short word would have had none and a long one
would), and takes no focus. `Slider::range(..)` is the same builder with two values and every look: one `Chosen` (shares, `from`
and `to`) is what is drawn and what is sent, a press takes the nearer knob (the later where both stand together, and a drag then
lets the pointer pick), the knobs do not pass each other, and each knob is a tab stop with its own focus handle: the second is a
box over the first, so a ring and a press land on the whole slider and the press gives the focus to the knob it took.
Touch uses `Window::on_axis_drag`. The kit previews locally, sends the release position once and discards cancelled previews.
A stepped track takes the wheel only while `.wheel(true)`, as a list scrolled past it would change its value, and passes touch
scrolling through. The gpui-base 1.0 track writes on contact and treats cancellation as release, so it cannot replace this
controlled slider in a scrolling list.

Widgets are grouped by kind, `widgets/{form,menu,nav,feedback}/`, and used flat (`widgets::checkbox`). Form: `switch` (`switch_pair`: the off-on pair whatever the pick; `.dense()` narrows the cells, not the thumb track),
`checkbox` (a builder; `Check::Mixed` for a select-all; `.labelled()` draws its name beside the box, the whole row one control), `check_tile` (a builder: a large choice card that is a checkbox, a header of the checkbox's box and the name in `Lead` over the caller's children; accent edge and soft fill when checked; `.on_press`, `.disabled`; the box is the labelled checkbox's, `checkbox::tick`), `radio_group` (looks: above; `segmented` for the cells), `Slider` (looks: below), `input`,
`text_field` (the kit's frame around `input`, a `leading` or `trailing` side in a cell as tall as the field less an inset,
at least as wide: a glyph there is as far from the side edge as from the top and bottom, a keycap takes `.h_full()` to fill
its cell; `.prefix(..)` is a short dimmed text before the value as wide as it is (an axis, a unit), no cell; `.dense()` takes two units of room at the edge of bare text, not three, for a short value in a narrow box; `.reveal()` makes the trailing side an eye that shows and masks a masked state's text, no tab stop, its name `Words::reveal`; gpui-component's `InputGroup` forces its own focus border and disabled wash, so the kit does not take it),
`textarea` (its editor at the smallest size, so its text sits where a text field's does: the frame adds what the editor's own padding leaves), `number_input`, `Field` (a caption, a hint or an error around a control: it only draws, the control keeps
its name and focus). Nav: `tabs` (the strip; the caller draws the panel by the current index), `steps(id, labels, at, cx)` (a numbered, labelled step indicator, not interactive: numbers are `keycap`s, the current step lit and the earlier ones read, a hairline between two growing with the width given; a list whose current item is `aria_selected`, as the fork has no current property), `toolbar` (gpui-base's `Toolbar`: Left and
Right walk its controls, wrapping, with Tab walking them too; `separator` between groups), `pager` (one thing in several pages, a picture among
a pin's: arrows over its content at its sides, `n / count` at its foot, Left, Right, Home and End while the focus is inside, the keys bound in `PAGER_CONTEXT` by `bind_keys`;
it draws no page and keeps none: `at` is the one shown, `on_page` hears the one asked for and the pages go round; the arrows' names are `Words::previous` and `next`, their
glyphs `.glyphs(..)`, `.label(..)` names the page in the counter, and nothing is drawn over one page; a press on an arrow goes no further). Feedback: `progress`
(a value, `.parts(..)` of a whole in `Shade`s (a color, or `Shade::Hatched`: stripes of what is the user's own; `Shade::square` is a legend's mark), `.indeterminate()`, `.thin()` for a bar under a line of text), `spinner` (a glyph that turns once in 1.2 s while something works, moved by the window, still where motion is not full) and `callout` (the title wraps to two lines and shows a tip only when cut; `.lines(n)` limits a plain description; `.body(..)` replaces it with rich content under the title; `.points(..)` lists icon and text pairs across the full width below the description and action; folding leaves only the title). Flat: `toggle` (a button on or off), `button_with_icon` (a button with an icon before its caption, in the caption's colors), `collapsible`
(a header over a body, folded by the caller's `open`: a header that is a button with a chevron, or a plain one, with
`.trailing(..)` controls beside it that a press on never folds; `.level(n)` a sub-header of a deeper group, a fold with no body of its own (the chevron first, 34 px, sunken on the root so a list rounds it, the start in by `indent(n)`, its name, count and aside the caller's; without a fold no button, the chevron's room kept), `.tree(level, inset, pitch)` a disclosure at the row's pitch including the divider, the caller's fill and starting inset, full-height `Rows::guides` through the divider then a chevron in one indent; `.inline(n)` the fold line that opens a hidden group of rows (no fill, 36 px, meta text); for a flat list in `rows()`, where groups and children are sibling rows; `guides(levels, cx)` the lines a nested row shows before its index, one `indent(1)` slot per level with no gap between, and `indent(level, cx)` the one rule for a level's width (unit x 5); the callout is built on it), `grip` (a side panel's
trailing edge, dragged to size it: gpui-base's `resize_handle` owns the band, its cursor and the drag, the kit draws an
accent line by its state and resolves the size by `Span`: free from `min` to `max`, and stops under it, a rail or 0,
each taken only once the pointer reaches it; a hidden panel's edge waits at the start, lit when the pointer finds it;
a grip follows only the drag its own band holds), `toast` and `note` (a title, a description or both. `ToastLook::Card` fits its text: up to three lines alone, or a two-line title and a full-width description of up to three lines. The top corner takes the icon's tint; success, warning, danger and info have stock icons, `.icon(..)` replaces one. The small close sits at the top right but follows the actions in Tab order. `.action(..)` or `.action_with_icon(..)` below the text, a second action primary, `.sticky()` to stay. `ToastLook::Edge` keeps the edge layout and text-only actions; pushed to the window's `Toasts`, which mounts at the root as `Dialogs` does and stands at a `Spot`, the bottom right unless `place` says: a corner or the middle of the top or bottom edge), `edge_toast` (a note that slides in from a screen's edge and takes no input, its key a hint: a card, square and flush with that edge, with a tone's stripe, a glyph or a 16:9 picture, a title and a detail cut to a line each, and a trail (a key, a word and a key, or a count), or a pill (a dot, the title, the trail); `edge_value(title, value)` is a pill for what a control is at, for a key pressed over a game: the value in the tone, `.level(0 to 1)` on its line in place of the time (a switch's full or empty), `.sweep()` for something done, `Neutral` hollow for off; it never waits (the oldest leaves for it), and pushed again it stays in place, even from leaving: its dot flashes, its value rolls the way its level went, or changes at once when pushed faster than it rolls; fixed heights in every style; the tone is a `Role` with its stock glyph or a `tint`; a bar drains its time at full motion; `.action(label, on_press)` adds a text button after the trail that runs the handler and sends the toast out, `.closable()` a close glyph that does the same without it, and such a toast takes the pointer over its card alone and waits while it is there. `EdgeToasts` is no window host but a view its caller draws in a box it keeps (`EDGE_AREA`, three cards), on the `Left` or right: the newest on top, three shown and the rest waiting, a key replaced in place with its time anew, a time running only while shown, on deadlines whether drawn or not; a retired picture leaves every window on expiry even if the rail is no longer mounted; `edge_stack` and `edge_card` draw samples at rest), `tip` (a tooltip, see Tooltips). A select's list is as
wide as its trigger, left-aligned under it, unless `.width` says; the trigger's width is the last frame's, and a change
repaints the view. The radio-like trio shares
its keys (`roving::pick_keys`) and keys an item's focus by its label, so a reorder keeps it. A text or number field's
`InputState` is its view's, as the model says; `number_input` is `gpui-base`'s stepper in the kit's look, its step,
range and mask the state's.

## Stage

The browser shares the ground painter and its in-memory textures. File media is native only: a browser image or video stage paints the base, `opening()` is false and there is no `Picked` event. Neither file reads nor decoder threads are part of that build.

- `plain`, `clean`, `noisy`, `grid`: painted from tokens, static. The base and blobs are one coarse picture, made
  on the CPU once per look and size (the shadow shader's math), a texel beyond each edge; the dots or lines are
  quads in one layer, ordered at once.
- The stage is a view of its own (`Stage`), following the theme. A new file is read off the UI thread and the old
  one stays until it is; a new blur or a window grown past the texture waits 120 ms to settle, then reads the file
  again: the decoded file is not kept (memory over CPU). `opening` says a new file is on its way, until its `Picked`:
  an app may hold its window back until then, as the bare ground shows meanwhile.
- `image`: scaled to cover the window at a texel of a quarter of the blur, blurred once into one texture under a
  dim of the page color, never a live backdrop; transparency shows black.
- `artwork`: a native host replaces the selection with `Stage::set_artwork`. Only an active stage calls the loader.
  The same picture pipeline uses independent `art_blur` and `art_dim` under a left and bottom fade. The file path
  belongs to `image` or `video` alone. The old picture and its accent stay until the new selection shows or fails.
  A missing selection shows the base. `Stage::retry_artwork` retries a failed load when the host reopens that selection.
- `accent: auto`: a 64 px thumbnail (a video's first frame), OKLCH hues binned and weighted by chroma, the peak with
  its neighbors. The stage emits it with its source; the theme takes it only while that source is on the stage,
  and keeps it for the session only.
- `video`: the kit opens the file, paces and places the frames and dims them. Its decoders are the `video`
  feature's, each on a thread of its own, three frames ahead, looping: AVFoundation's reader into full-range 4:2:0
  IOSurfaces on macOS; Media Foundation onto the window's D3D11 device, by the GPU's video engine when it can, into a
  pool of NV12 textures on Windows (a frame's goes back once a newer one is drawn: a scene holds the newest alone).
  Without the feature a video stage shows its base. The thumbnail converts its colors as each platform's surface shader
  does. A device lost while playing is not followed: the file opens again on its next change. Paced only while the
  window is shown. Until the first frame, or if it cannot play, the base;
  a file that fails midway stops on its last frame; a still poster comes with motion. A loop restarts where the last
  video frame ends, never a longer audio track's end. Not applied yet, as `paint_surface` takes neither: a track's
  rotation and its pixel aspect; Windows draws every clip as limited-range BT.709 (the shader's one encoding).
  The knob `fps` caps the frames drawn (30), on a
  grid so a cap at the video's own rate drops none; a frame over the cap is decoded, not drawn.
- `snow`: a night sky with a faint aurora and falling flakes, drawn by the fork's effect shader in one pass, with no
  texture. While it is on, panels, callouts, dialog cards and solid buttons carry snow on their top edge
  (`Styled::snow`), its shape kept by the element's id. It moves at up to 75 fps with no view drawn again, only in the active
  window at full motion; `effects::hold` stops every procedural layer. `Stage::fixed_mode` keeps it dark without
  overwriting `mode`. A renderer with no effects shows the page's color.
- `effects/` paints each effect behind the page, on faces by surface role, and over the page. The host places
  `effects::foreground` last, giving it both bar heights and whether to keep the reading area clear.
- `decor` is independent of the stage: `none` by default, `new-year` for a garland above the page. The host can dress
  its own title from the same token. The `winter` preset combines both with gold and no blur. Hosts decide when to
  offer presets; `look::switch` displays a stored patch without reporting an edit.
- `animated`: blobs drift, paced at 30 fps; still when motion is off.

GPUI lays out and paints the whole window each frame. A moving stage is a view of its own, a sibling of the cached
foreground under a cheap root, never inside it: a dirty view dirties its ancestors, and a cached view replays its
last paint only while none of its own is dirty. The cache saves CPU, not GPU: glass over a moving stage still blurs
every frame: over video a translucent face blurs each of its frames (Measured). The kit allows it; the app picks
`flat` or a lower cap if it costs too much.

## Tours

Many tours, written as data: a help section of use cases ("hotkeys don't work") that the user runs in the app, and
onboarding. A tour highlights a target (the window dimmed, a rounded feathered hole, a tip) and may wait for the user.

```rust
pub static STAGE_IMAGE: Tour = Tour {
    id: "stage-image",
    start: route::LIBRARY,
    look: Look::NONE,
    steps: &[
        Step::press("open", anchor::TWEAKS).skip_if(fact::TWEAKS_OPEN),
        Step::press("stage", anchor::STAGE).side(Side::Left),
        Step::press("image", anchor::STAGE.item(option(Stage::Image))).side(Side::Left),
        Step::press("file", anchor::MEDIA).side(Side::Left),
        Step::wait("pick", signal::MEDIA),
        Step::show("dim", anchor::DIM).side(Side::Left),
    ],
};
```

- Steps: `show` (read; Next or Enter), `press` (the user activates the target; the rest of the window is blocked),
  `wait(signal)` (the user acts elsewhere and the app reports it; no dim, a banner with End tour). `.skip_if(fact)` skips
  a step whose state is already there; `.at(route)` navigates first (onboarding shows; a step without it expects the
  user there); `.side` places the tip. No branching: a variant is another tour. A press step has End tour only; `.next()`
  adds Next, which presses the target for the user (Enter on it, as the user's own press) and goes on, so the later steps'
  targets are there. A step whose target is not on screen has Skip step. Every blocking step has End tour.
- Look: `Look` has `ring` (an outline around the target) and `pad` (the hole's margin, in density units), each optional,
  `Look::NONE.ring(false).pad(3.)`: a tour's `look:`, or a step's `.look(..)`.
  A step's wins over its tour's, which wins over the theme's: the ring's default is `Character::tour_ring`
  (both styles on), the pad's `PAD`. A tip's nose follows the theme's `nose` knob alone. The gap to the target is the
  nose's height, or a small one without a nose, and the ring's width if there is a ring; there is no gap of its own: a
  wider `pad` moves the tip out with the hole.
- Names: `Anchor` (with an optional item key: a row, an option), `Signal`, `Fact`, `Route` are kit newtypes; the app
  declares consts, so a typo does not compile, and a tour stays data (plugins, updates without a release, later).
- Kit: anchors, the data, the runner (dim, hole, tip, input and focus), `signal`, `exit` (the app took the user where
  the tour cannot follow), `is_running` (the app's shortcuts stay shut), events `Finished`, `Exited`. App: the
  consts, one bridge (`Guide`: `holds(fact)`, `go(route)`, the texts of steps and of the runner's buttons), signals
  sent where the user's action lands (a chosen file, the same one too), the catalog, the help screen, finished tours stored. Texts by convention:
  `tour-{id}-title`, `tour-{id}-{step}`, `tour-{id}-keywords`; a test checks every step has an English text.
- Runner: one per window, mounted by the app's root over everything (`Tours::layer`, cached: no tour costs nothing). While a tour runs no view is reused (a fork flag
  beside assistive tech's), so every drawn frame publishes its anchors.
- Anchor: a wrapper around any element. At prepaint it publishes its bounds and the focus handles in it (a fork
  hook; the keys enter at its tab stop, a list's current row), only when it is the current target, and asks once per step to be scrolled into view (`request_autoscroll`).
  A missing target waits; after about 2 s the tip centers with Skip step and Exit; never a silent skip.
- Geometry: the runner renders before its anchors prepaint, so it draws with the bounds of the frame before; an anchor
  that moved asks for one more frame.
- Press: the kit's activation (`Press::on_activate`, and a select opened by its keys) tells the runner after its
  handler, if the focus was in the target before it (a pointer press and assistive tech's Click focus it; a pick moves
  it on), so the step advances after the press did its work.
- Spotlight: one primitive over the window, cut by the target's rounded box, its edge feathered (`Shadow::outside` as
  the edge's width), and an accent ring. Input: four occluding rects around the
  target (not its margin, a neighbor's edge) on a press, one over all on a show; no `on_mouse_down_out` runs (`hold_outside`), so a pop under them stays
  open. The tip is `anchored().attach`, its side preferred, flipped to fit; Next (Done), Back after a show, End tour;
  Skip step on a press or a lost target.
- Keys while a step blocks: focus on the target (press) or the tip (show); Tab cycles them; Escape exits; any other
  key that moves the focus elsewhere (an arrow in a list) gives it back; the app's shortcuts are blocked; through a
  keystroke interceptor, the runner not being on the target's dispatch path. A control outside the target and the
  tip does nothing, as assistive tech reaches what the walls hide. A wait's End tour is a tab stop. The focus returns when the tour ends, to where its route left it, unless the app's `exit` comes after the app moved it out of the tour.
- Help: tours by topic, search over the localized title and keywords, finished ones marked; a tour starts by
  `go(start)`.

## gpui-base

Under gpui-kit (`gpui_kit::base`) is a Base UI port: unstyled components that own interaction, focus, state and
accessibility while the app owns the look. Check it before building a control. Used: `NumberInput`, `TooltipOverlay`,
`Positioner` and `PopoverState`, gpui-component's text fields, and, as the primitive under the kit's own function, `Checkbox` and `Switch`
(role, name, the keyed focus handle and its tab stop, state styles, disabled; the kit adds the look through `.styles`
with its tokens, the ring (`control::ring`), and the press on the primitive: its `on_change` is not used, the kit's
press has no value). Each is moved behind its function, so no caller changes: `switch` returns a builder, `Switch`, as
`checkbox` does, with `.on_press` and `.disabled`. A look-only one (no press) is no stop and a click does not focus it:
the primitive tracks focus whenever it is enabled, and `control::gate` stops the click's focus. Equivalents of what the kit wrote itself, kept for now because the kit's
`control` (a ring on keyboard focus only, the tour's press hook, `Press`) and its roving keys are not theirs (their
tabs and toggle group have no arrow keys): `Radio`, `Toggle`, `Tabs`,
`Slider` (ranges, a log scale, touch), `Select`, `Collapsible` (a show or hide only), `Progress`. Not built yet, to
build on it rather than from scratch: `Dialog`, `AlertDialog`, `Sheet`, `Toast`,
`HoverCard`, `Accordion`, `Toolbar`, `Tree`, `Table`, `Pagination`, `Avatar`, `Calendar`, `Combobox`, `ColorPicker`, a
focus trap, `VirtualList`. Motion is there too: `Transition`, `spring`, `Presence` (enter and exit), `MotionReveal`,
`Sequence`, `Stagger`, `Keyframes`, `Easing`, and the operating system's reduced-motion setting read into
`App::reduce_motion`, which every one of them honors. The kit's Motion is a policy over these (durations, easings,
the user's bound), not an engine. What to reuse, and how the layers meet, is a rule: `.claude/rules/tweak-ui.md`.

## Tooltips

`element.tip(tip("Save").side(Side::Top).delay(..))` (`WithTip`, last in the chain; `.tipped()` says the control's own name; `tipped(key, element, tip)` for
what has no id). The timing and the placement are gpui-base's `TooltipOverlay` and `Positioner`: a delay before a tip
shows (500 ms), a grace period (300 ms) in which the next shows at once, the preferred side flipped to the opposite one
and shifted into the window when it does not fit. A side is a preference, never a promise. `.body(..)` shows content in
place of the text (a preview of what a press opens), made only as it is drawn; nothing in it takes the pointer, and the
text stays its name. The kit adds three things:

- The look: `pop_toward`'s body (the pop's material, and its nose when the theme has noses), the tag text role, a
  maximum width, `Role::Tooltip`. The nose follows a flip or a shift: it is cut at paint from the body's and the
  target's bounds, and its tip stands 2 px off the target. The overlay's positioner has no gap, so the view pads the
  placement's axis by the nose's height and that on both sides; a tip flips one gap sooner than it must.
- The trigger: `Tipped` draws its element as it is (its style and handlers forwarded), with no node of its own, and puts a hitbox over it. It listens to the
  window's mouse itself: an element has one `on_hover`, and a control's own is the control's. Only the trigger the tip is
  for lets it go, since a pointer's leave from one arrives after its enter into the next.
- The host: `TipLayer`, made once per window and drawn once at its root; a tip with no layer does nothing. A press or a
  scroll on the trigger hides the tip, a trigger no longer drawn or moved takes its tip with it, a delayed show for a
  trigger that has gone shows nothing.

`pinned(trigger, Option<Tip>)` shows a tip for as long as its owner gives one, not by hover and with no layer: what a
control says in a state of its own (the keys that end a capture). The same face, centered on the tip's side through
`place::beside`, flipped and shifted to fit, following the trigger as it moves. A `Clipped` (a keycap inside a button)
takes one as `.pinned(Option<Tip>)`.

A text cut with an ellipsis tells its whole in a tip, only while it is cut: `clipped(id, role, content)` (a `Styled`
element, one line, `truncate`) holds its `StyledText`'s `TextLayout` and the tip asks it when the pointer enters:
the layout's text, which GPUI's own truncation has made, is not the whole. No GPUI change and no measuring of our own
(a second shaping would miss tracking and fallbacks); a cut that comes after the pointer is in shows at its next enter.
`keycap`, a `Dropdown`'s options and a context menu's commands are `clipped`.

The same positioner places the other popups over an element (see Popovers); the tour's tip keeps its own flip logic. Limits: a tip's text or side changed while it is hovered shows when it is next entered; a tipped control inside a
deferred popup that moves, or under one that opens beneath a still pointer, loses its tip a frame or an event late. Not
yet: a tip on keyboard focus, and a transition (the overlay hands a renderer the enter and
the switch, which Motion will use).

## Popovers

`popover(name, trigger, |handle, window, cx| content)` (`Popover`; `.side(..)`, `.align(..)`, `.width(..)`, `.tight()` for the pad of a menu
when the content is a list whose rows set their own inset): a pop beside
its trigger that holds controls, over the page and not modal. The trigger is a control the caller made, with an id, which
keys the popover: a press on it opens and closes it; `handle.close(..)` closes it from the content, which is built each
frame it is shown. The focus goes into the content on open and back to where it was on close.

- Behavior is gpui-base's `PopoverState`: whether it is open, the focus's way in and out, the dismissal. Its `Popover`
  and `Popup` are not used: `Popup` places by a corner and does not flip, and brings the Enter and Space contexts of a
  trigger that the kit's `control` already answers.
- Placement is `widgets/place.rs`, shared with the dropdown's list: `Positioner::side`, the preferred side flipped to the
  opposite one and shifted into the window (8 px from its edge), deferred over the page and occluding what it covers. The
  gap is the nose's height and 2 px of air, as a tooltip's (`pop_beside`). A popup is placed by where its trigger was
  drawn a frame ago, so a trigger that moves is followed a frame late; a trigger first seen repaints once, for a popup
  that is open at once.
- Dismissal: Escape is the kit's `Dismiss`, on the trigger, which holds the content in the dispatch tree, so the
  innermost open pop around the focus closes first (a list open in a popover before the popover). A press on neither the
  trigger nor the content closes it, and so does the trigger scrolled out of sight. Tab goes on through the page: it is
  no trap.
- Motion: the theme's `popup` (see Popups in Motion).
- One taller than the window scrolls, its pad with it.
- The dropdown's list is placed by the same function: below its trigger, above it where it does not fit below.
- `.open(bool)` and `.on_open_change(..)`: its owner may say whether it is open, from anywhere; a press on the trigger,
  Escape, a press outside and `handle.close` only ask, and an owner that does not follow what is asked keeps it as it was.
  The focus goes into it as it opens, also when the owner opens it.
- Limits: no tour anchor; the focus leaving it does not close it; a hover card is not one.

## Noses

A popover's connector to its target. On the web a flat face can have one (a rotated square), a translucent or glass
face cannot: the border, the blur's edge and the shadow keep the old outline, and the seam shows. Here the fill, the
border, the backdrop (blur, bend, rim) and the shadow's clip take one outline from one SDF, so the nose goes in it.

- Shape: a sharp wedge, 5 units wide and 2.5 high. Rounded glass alone has a soft one, whose bevel would fold at a sharp
  tip: 7 wide, a tip of 1.5 melted into the box by a smooth minimum (a bend of 1.25).
- A pop aligned to the start or end of a trigger smaller than a corner and half a nose reaches past it (`place::nosed`),
  so that the nose stands on the trigger's middle, not beside it.
- `popover(..).bare()` has none: for one that comes out of what is gone by then, as a menu's item.
- `pop_toward(target, cx)` is a `pop` with the nose and the gap to leave: the side that faces the target, its axis on the middle of what the
  target shares with that edge, clamped inside the corners; none where the target is beside no side, such as a lost
  tour tip. The nose lies outside the layout box: a consumer leaves that gap between the pop and its target.
- The `nose` knob turns them off for every pop at once; a pop then leaves a small gap instead (`pop_toward` returns
  both). No tour or step overrides the user's off.
- On glass the nose's bevel is the box's, extended flat into the nose (a bevel wider than the nose would fold along
  its axis: a dark diamond under it), and the rim's light, which comes from the top left, is mirrored over its two
  slopes: the one turned away would have no edge.
- The tour's tip uses it. The shadow itself stays the box's (at 12 px of blur a nose's own shadow is not seen); its
  clip follows the nose, or the shadow shows through a translucent nose.
- Not done: the dropdown's list (a menu needs none).

## Motion

Controls are what moves: hover, press and focus fade; a switch's thumb and a segmented pick slide; a check draws; a
chevron turns; dialogs, popovers, toasts and the tour enter and leave.

- One policy, made in the app's adapter: the OS's reduce-motion and the user's choice, the stricter wins. It feeds
  GPUI's `set_reduce_motion` and every scheduler of ours (controls, stage, video).
- Durations and curves are tokens, scaled by the policy; `none` snaps.
- A control keeps its transitions (`from`, `to`, start) under its own id, made once. GPUI's `.hover(style)` switches
  at once, so an animated control tracks hover itself (`on_hover`). A pick that runs from
  one option to another is a `Mark` (see In use).
- While any transition runs, its owning view asks for one frame for all of them; a settled control asks for none. In a
  frame that is drawn anyway, a settled transition still looks its state up and allocates for it (about 5 allocations a
  call, measured over 20 rows), except at `none`, where `motion` skips the engine and keeps no state: a level that snaps
  everything is not asked. The price: with no state kept, an overlay open while the level is changed from `none` to a
  moving one fades in once more, as a new one does.
- Enter and exit: GPUI's `with_animation`, and a presence wrapper that keeps an element mounted until its exit ends.
- Theme changes snap. A circular reveal, as the web's, needs the old frame as a texture: a fork change, later.

Done (`ui/src/motion.rs`, the kit's policy; the engine is gpui-base's `transition`, `Presence`, `MotionReveal`):

- `motion` knob: `none` snaps everything, `reduced` keeps fades and snaps what travels (as the system's reduce-motion
  does), `full` moves all. The system's setting is gpui-base's, read into `App::reduce_motion`; the stricter wins.
- The wheel glides in every scroll area of the window at full motion: the theme puts it in force as it is set, an app
  gives only the user's strength (`motion::set_glide`, zero for none). A column with a bar is `scroll_area`:
  gpui-component's `overflow_*_scrollbar` takes the wheel itself, so clippy refuses it. A multi-line field scrolls by
  gpui-base's own handler and does not glide.
- The middle button scrolls as in a browser, at every level of motion (`bind_keys` turns it on): after a click until the
  next press, key or turn of the wheel, on a drag until its release. The curve is Chromium's: nothing within 15 px of the
  press, then the distance to the power of 2.2. The cursor alone shows it: a ring with a chevron each way at rest, then
  one chevron the way it goes, both around a dot.
- `fade` / `slide` (toward a state, keyed under the element), `fade_in` / `slide_in` (from the first frame): the one way
  a control animates. A fade is 120 ms ease-out, a move 180 ms ease-in-out. `mix` blends two colors through RGB.
- The mark on the one picked of a row is one primitive, `widgets/mark`: a segment's fill, a tab's line (a boxed one's
  wash, a rail's), a radio's dot, both switches. It runs from the item it was on to the one picked now as a drop would:
  the edge in front in 190 ms, the one behind in 340 ms and a little too far; an item takes its ink as far as it is
  covered. Its edges are counted in items, not pixels, and set on the boxes of the frame it is drawn in, so a resize or a
  scroll moves it at once. Plain quads, so every renderer draws it. Below full motion, from none picked, and when the
  number of items changes, it is just there.
- In use: a soft switch's track fills behind its thumb; a collapsible's body (and a callout's) grows and shrinks
  in a clip of the height it had the frame before, only while it moves, and is out of the tree once closed
  (gpui-base's `MotionReveal` measures itself in its own prepaint: a body starting to close was zero tall for a frame);
  a tooltip fades in, and one that takes over within the grace period glides in from where the last one stood (the
  placed origin, flips and clamps included, kept by `Glide`); dialogs enter and stack (see Dialogs); an edge toast comes in from its edge slowing to a stop and leaves
  speeding up, quicker (`motion::arrive`), its stripe growing down as it lands, the others sliding to their places.
- Pages that take one another's place turn by one primitive, `widgets/pages`: the new one comes from the side it stands on
  among them, the old one goes off the other, by now only a picture of what it painted last (the fork's
  `Window::picture`): it keeps no data, runs no layout and takes no input. By a page's whole length in 380 ms, with no
  fade, as two on one strip; by a step (`.by(..)`) in 240 ms, one gone before the other is all there, for what is
  leafed through. A page asked for in the first half of the way takes the place of the one coming, so a held key does
  not start it over. Below full motion it is just there.
- Popups (menus, a branch's list, dropdowns, popovers) come and go by one primitive, `widgets/entrance`: a popup says that
  it is open and what it comes out of, and never which effect it takes. The theme's `popup` names it: `fade`; `rise` (6 px
  out of the trigger, the gap shrinking); `pour` (the default: the trigger swells into a drop that becomes the popup,
  400 ms, 280 ms back, drawn by the fork's `paint_morph`). Below full motion all of them fade; `pour` rises where the
  renderer cannot draw it. A new effect is a variant of `Popup` and a file in that folder, its timing and shape in it.
- A branch's list opened while another is there takes it over (`entrance/swap`), as a tip does: one box runs from where it
  stood to its own row and size, the edges that go outward in 170 ms, the others in 260 ms, the old rows fading out of it
  and the new ones in. Below full motion it is just there.
- A popup on its way back is only a picture: no hitbox, no tab stop, no listener, and the page under it has the pointer
  at once. It goes back by the effect it came by, whatever the theme says by then. One
  made in a popover goes back with it. What is drawn is the popup's last picture (`Window::picture`), so an owner may drop
  its content as it closes.
- A dialog takes `pour` alone, out of the control clicked, by a press or a key on it (`Window::clicked_on`): too far off for a neck,
  the drop breaks off, flies and spreads out. Opened by a shortcut, by code or after a wait, the drop wells up in the middle of
  the card and spreads there, 300 ms, 220 ms back.
- A popup that comes to lie over its trigger grows out of the whole of it: no neck, nothing of the trigger left in it.
- The drop wears the popup's own edge from the start: the outline keeps its width whatever the shape, and the shadow and
  the snow on top grow as its side straightens. So nothing appears at the end.
- A pane that a button shows and hides goes into that button (`widgets::genie`), as a window into its dock: its sides bend to
  the button's, then it slides in, 360 ms, 440 ms back out. The same pass as a pour draws it, by another shape
  (`Morph::funnel`). Going back it is its last picture, so its owner may let go of what it showed at once. One open when first
  drawn does not come out of it; below full motion it fades.
- Tips and toasts are not popups of this kind: a tip comes too often for a show, a toast comes out of nothing.
- Not yet: hover, press and focus fades (a control's `.hover(..)` switches at once), a chevron's turn, a tooltip's exit, toasts and the tour. A loop (`motion::cycle`, over gpui-base's `Timing` with infinite iterations) runs in
  full motion only: an indeterminate `progress` crosses its track to and fro, and rests in the middle otherwise.

## Dialogs

The stack is the kit's; the input of the top dialog is gpui-base's. gpui-base has no stack manager (its `Root` knows
plugin layers, not dialogs), and its `Dialog` has no motion: it is a modal host with Escape, a press on its backdrop,
callbacks, a focus trap and its role, one per window as far as input goes.

- `Dialogs`: made once where the window is composed, mounted once at its root, and passed to whoever opens one (no
  lookup by window: a second host cannot take over). It is a `ModalLayer`: `open(spec)` and `close(id)` are commands,
  not state read at render; the app owns its intent as a menu's owner does, and the host sequences the commands, so two
  opens in one frame are ordered as called. A spec is a name, a kind (dialog, alert) and a builder `Fn(&Handle, ..)` of
  the card, rebuilt each frame; its `Handle` closes it. An entry has its opener's focus handle, its own focus handle and
  a phase: open, or closing until its exit ends.
- Only the top open entry is a `base::Dialog`. Covered and closing ones are inert cards painted under it (an exiting
  card must not keep a viewport host or a trap). A card's element state does not survive being covered; entity state
  does. The only hidden hook of gpui-base in use is `active_focus_trap` (in the Tab step of `navigable`): a pin-specific
  dependency, as are the dialog's priority (10) and its backdrop press. Check the trap, dismissal and stacking
  order before updating gpui-kit. Escape is the kit's `Dismiss` on the card, which holds the focus, so a menu open in
  it gets Escape first; gpui-base's own key context (Escape, Enter) is off.
- Smooth by construction. The web's stack was slow because every card's width and height animated, so layout ran each
  frame. A card's size is its own and never animates; the stack moves what is painted: a lift (an inset,
  `relative().top`, which moves the box without resizing it, so its text does not wrap again) and an opacity (the
  fork's backdrop honors it: glass fades whole). GPUI has no subtree scale (a matrix is for sprites), so the deck is a
  lift and a fade. GPUI lays the whole tree out each frame without animating its size. Motion is gpui-base's: the host gives each card a
  target depth and a presence, `motion` samples them (`slide_to`, `fade_to`, `present`), the engine asks for frames
  while any runs and none once all settled. No idle frame request. The page is not read by the host: a page that is
  `cached()` is not redrawn by a dialog's frames. To measure, in release: renders, layout requests and frame times, one
  card against three, flat against glass, entering against idle.
- Levels: `full` lifts a covered card 12 px and fades it to 0.6 for each one above, a card deeper than two behind is not
  painted; `reduced` fades it out with no lift; `none` snaps. An enter is a fade and a short rise, `reduced` keeps the
  fade.
- One scrim, the host's: a presence of "any open entry", under every card; a press on it is the top dialog's backdrop
  press (a transparent base backdrop), so only the top is dismissed.
- Focus: the first dialog opened over the page records what had the focus and moves it into the card; when the top
  closes the focus goes to the card under it (not to a control in it: what a covered card drew is not kept), and when
  none is open back to what the page had. Tab and Shift-Tab are cycled inside the top card by the kit's handler,
  through `active_focus_trap`. Escape is the kit's `Dismiss` on an ancestor of the top dialog. The scrim is the host's,
  a visual only; the cards that are covered or leaving are under a transparent occluder that takes their hover and
  press, and the top dialog's backdrop, over it, takes the press for the dialog to close on.
- Look: the card is a `pop` (the material of menus) with a title, a description, a body and actions at the end; its
  width is its own up to a maximum and the window less a margin. An alert has the role `AlertDialog` and no press on the
  scrim closes it. `.headed()` is the other look: the title in a bar over a rule and the body flush under it, which
  pads and scrolls itself (tabs, lists); it has no description or actions. `.close_label` names the cross in the app's
  language. `Dialog::at_top()` hangs the card from a line 24 units down instead of centering it (a card that changes
  height, like tabs, then grows downward and does not jump); the covered cards under it keep the same line.
- `modal(id, name, open, content)` is for a view its owner keeps and draws itself, a map or a viewer: the page dimmed, the
  view over it `.inset` from the window's edges, in and back as a dialog (`.out_of` what was clicked). It lies under every
  dialog, and is no part of their stack: its focus and Escape are the owner's, a press beside it asks through `.on_close`.
  It is drawn closed too, for its way back, and `.on_gone` tells when what only its content needs can go.
- Done: `Dialogs` (`open`, `any_open`, `refocus`, `DialogHandle::close` and `is_open`, `Dialogs::of`), `dialog(name,
  build)` with `.alert()`, `.persistent()` (neither Escape nor the scrim closes it: what must be answered), `.ignore_scrim()` (a form: the
  scrim leaves it open, Escape and × close it) and
  `.on_close` (deferred, after any close), `dialog_card()` (title, description, body, actions, `.headed()`), the story
  Overlay / Dialog; tests: Tab stays in the top card, Escape and the scrim reach the top only, a press in the card is
  not the scrim's, a closing card is drawn until its exit ends, none snaps, a headed card stays in the window.
- What a card draws survives its close: the host draws a closing card until its exit ends, calling `build` each frame,
  so an owner keeps the state `build` reads until its next open.
- Stacking: a `deferred` draw's priority is its place among the draws nested in the same layer (a fork change; a
  stacking context, as the web's): a `Dropdown` (1) in a dialog (10) is over the dialog and under the next layer, a
  page's is under the tour. The order is page, kit overlays (1), dialogs (10 up), gpui-base's popups (100), the tour
  (150), gpui-base's tooltips (200).
- Limits: an alert's node has no name (gpui-base's `AlertDialog` takes none), its card
  is what has the focus, not its primary action (`on_confirm` is Enter while the card itself has it); the page's focus is restored without
  asking whether it is still drawn; a card's builder is given its own element namespace, but not a say in the handles; covered cards stay in the accessibility tree; frame times on the
  GPU are not measured yet (the page is not cached in the gallery, so its own render runs each frame).
- Not now: scale, a sheet and a toast on the same host, a declarative `open` in a tree (a render cannot order the
  stack).

## GPUI fork

D3D11 and wgpu draw popover noses, outer shadows and transformed images. Only D3D11 draws the backdrop filter
(blur, saturation and a liquid edge). See `vendor/README.md` for renderer limits.

`letter_spacing` and `text_transform` (uppercase) apply once per line layout cache miss. They are exact on a label,
approximate across a ligature, a wrap or a reordered script. `focus_outline` draws the keyboard ring above the control.
The tab order is sorted on demand. Truncated text keeps its measurement. Cached views track the entities they read
and replay only the last frame's ranges, including inside a redrawn parent. Assistive technology disables replay.
Tours use `paint_spotlight`, `cache_views`, `capture_focus` and `hold_outside`. Deferred draws sort by the path of
priorities from the outermost layer in. Prepaint follows paint order so hitboxes stack as drawn.
`App::set_smooth_wheel` opts into a bounded cubic glide for wheel lines in scroll containers and lists. The duration
sets its initial speed; zero, reduced motion and precise touchpad deltas scroll immediately. `ScrollHandle::adjust_for_reflow`
keeps the remaining distance while measured rows settle.
`Window::paint_ordered_sprites` paints overlapping images back to front at native resolution. Long runs on one
atlas texture share a layer. On frequent texture switches, the scene can still merge disjoint draws.
For fixed points, a view keeps a `SpriteBuffer` and fills equal-size image slots as needed. `Window::paint_sprite_buffer`
projects it with a `SpriteCamera` on D3D11, keeping images upright. A false return leaves the scene untouched:
use `paint_ordered_sprites` instead. `SpriteBuffer::set_visible` stages one instance's visibility by its index in the
full stream. Invalidate the view to upload the packed mask without replacing the points. Replay uses the last upload.
Dropping the buffer and its last painted frame releases the GPU copy.
D3D11 enables multithread protection when it hands an app the device, including in a frame callback.
`Window::mirror_regions` copies device-pixel crops to separate legacy shared textures in order. An empty list copies
the whole frame. The renderer submits all copies with one flush, then calls back with the handles or an empty slice
on failure. A flush neither confirms GPU completion nor orders another device's reads: before a copy there, wait for
`MirrorFrame::ready` on the GPU, or it may take the frame before. A window under its own app cloak skips Present. Stop the
mirror before revealing the window or refresh on reveal: idle mirrors do not watch the cloak every vsync.
`Window::d3d11_output`, `mirror_regions` and `mirror_frames` replace each other. `D3D11Output::Copy` offers the rendered image before
Present. `Offscreen` offers a draw instead of a copy and Present, only while the app cloaks its window. On reveal,
the window presents the latest scene even if idle. Each callback gets the current device, extent and one write into an app-owned BGRA8
texture. Skipping that write leaves every client texture alone. The callback must not reenter GPUI or wait for the
GPU. The app owns completion and requests a refresh to retry a skipped frame.
`D3D11Frame::write_region` takes one device-pixel rectangle covering all changes since that texture's last write.
The complete scene still supplies geometry. A scissor limits rasterization and `ClearView` clears the same area.
Depth is disposable and can be cleared in full. Copy mode, missing support, invalid rectangles, backdrops, morphs,
effects, animated sprites, video and retained sprites use a full write. Start all destinations afresh after a repack,
clear colour change or transition to or from content whose damage is unknown.
On the web a second touch cancels the first gesture. `on_pinch` receives the live centroid, relative scale and
clockwise rotation in radians (`PinchEvent::rotation` on wasm32 only). The remaining finger can pan, not tap or fling.
The browser uses the recognizer's `DispatchEventResult::touch_tap` to decide when it may show the keyboard.
`Window::on_axis_drag` waits for direction before taking a drag. Perpendicular motion scrolls the parent.
The initial offer lets a control remember what was touched. A tap ends the reservation without a mouse click or a request for the keyboard.
If the browser exposes no clipboard API, reads report unavailable and writes do nothing. Permission denial is not a page error.
On Windows an app can cloak a window and still request frames for `mirror_frames` or before showing it.
Nested message loops defer app callbacks until drawing finishes. Recovery keeps its own D3D11 snapshot.

`vendor/README.md` lists fork changes and the `git subtree pull` command for upgrades.

## Gallery

`gallery/` (`tweak-gallery`) is the kit's storybook, built only on `tweak-ui`'s public surface and self-contained (its
own fonts for the `hud` preset, gpui-kit's stock icons, the kit's `video` feature): a tree of stories at the left,
the open story on a canvas, the knobs docked at the right, the kit's `Stage` behind all of it. It names no app.

- A story is a small view with its own state, made once by `fn(&mut Window, &mut App) -> AnyView` from the registry
  (`stories::STORIES`) and kept while another is open. One file per control, in the kit's folders (`stories/form/`,
  `menu/`, `nav/`); its sections are named as Storybook's: Playground, Variants, States. Only kit controls: a missing
  one (an alert, a menu's items) is a gap in the kit, not a div in a story. Every new control gets its story here, with a
  sample of each look and builder option it takes; its glyphs come from gpui-kit's default bundle, as one outside it
  draws nothing.
- The Tour story shows the kit's tour runner over its own samples: a tour is data (steps over anchors), the gallery's
  `Guide` says what holds and what to say, a route opens the story. The tours of an app stay the app's.
- The dock is the app's: it reads and writes the look through `look`; the clipboard and the file picker are its own.
  The stage is global, so no story shows two stages: one stage, one look.
- `cargo run` opens the first story; `STORY=form/checkbox cargo run` opens that one; `TWEAK_TWEAKS=0` hides the dock;
  `TWEAK_TOUR=1` starts the Tour story's tour.

## Web kit

`web/ui` (`@tweak/ui`: Vue 3.5, reka-ui, Tailwind 4; source only, no build step; components `Tw*`, classes `tw-*`),
`web/theme` (`@tweak/theme`: the theme crate as WASM) and `web/gallery` (Storybook 10, the web's storybook: a story
file per component, a Playground of its options, then Variants and States that draw every prop and slot, made of kit
components only). Components follow the GPUI kit's look and behavior as web apps need them.

- **The contract is CSS custom properties.** `tweak_theme::css(&Theme)` is a flat `[name, value]` list; the kit reads
  the names and derives no palette color (no `oklch(from ...)`, no `color-mix` for a role): the color math lives in the
  theme crate only. Three deliveries of that one function:
  - a Rust host resolves the theme, including the automatic accent, and sets the properties on the root with `setProperty`;
  - a page without one runs `@tweak/theme` on a theme file's text (the desktop's format) and applies the list, live as
    its knobs change (the gallery's tweaks);
  - or writes the list once as a static `theme.css`.
- **Defaults.** The kit ships the `web` preset, dark (`:root`) and light (`[data-mode="light"]`), as
  `web/ui/src/theme.generated.css` so it renders before a theme arrives; `TWEAK_BLESS=1 cargo test -p tweak-theme css`
  writes it and a test holds it.
- **`@tweak/theme`** is committed built (`web/theme/dist/theme.wasm`, 171 KiB, 59 KiB in brotli): a git install builds
  no Rust. `loadTheme()` gives `(file) => [name, value][]`; the engine is `web/theme/src` over a bare ABI (`tw_alloc`,
  `tw_css`, `tw_free`), so no binding tool has to match a crate's version. `pnpm --dir web/theme build` writes it with
  the hash of the theme's sources, which a test holds; another holds the `web` preset through it to the defaults.
  No `wasm-opt`: `-Oz` takes 2 KiB off the brotli. The bulk is the file's serde, `core`'s formatting and the color
  math, which the native side shares.
- **Component CSS** is a `.css` beside the component in `@layer components`, imported by `styles.css`, never an SFC
  `<style>`: a bundler emits those before Tailwind's layer order, under `base`. Tests in `web/ui/tests` hold that and
  the contract (no copy, colors, layers, timings, text sizes or glyphs as literals).
- **Options** are one grammar. `tone` and `size` are the kit's `Tone` and `Size` (`options.ts`, the GPUI kit's `Role`
  and `Size`, listed as `TONES` and `SIZES`), never a component's own list. A `tone` may also be one of the theme's hues
  (`HUES`): an outline button wears it on its glyph, and on its face while pressed. A `tone` defaults to neutral, a control's
  size is its height (`--control-h-*`). `label` is a caption one sees, `title` a block's heading, `description` the line
  under either; a slot replaces the prop of its name, `icon` is a glyph (`TwIcon` alone takes `name`), `#leading`
  replaces the leading visual and `#actions` holds the buttons. A way to be drawn is `variant` on a button and `look`
  elsewhere, as in the GPUI kit. `persistent` is what must be answered: no swipe, scrim, Escape or close takes it away.
- **TwButton** fills a pressed toggle's glyphs. `solid` always fills the leading glyph; `:solid="false"` keeps its outline even when pressed.
- **TwTextarea** binds a string with `v-model`. The native textarea is its own `tw-field` frame, sized by `rows`
  and resizable vertically. `maxlength` and `required` stay native. `TwFormField` supplies the label, description
  and error; its `required` marks the label, not the control. The field owns the control ID when present.
- **TwDrawer** defaults to a modal bottom sheet. `side` also accepts `left` and `right`. With `modal=false` the
  background keeps focus and accepts input without dismissing the sheet. `modal="trap-focus"` keeps the scrim
  and focus trap when the host already makes its background inert. Swipe and Escape still close it unless
  `persistent`. Bottom `snapPoints` are positive heights in pixels or viewport fractions up to 1, controlled
  with `v-model:snapPoint`. Close with `open`, not a zero-height snap.
- **Attributes** reach what a caller means: `class` and `style` the visible root (a field's frame, a switch's row, a
  dialog's card, never a renderless reka root); the rest reka's root where there is one, so its options and events
  (`name`, `@value-commit`, `@open-auto-focus`) stay open, else the control; a name for assistive tech only is the
  `aria-label` attribute, on the element that takes the focus. The kit's defaults bind before them, so the caller's
  win. A component's CSS sits in `components`, so a caller's utility beats it; a utility the kit sets on the same
  element is beaten with Tailwind's `!` (`w-48!`), since one property's utilities sort by name. `attrs.test.ts` mounts
  each component in jsdom and holds where they land.
- **Words and glyphs** are the app's, set once: `setWords` (the GPUI kit's `set_words`: a close, a switch's cells, a
  number field's steppers, a field's reveal and clear; no English in the kit, a control's `<part>Label` wins, a part
  with no word is left out but a toast's close) and `setGlyphs` over `glyphs`, the stock glyphs by the GPUI kit's
  names (`x`, `chevronDown`, `eyeOff`), for an app on another icon set.
- **Density** is a closed scale on Tailwind's spacing names (`--spacing-u-*`): `p-u-4` is 4 `--unit`, on every spacing
  utility (`-mt-u-1`, `size-u-5`); a step off it draws nothing, and a test lists every one the kit names.
- **Fonts are names.** The kit ships no font files: `--font-ui` and `--font-mono` name the families, an app loads its
  own.
- **Names**, `<role>` is accent, neutral, success, warning, danger, info; `<face>` is panel, pop, bar:
  `--<role>-{base,hover,fg,ink,soft,soft-hover,edge}`; `--text-{1..4}`, `--stroke-{1..3}`, `--hover`, `--selected`,
  `--sunken`, `--thumb`, `--scrim`, `--series-{1..8}`, `--hue-{1..10}` with its `-soft` and `-edge`; `--<face>-{fill,stroke,shadow,backdrop}` (a shadow list or
  `none`; `blur(Npx) saturate(S)` or `none`), `--thumb-shadow`; `--stage-base`; `--unit`, `--body-size`,
  `--radius-{sm,md,lg,xl,full}`, `--control-h-{sm,md,lg,compact}`, `--control-text-{sm,md,lg}`;
  `--type-<role>-{size,weight,family,transform,tracking,leading}` for each text role; `--font-ui`, `--font-mono` (the
  fallbacks inside); `--color-scheme`; `--motion-policy`; `--pick` (`solid_pick`: `solid` or `soft`). Not exported:
  what only the GPU draws (refraction, rim, the nose SDF, the stage's media and fps) and the character's other
  structural flags, until a web component needs one.
- **Motion** is the kit's own (`motion.css`, mirroring `ui/src/motion.rs`: 120 ms fades, 180 ms slides); the root's
  `data-motion` (`none`, `reduced`, `full`) follows `--motion-policy` and the OS preference. `applyTheme` also sets
  `data-mode` and `data-pick`; a page on a static `theme.css` sets them itself.
- **Touch** is the kit's, not the theme's: a finger's size does not follow density. The `touch` variant is a coarse
  pointer or `data-touch` on the root (a page that knows it is on a phone); `--finger` is 44 px, `--touch` the same under
  it, 0 elsewhere. A control alone gets an unseen hit area (`touch-target`), a row grows (`touch-row`), controls side by side grow
  themselves (`max(.., var(--touch))`). A mouse sees no change. A button over a map or a picture is `touch`: 44 px on any
  pointer.
- **Taking it.** By path from a sibling checkout: `file:` to `web/ui` (a copy the consumer's lockfile owns, so one Vue
  whatever the kit's own install did; an edit to the kit needs a reinstall there). Not a workspace entry: both installs
  would write the kit's `node_modules`. By git: `github:tweak-for-me/tweak-ui#<commit>&path:/web/ui`. The kit names no
  app, so its classes, keyframes and symbols are `tw-*`; an app's copy and icons stay its own.
- **Checks.** `pnpm verify` in `web/`: types (`vue-tsc`), tests (`vitest`: the contract rules, the density scale, where
  attributes land, every option drawn in a story), `biome`.

## Kit layout

A virtual workspace; the gallery reaches the kit through its public surface, as an app does.

- `theme/`, `tweak-theme`: knobs, the file, presets, resolution. No GPUI. It also writes the web kit's CSS custom
  properties (`css`): one source for both.
- `ui/`, `tweak-ui`: GPUI. The adapter (tokens as a global, gpui-component's theme, fonts, the motion policy),
  primitives, components, stage, overlays (tour, dialog, menu, toast).
- `vendor/`: the GPUI fork, official GPUI as a subtree. gpui-kit pulls `gpui` from crates.io, so each app repeats the
  kit's `[patch.crates-io]` lines, its paths to this folder.
- `gallery/`, `tweak-gallery`: the stories, one per control, and the app that shows them (see Gallery); a screenshot
  per preset in the tests, later.
- `web/`: a pnpm workspace beside the Cargo one, with its own lockfile: `web/ui` (`@tweak/ui`), `web/theme`
  (`@tweak/theme`) and `web/gallery` (see Web kit).

Apps use a sibling checkout and repeat the kit's `[patch.crates-io]` entries.

## Decided

- The theme crate knows no GPUI and writes the web kit's CSS custom properties too.
- The web kit has no component parity with the GPUI kit: they share the theme (knobs, presets, tokens, color
  schemes); a component is ported where a web app needs it, looking and behaving as the GPUI one does.
- The default preset is `oled`; `hud` is the same frames in capitals and lime.

## Measured

Release, Apple M4, 1280x800 at 2x, 60 Hz, the whole window re-rendered every frame (the worst case: GPUI redraws
only on a change, but any change re-renders every view that is not `cached`). The stand was
a bench patch over the app mock (not in Git): n draws back to back on a warm core (the CPU of a frame alone; 60 fps
numbers run about 3x higher at low clocks), or the pointer moved between two controls instead of a refresh.

- The kit costs nothing measurable over hand-written GPUI: 300 buttons draw in 4.2-4.6 ms either way, and letter
  spacing and uppercase change nothing. About 13 us per button is GPUI's own; an empty window draws in 0.3 ms.
- The app mock: 3.6-4.1 ms of draw, about 4.7 ms of process CPU per frame, the same on every surface.
- GPU per frame (low clocks, so relative): an empty window 2.6 ms; the grid stage's blobs +2 ms; `subtle` +2.5 ms,
  `glass` +3 ms; an open pop's own frost +3 ms more.
- Footprint: an empty window 147 MB, of which 117 MB are the window's surfaces and GPU buffers; the app mock
  +13 MB; a backdrop's textures +20 MB.
- After the per-frame work, warm: 300 buttons 1.93 -> 1.13 ms; the app mock 1.18 -> 0.92 ms. A hover redraws
  its part: the title bar 0.16 ms, the library 0.25 ms, the pane 0.73 ms, the tweaks popup 0.40 ms; a frame with
  nothing dirty 0.14 ms.
- The stage: blobs from +2 ms of GPU to none measurable; dots from 0.43 to 0.08 ms of CPU, GPU unchanged. The
  picture costs a 1024 px atlas texture (4 MB) in a window with no image yet.
- Media stages (GPU at low clocks): an image stage +0.5-0.8 ms over the grid's (its dim is a second full-window
  layer); glass over it +3.3 ms a frame, `subtle` +2.4 ms. A 720p video at its own 30 fps under the app mock: 0.68 ms of draw a frame (its parts replay;
  0.31 ms over an empty screen), 9% of a core for the process, decoder included. Over it `subtle` or `glass` takes
  the GPU from 3 to about 7.4 ms a frame and the process from 10 to 14% of a core. The tweaks popup open: 3.6 ms of
  draw and 21% while it redrew with every frame, 1.5 ms and 16% as a part. Capped at 15 fps, glass takes 10% of a
  core, flat 8%: the decoder still reads every frame.
- The snow stage with the snow on the faces, 1280x800 at 60 fps in a release build: 6-7% of a core, 3.7% of an RTX 4060 at
  its idle clock. Glass over it takes 25%.
- Next by these: see Later.

## Later

Deferred on purpose: none changes how a control is written.

- Performance:
  - The Metal path intermediate texture (16 MB) made only when a path is drawn.
  - `Style` computed once per element and frame, not per phase (about 3% of a frame).
  - Shadows as `Arc<[BoxShadow]>` (GPUI fork, Next).
- Text fields (`input`, `text_field`, `textarea`, `number_input`) show a caret and no focus mark on their frame.
- A `text_field`'s side cells follow a height, minimum or maximum in px or rems; under another (`h_full`) they keep the
  style's medium one: layout cannot make a box as wide as it is tall and still grow with what it holds.
- A disabled text field's editor is still a tab stop and is not read as disabled: gpui-component's `Input` sets neither,
  and its focus handle is the state's. A side that is a control takes its own `.disabled(..)`.
- A tip shows on the pointer only, not on keyboard focus; its text is a hint, the control's name is its own.
- `progress` draws its own bar: gpui-base's `Progress` is a root with the accessibility only, so it has nothing to carry.
- Static text has no accessibility node (GPUI registers a node with an id and a role): a field's error and a callout's
  text are not read apart from their controls. A text role with a label role and an id is the fix, kit-wide.
- A select's and a folding header's `aria_expanded` is read, but assistive tech's Expand and Collapse do nothing: `control`
  routes only Click.
- `number_input`'s step buttons are named in English ("Decrease", "Increase") for assistive tech; a localized app needs
  the kit to take the names.
- Cache limits found in review, upstream's own; fix when a screen needs one:
  - `group_hover` across a part's edge: the part's replayed listener keeps the group's hitbox of an older frame.
  - A reused cached child prepainted in a `Window::transact` that rolls back loses its key and action handlers:
    `reuse_subtree` moves them out of the rendered frame.
  - `rem_size` is not in the cache key: a zoom must go through `refresh_windows`, as the theme does.
  - One view mounted twice in a frame: only its last mount is marked dirty.

## Open

- `frost` 0 on glass still blurs about 1 px: the backdrop is read at half size. A full-size path makes it sharp at
  the cost of a full-size copy per frame; measure in a release build first.
- An npm release of `@tweak/ui` and `@tweak/theme` once a third project takes the kit.
