# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## What this is

`parallax` measures whether locally-built COSMIC/Wayland packages are actually
faster than the stock packages in `extra`, or whether a local build introduced a
regression. It is an A/B regression detector with stated uncertainty, not a
benchmark suite.

The crate is `parallax-bench`; the binary is `parallax`. A second workspace
member, `layer/` (`parallax-layer`), is a Vulkan layer loaded into other
applications. Select one crate with `make test ARGS="-p parallax-layer"`.

**`docs/design.md` is the source of truth.** It records the approved design and
the verified facts the design rests on. Read it before changing measurement or
comparison behaviour. Planned work is in `ROADMAP.md` (see "Roadmap and release
notes" below).

## Commands

```sh
make build                                     # cargo build --release
make test                                      # all tests
make test ARGS="--test stats <test_name>"      # a single test
make test-x                                    # serial, with output
make lint                                      # clippy -D warnings
make check                                     # fmt, clippy, tests, roadmap + notes  (the gate)
make layer-run APP="vkcube --c 2000"           # run an app with the Vulkan layer logging
make next-id TYPE=F                            # next free roadmap ID (B/DEV/DOC/F/Q/STD)
make roadmap-table                             # regenerate ROADMAP.md's Planned table
make roadmap-view SORT=effort                  # print that table sorted (read-only)
make next-bump                                 # version bump the release notes require
make test-tools                                # tests for tools/ (Python, via uv)
```

`make check` must exit 0 before any work is considered done.

## Project status

Early. Pure logic and the Vulkan layer are written and tested; anything requiring
a live compositor or deeper system integration is stubbed.

Stubs `bail!` with a pointer to their roadmap item in `ROADMAP.md`. **Do not
replace a stub with invented behaviour** — a stub that returns plausible-looking
numbers is worse than one that fails, because this tool's entire value is that
its output can be trusted. Implement the item or leave the stub.

Implemented: `stats` (all), `manifest`, `store` schema, `probe::intervals_ms` /
`discard_warmup`, `provenance::parse_comment`, `env::hash`, `layer_log` (and the
`frames` command), and all of `layer/`.
Stubbed: `probe::record`, `probe::toplevel_watch`, `stimulus::launch`,
`provenance::package_state`, `env::capture`.

## Roadmap and release notes

- **`ROADMAP.md` = planned; `docs/ROADMAP-ABANDONED.md` = decided against (with
  why and what would reopen it); `docs/release-notes/` = shipped.** The three are
  one ID namespace (`<version>-<TYPE><n>`, version from the root `Cargo.toml`,
  counters reset on a minor or major bump). IDs never appear in
  `docs/design.md`. **Never hand-pick an ID: run `make next-id TYPE=F`.**
- **Implementing an item removes its ROADMAP entry in the same commit** (no
  "done" marker) **and appends its entry to `docs/release-notes/unreleased.md`**
  under the matching Keep a Changelog section, in ascending ID order, `---`
  between entries: ``- **`<ID>` — <title>.** **Before:** … **Now:** …``. The
  title states the behaviour *after* the change (rewrite a bug's title, which
  names the defect); `**Now:**` is always required, `**Before:**` for a `B` or
  anything that replaces a behaviour. `DOC` (README, user guides) and `DEV`
  (only `tests/`, `layer/tests/`, `tools/`, `Makefile`, `.claude/`) file under
  `## Changed` only. Internal docs get no ID. A `Q` is promoted or abandoned
  before any code is written.
- **Commit messages use the same labels**: the subject states the new
  behaviour, the body gives `Before:` then `Now:`.
- **Every Planned entry ends with `*Priority: <low|med|high> · Effort:
  <small|medium|large> · Bump: <patch|minor|major>*`**, and the summary table is
  generated from those tags: run `make roadmap-table` after any add, removal or
  retag. `make check` fails on a stale table, an untagged entry, an ID
  collision or a malformed accumulator entry (`tools/check_notes.py`).
- Released `docs/release-notes/v*.md` files are history and are not edited. No
  release has been cut yet; the steps are manual until `0.1.0-DEV2`.

## Architecture

Five separable components feeding a store and a comparison:

- **provenance** — pkgver and repo-vs-foreign origin from pacman; toolchain from
  the ELF `.comment` section.
- **probe** — a Wayland client binding `wp_presentation`, collecting per-frame
  presentation timestamps.
- **stimulus** — launches `vkmark`/`glmark2` as a reproducible workload.
- **store** — SQLite, one zstd-compressed frame-series blob per run.
- **stats** — quantiles, bootstrap CIs, Mann-Whitney U; renders the verdict.

Separately, **layer/** logs present calls from inside Vulkan applications and
`layer_log` summarises them. It does not feed the store yet. Design:
`docs/superpowers/specs/2026-12-14-vulkan-layer-design.md`.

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
- **The layer and `parallax-bench` share a file format only.** Neither crate may
  depend on the other, even for tests: the layer runs inside other people's
  processes and must stay small. `tests/data/layer-log-v1.jsonl` pins the format
  and both crates test against it; changing it means a new format version.
- **The layer must never crash, block, or alter its host.** Recording drops and
  counts records rather than wait, its thread blocks all signals, and it is
  linked `-z nodelete` because the loader unloads layers while that thread may
  still be running. It opens the log and prints warnings on that thread only,
  since either could hang or kill the host. Do not remove these as apparent
  clutter.
- **Swapchain handles are not identities.** Drivers reuse them after a resize, so
  the layer logs a per-device number assigned at creation.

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
- **Never compare present-call intervals with presentation timestamps.** The layer
  sees when an application *called* present; the probe sees when a frame was
  *shown*. A dropped layer record looks like a stutter, so `frames` prints no
  quantiles when any were dropped.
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
