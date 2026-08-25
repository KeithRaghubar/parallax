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

## What it does not do

- It never installs, downgrades, or removes a package. Swapping builds is a
  manual step; parallax only measures what is currently installed.
- It does not report average FPS, which hides exactly the stutter that matters.

## Status

Pre-implementation. The design is in [`docs/design.md`](docs/design.md); the
statistics layer and its validation tests are the first real code.

## Building

```sh
make build     # cargo build --release
make test      # cargo test
make check     # fmt + clippy + test
```

## Requirements

- A Wayland compositor exposing `wp_presentation` and `ext_foreign_toplevel_list_v1`
- `vkmark` or `glmark2` for the stimulus
- `readelf` (binutils) for toolchain provenance
