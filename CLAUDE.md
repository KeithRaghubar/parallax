# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## What this is

`parallax` measures whether locally-built COSMIC/Wayland packages are actually
faster than the stock packages in `extra`, or whether a local build introduced a
regression. It is an A/B regression detector with stated uncertainty, not a
benchmark suite.

The crate is `parallax-bench`; the binary is `parallax`.

**`docs/design.md` is the source of truth.** It records the approved design, the
verified facts the design rests on, and the milestone breakdown. Read it before
changing measurement or comparison behaviour.

## Commands

```sh
make build                                     # cargo build --release
make test                                      # all tests
make test ARGS="--test stats <test_name>"      # a single test
make test-x                                    # serial, with output
make lint                                      # clippy -D warnings
make check                                     # fmt --check + clippy + test  (the gate)
```

`make check` must exit 0 before any work is considered done.

## Project status

Pre-implementation. Pure logic is written and tested; anything requiring a live
compositor or deeper system integration is stubbed.

Stubs `bail!` with a pointer to their milestone in `docs/design.md`. **Do not
replace a stub with invented behaviour** — a stub that returns plausible-looking
numbers is worse than one that fails, because this tool's entire value is that
its output can be trusted. Implement the milestone or leave the stub.

Implemented: `stats` (all), `manifest`, `store` schema, `probe::intervals_ms` /
`discard_warmup`, `provenance::parse_comment`, `env::hash`.
Stubbed: `probe::record`, `probe::toplevel_watch`, `stimulus::launch`,
`provenance::package_state`, `env::capture`.

## Architecture

Five separable components feeding a store and a comparison:

- **provenance** — pkgver and repo-vs-foreign origin from pacman; toolchain from
  the ELF `.comment` section.
- **probe** — a Wayland client binding `wp_presentation`, collecting per-frame
  presentation timestamps.
- **stimulus** — launches `vkmark`/`glmark2` as a reproducible workload.
- **store** — SQLite, one zstd-compressed frame-series blob per run.
- **stats** — quantiles, bootstrap CIs, Mann-Whitney U; renders the verdict.

### Constraints that are not obvious from the code

These were established by verification and are easy to unknowingly violate:

- **Toolchain provenance must come from the ELF `.comment` section**, not pacman
  metadata. `.BUILDINFO` is *not* retained in pacman's local db (only `desc`,
  `files`, `mtree`), so the package database cannot say how something was built.
- **Presentation feedback is per-surface and delivered only to the owning
  client.** The probe therefore cannot read another application's frame timing;
  it measures the compositor via its own surface. Startup latency uses
  `ext_foreign_toplevel_list_v1` for this reason, and measures exec-to-*window
  mapped*, not to first pixels — never label it "startup time".
- **parallax never mutates packages.** No install, downgrade, or removal, ever.
  Swapping builds is a manual operator step. This is a hard boundary, not a
  current limitation.
- **The sysforge coupling is a file format only** (`src/manifest.rs`). Neither
  tool imports the other. parallax only *reads* a restore-point manifest to
  confirm one exists; sysforge owns writing and restoring.

### Measurement invariants

Violating any of these silently produces confident wrong answers:

- **Never report average FPS.** A build at 240fps stuttering every 300 frames
  scores better on FPS than a solid 165fps build while feeling worse. The
  distribution shows it; the average erases it.
- **Effect size in milliseconds leads; the p-value follows.** On 20k frames
  almost anything is statistically significant.
- **Deep tail matters.** A stutter every 300 frames is 0.33% of frames and sits
  above p99.67 — invisible at p99. That is why `Comparison` carries
  `effect_ms_p999`.
- **Comparison must refuse to run across differing environment fingerprints.**
  A Mesa or kernel bump between runs invalidates the comparison outright.
- **Bootstrap resampling uses a fixed seed** so a verdict is stable across
  re-runs on the same data. Do not swap in a randomly-seeded RNG.
- **Discard the first 2s of frames.** Shader-cache population and GPU clock ramp
  make early frames unrepresentative, and unrepresentative *differently* between
  cold and warm runs.
- **Session is the unit of replication** — ≥3 sessions per variant before a
  verdict, reporting between-session variance.
- The tool must be able to conclude **"no detectable difference"**. That is a
  valid and expected outcome, not a failure to measure.

## Testing

`tests/stats.rs` validates the comparison layer against synthetic distributions
with known differences: it must detect a planted regression, must report no
difference between samples from the same distribution, and must catch a tail
regression that leaves the median unchanged.

This is the most important test in the repository — it validates what cannot be
eyeballed. Extend it when adding a statistic; a new metric with no synthetic
validation is untrustworthy by default.
