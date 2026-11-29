# tweak-ui

A themable UI kit for GPUI: every color, shadow and size comes from a few knobs kept as JSON, so any scheme is a file, not a build.

```sh
cargo run --release                         # the gallery: theme.json in the working dir is the patch over a preset
STORY=form/checkbox cargo run --release     # opens that story; TWEAK_TWEAKS=0 docks the tweaks closed
TWEAK_KNOBS='{"surface":"glass","stage":"noisy"}' cargo run --release   # keys over theme.json for this run, never saved
TWEAK_SHOT=out.png cargo run --release -p tweak-gallery --features shot   # saves the first frames and quits
```

In the gallery Cmd+, (Ctrl+, on Windows) or the heading's switch shows or hides the tweaks.

- `theme/` - `tweak-theme`, no GPUI: `color` (OKLCH: mixes, ink, gamut), `knobs` (what the user turns, source overrides), `style` (the widgets' character: text roles, control sizes), `file` (a patch over a preset: version, extends, a bad key skipped), `resolve` (`theme.css` as one pure function, run on a change) into `theme`'s plain data; presets `hud` (the default) and `web`.
- `ui/` - `tweak-ui`, the kit: the resolved theme as tokens, gpui-component's theme, `widgets` (read only the tokens; folders by kind: `form/`, `menu/`, `nav/`, flat to the caller), the stage (its video decoders behind the `video` feature: AVFoundation on macOS, Media Foundation on Windows), tours.
- `gallery/` - `tweak-gallery`, the kit's storybook, self-contained (its own fonts, stock icons): a tree of stories (`stories/`, one per kit control, in the kit's folders), the open story on a canvas, the tweaks docked at its right over the kit's `look`.
- `vendor/` - the GPUI fork the kit draws with (`vendor/README.md`).

## Using it

An app depends on `tweak-theme` and `tweak-ui` and repeats this workspace's `[patch.crates-io]` lines, its paths pointing at `vendor/`: patches apply only from the root of the app's workspace. It pins `gpui-kit = "=0.11.0"`, the release the fork matches.

macOS and Windows only for now: the fork patches GPUI's Apple and Windows renderers, not the Linux and web one, and `TWEAK_SHOT` captures on macOS and Windows. Where it goes and what is done: `DESIGN.md`.

GPUI gaps worked around now: no radial gradient (a stage blob is a blurred shadow), no gradient border (glass's lit edge is the backdrop's rim).

## License

The kit, the theme and the gallery are under the [MIT License](LICENSE). The fonts in `gallery/assets/fonts` are under the SIL Open Font License (their `OFL-*.txt`). Code in `vendor/` keeps its own licenses (`LICENSE-APACHE` in each crate).
