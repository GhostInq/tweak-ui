---
paths:
  - "vendor/**"
---

# GPUI fork

- `vendor/` holds crates.io releases of `gpui-pre`, `gpui-pre-windows` and `gpui-pre-apple` with the fork's changes, patched in by the workspace's `[patch.crates-io]`; every app on the kit repeats those lines.
- Every change is marked `Fork:` in a comment and listed in `vendor/README.md` in the same change. A comment names no app: the fork serves any app on GPUI.
- Upstream's public API stays as it was: a new behavior is a new method, field or opt-in, never a changed signature or a renamed item.
- A cost the kit's effects need (a backdrop's readable framebuffer, a video device's thread safety) is paid only when they are used.
- To follow a new release: copy it over, replay the diff (`git diff` against the commit that added the release), and keep `gpui-kit`'s exact pin in step.
