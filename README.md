# parallax

Provenance-aware A/B runtime measurement for self-built packages.

Parallax determines a measurement by observing the same object from two
positions. This tool does the same thing to a Wayland compositor: same
`cosmic-comp`, two builds, and the difference between the observations is the
finding.

It exists to answer one question that is otherwise unanswerable on a workstation
that builds its own desktop: **is my build actually better than stock, or have I
been shipping myself a regression?**

## What it does

- Records compositor frame timing via the Wayland presentation-time protocol.
- Records application startup latency via the foreign-toplevel protocol.
- Captures build provenance automatically — pkgver, repo-vs-foreign origin, and
  the real toolchain read from the ELF `.comment` section.
- Compares two labelled runs and reports an effect size in milliseconds with a
  confidence interval, or says there is no detectable difference.
- Logs when any Vulkan application presents each frame, through an optional
  Vulkan layer (see below).

## What it does not do

- It never installs, downgrades, or removes a package. Swapping builds is a
  manual step; parallax only measures what is currently installed.
- It does not report average FPS, which hides exactly the stutter that matters.

## Status

Early. The design is in [`docs/design.md`](docs/design.md). The statistics layer,
the Vulkan layer and `parallax frames` work; recording and comparing runs are not
implemented yet. Planned work is in [`ROADMAP.md`](ROADMAP.md), and what has
changed is in [`docs/release-notes/`](docs/release-notes/).

## Building

```sh
make build     # cargo build --release
make test      # cargo test
make check     # fmt + clippy + test
```

## Logging frames from a Vulkan application

`layer/` is a Vulkan layer: a library the Vulkan loader places between an
application and its driver. It timestamps every present call and changes nothing
else.

```sh
make layer-run APP="vkcube --c 2000"           # runs the app with the layer on
parallax frames ~/.local/share/parallax/layer/vkcube-<pid>-0.jsonl
```

This affects that one launch; nothing is installed system-wide. Set
`PARALLAX_LAYER_DIR` to log somewhere else.

The result is the **present-call interval**: the time between the application's
calls to present. It is *not* when frames reached the screen, so it cannot be
compared with compositor presentation timestamps. The first 2 seconds are
discarded, each swapchain is reported separately (a resize creates a new one), and
a quantile is only printed when there are enough frames to support
it (1000 for p99.9).

OpenGL applications, including `cosmic-comp`, are not visible to a Vulkan layer.

## Requirements

- A Wayland compositor exposing `wp_presentation` and `ext_foreign_toplevel_list_v1`
- `vkmark` or `glmark2` for the stimulus
- `readelf` (binutils) for toolchain provenance
- `vulkan-swrast` (lavapipe) to run the layer's tests, which need no GPU or display
