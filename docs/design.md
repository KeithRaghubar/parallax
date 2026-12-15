# parallax — design

*Status: approved design, pre-implementation. 2026-08-25.*

## Problem

Every COSMIC package on this workstation is built locally: 29 installed cosmic
packages are foreign, zero come from a repository. There is currently no way to
tell whether those builds are faster, slower, or identical to the stock packages
in `extra` — including no way to detect a regression the builds introduced.

The goal is not a benchmark suite. It is an **A/B regression detector with stated
uncertainty**, where results are attributable to a specific build.

## Scope

**In scope (v1)**

- Compositor frame timing via the Wayland presentation-time protocol.
- Application startup latency (process exec to window mapped).
- Automatic provenance capture: pkgver, repo-vs-foreign origin, toolchain.
- A results store and a statistical comparison between two labelled runs.

**Explicitly out of scope**

- Mutating installed packages. parallax never installs, downgrades, or removes
  anything; swapping builds is a manual operator step.
- Synthetic input automation (`uinput` scripting). Large, fragile, deferred.
- CPU-bound library benchmarking (`opus`, `harfbuzz`, …). Shares almost nothing
  with the graphics path beyond the store; a separate milestone at best.

## Enabling facts

Verified on this system, 2026-08-25:

| Fact | Consequence |
|---|---|
| `wp_presentation` v2, CLOCK_MONOTONIC | Real per-frame presentation timestamps |
| `ext_foreign_toplevel_list_v1`, `zcosmic_toplevel_info_v1` v3 | Startup latency observable without app cooperation |
| `wp_linux_drm_syncobj_manager_v1` | Explicit sync; frame timing well-defined |
| 29 cosmic pkgs foreign, 27 available in `extra` | A stock comparison is actually obtainable |
| Local `1.6.0.r4.g8304b18-1` vs repo `1:1.6.0-1` | Same upstream release: differences are attributable to toolchain, not version |
| `.BUILDINFO` **not** retained in pacman local db | Toolchain must come from ELF `.comment`, not package metadata |

## Architecture

Five components, deliberately separable:

- **provenance** — pkgver and origin from pacman; toolchain from `readelf -p
  .comment`. Read from the artifact, so it cannot drift from what is installed.
- **probe** — a minimal Wayland client binding `wp_presentation`, collecting
  presentation timestamps, refresh interval, and vsync flags.
- **stimulus** — launches `vkmark`/`glmark2` **windowed and rate-limited**.
- **store** — SQLite; one zstd-compressed frame-series blob per run.
- **compare** — two labels in, a verdict out.

A second source of frame data, added 2026-12-14, is a Vulkan layer that logs
present calls from inside an application. It records something different from the
probe (when present was *called*, not when the frame was shown), does not feed the
store yet, and cannot see OpenGL applications such as `cosmic-comp`. See
[its design](superpowers/specs/2026-12-14-vulkan-layer-design.md).

Design rule: **provenance is measured at record time, never typed by the
operator.** Reconstructing provenance from filenames breaks on any hyphenated
package name, which is nearly all of them.

## Measurement methodology

### What is recorded

Frame intervals, missed/discarded presentations, and jitter against the nominal
refresh interval.

Deliberately **not** average FPS. A build rendering 240fps with a stutter every
300 frames scores better on FPS than a solid 165fps build, while feeling worse.
The distribution shows the stutter; the average erases it.

### Statistics

Frame times are heavy-tailed and non-normal, so no mean-and-stddev summary:

- median, p95, p99, p99.9 — the tail is the felt experience
- bootstrap confidence intervals on each quantile (deterministic seed, so a
  verdict is stable across re-runs on the same data)
- Mann-Whitney U with tie correction — rank-based, no distributional assumption
- **effect size in milliseconds reported before any p-value.** On 20k frames
  almost anything is "significant"; the milliseconds decide whether you care.

The tool must be willing to conclude **"no detectable difference"**, and must
report its minimum detectable effect so that answer is informative.

### Confounders

Recorded per run: kernel, Mesa, GPU, driver, CPU governor, display mode, refresh
rate, VRR state, pre-run load and thermal state.

**Comparison refuses to run when the environment fingerprint differs.** A Mesa
bump between runs invalidates the comparison entirely; comparing across it
silently would produce a confident wrong answer — the worst failure mode here.

### Replication

Because swapping builds costs a logout, measurement is A-then-B across separate
sessions — the design most vulnerable to drift, since thermals, background
daemons and session variance load onto the same axis as the effect.

Mitigation: **session is the unit of replication.** At least 3 sessions per
variant before a verdict, reporting between-session variance alongside
within-session. If between-session variance swamps the build difference, that is
the finding.

Warmup: discard the first 2 seconds. Shader-cache population and GPU clock ramp
make early frames unrepresentative, and unrepresentative *differently* between
cold and warm runs.

## Data model

```
run(id, label, scenario, started_at, duration, env_id, notes)
env(id, kernel, mesa, gpu, driver, governor, mode, refresh_hz, vrr, fingerprint)
package_state(run_id, pkgname, pkgver, origin, rustc, cc, linker)
frames(run_id, series_blob, n_frames, discarded)
startup(run_id, app, exec_to_map_ms, iteration)
```

## CLI

```
parallax record --label clang-build --scenario vkmark-windowed --duration 60
parallax record --label clang-build --scenario startup --apps cosmic-files,cosmic-settings
parallax runs
parallax compare clang-build stock
parallax provenance cosmic-comp
parallax env
```

Workflow: record as `mine`, downgrade to repo packages, log out and in, record as
`stock`, repeat per the 3-session rule, then compare.

**Caveat, stated in the output:** `exec_to_map_ms` measures exec to *window
mapped*, not to first pixels presented. It is the best a non-cooperating observer
can obtain, and it slightly understates true time-to-first-frame. The metric is
labelled as what it is and is not called "startup time".

## Interoperation with sysforge

parallax and sysforge stay separate tools. They meet at a file format, not a
library; neither imports the other.

Risk: downgrading 29 interdependent cosmic packages to stock can produce a
session that will not start.

Filesystem snapshots are the wrong instrument. This is *package-state* damage,
not filesystem damage, and a btrfs snapshot would revert unrelated work.
Additionally this machine's root is **ext4**, so sysforge's existing
`ensure_pre_build_snapshot()` is a no-op here by design.

The right mechanism already exists on disk: 8.9GB of `/var/cache/pacman/pkg`.
A restore point is therefore a *manifest* — name, version, cache path — measured
in kilobytes, applied with one `pacman -U`.

- **sysforge** gains `snapshot pkg` / `restore pkg` and owns the manifest.
- **parallax** only *reads* a manifest to confirm a restore point exists before
  a run, and warns on entries whose `present` field is false — i.e. versions no
  longer in cache, where restore would silently fail.

The sysforge side is a separate spec in that repository.

## Testing

- provenance parsing, statistics and the store are pure functions over fixtures.
  Most logic lives here and is unit-testable. TDD applies.
- **The statistics layer is validated against synthetic distributions with known
  differences** (`tests/stats.rs`): it must detect a planted regression, must
  report no difference between samples from the same distribution, and must
  catch a tail regression that leaves the median unchanged. This is the most
  important test in the project — it validates what cannot be eyeballed.
- The Wayland probe is kept thin and gets an integration test against a nested
  headless compositor.

## Risks

1. **The noise floor may exceed the effect.** clang-vs-gcc on a compositor may
   be unmeasurable against session variance. The tool reports that rather than
   manufacturing a number. "No detectable difference" is a plausible outcome.
2. **Version drift.** `-git` builds move; stock does not. Today's parity is
   luck. Warn loudly when pkgvers diverge beyond a commit count.
3. **Downgrade can break the session.** Mitigated by the sysforge manifest above;
   a documented recovery path is required before the first stock run.

## Order of work

Planned work lives in [`ROADMAP.md`](../ROADMAP.md), and ideas decided against in
[`ROADMAP-ABANDONED.md`](ROADMAP-ABANDONED.md); this document carries no roadmap
IDs. The order is: provenance and the environment fingerprint (no measurement,
testable without a compositor), then the frame probe with its stimulus and the
run store, then startup latency, then the comparison.
