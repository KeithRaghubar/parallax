# parallax roadmap

Planned features and changes. This is the single tracked home for
forward-looking work. **`docs/design.md` holds the design** and never carries
roadmap IDs; the milestone breakdown it used to hold is the `## Planned` list
below.

**Purposely-excluded and abandoned ideas live in
[`docs/ROADMAP-ABANDONED.md`](docs/ROADMAP-ABANDONED.md)**, together with their
rationale and reopen conditions. That file is history rather than backlog, but
its IDs remain part of this file's ID namespace (see `## ID scheme`).

**Shipped work is not recorded here.** It lives in `docs/release-notes/` and git
history (the commit that lands an item is its record).

## ID scheme

IDs are `<version>-<TYPE><n>`, e.g. `0.1.0-F1` (feature), `0.1.0-B1` (bug),
`0.1.0-Q1` (open question), `0.1.0-STD1` (standards), `0.1.0-DOC1` (user-facing
documentation), `0.1.0-DEV1` (contributor-only work). The version prefix is the
`[package]` version in the root `Cargo.toml` when the item is filed. The per-type
counter **resets to 1 only on a major or minor version bump**, never on a patch
bump: it is scoped to the minor-release cycle. An item still open at release
time keeps its ID, which records the cycle it was filed in, not its target.

**Three files are one ID namespace**: this file, `docs/ROADMAP-ABANDONED.md`
and `docs/release-notes/`. An abandoned ID stays spent and is never reissued.
`make check` rejects an ID listed both here and in `docs/ROADMAP-ABANDONED.md`,
an open ID that has already shipped, and warns about a gap in the current cycle.

**Never hand-pick an ID: derive it.** Open items keep the prefix of the cycle
they were filed in, so copying a neighbour gives the wrong cycle right after a
release. Run `make next-id TYPE=F` (or `B`/`DEV`/`DOC`/`Q`/`STD`).

Within each subsection, entries are kept in **ascending ID order**. Every entry
opens ``- **`<ID>` — <title sentence>.**`` and is separated from its neighbour
by a `---` rule. `docs/release-notes/` entries use the same two rules.

**`DOC` covers user-facing documentation only**: `README.md` and any user guide.
A `DOC` entry always lands under `## Changed` in the release notes, since the
section drives the version bump and documentation changes no interface.
Internal docs (`docs/design.md`, `docs/superpowers/`, `CLAUDE.md`, this file) get
no ID, and wrong `--help` output is a `B`, since it is CLI behaviour.

**`DEV` covers contributor-only work**: a change that touches only `tests/`,
`layer/tests/`, `tools/`, the `Makefile` or `.claude/`. Anything under `src/`,
`layer/src/` or the layer manifest is `B`/`F` even when a contributor problem
prompted it, and changing a *rule* (a process convention, a check) is `STD`. A
`DEV` entry files under `## Changed` only, like `DOC`.

**Open questions (`Q`) must be resolved before any implementation.** A `Q` entry
is undecided by definition; a spike to inform the decision is fine, but before
production code the question is either **promoted** to an `F`/`B`/`STD`/`DOC`/
`DEV` entry or moved to `docs/ROADMAP-ABANDONED.md` with its rationale. Never
implement straight off a `Q`.

## Priority, effort & bump tags

Every **Planned** entry ends with a machine-readable tag of the form
`*Priority: <level> · Effort: <size> · Bump: <kind>* — <rationale>`:

- **Priority** ∈ `low` / `med` / `high`: impact *within this backlog*. `high` =
  needed before parallax can answer its one question (is my build better than
  stock?); `med` = sharpens an answer it can already give, or a gap a real use
  hits today; `low` = learning work, polish or a latent gap.
- **Effort** ∈ `small` / `medium` / `large`: implementation cost, independent of
  priority.
- **Bump** ∈ `patch` / `minor` / `major`: the SemVer impact the entry will carry
  when it lands. `major` changes or removes an existing contract (a command, a
  flag, the layer log format); `minor` is purely additive; `patch` is a fix or an
  internal change. This is planning advice: by release time the authoritative
  record is the release-notes accumulator, from which `make next-bump` derives
  the required bump.

`docs/ROADMAP-ABANDONED.md` entries carry no tag. The summary table below is
**generated** from these tags: run `make roadmap-table` after any add, removal
or retag; `make check` fails if the committed table has drifted.

The committed table is always in triage order (priority, then effort, then ID).
To read it along another axis without touching the file, use `make roadmap-view
SORT=<triage|id|item|priority|effort|bump>` (add `REVERSE=1` to flip it).

## Landing an item

The commit that implements an item **removes its entry from this file** (no
"done" marker) and **appends its release-note entry to
`docs/release-notes/unreleased.md`**, under the matching Keep a Changelog
section. The entry's title states the behaviour *after* the change, and its body
labels its parts `**Before:**` (what it did; required for a `B`) and `**Now:**`
(what it does; always). Commit messages use the same labels.

---

## Planned

<!-- BEGIN roadmap-table (generated by tools/gen_roadmap_table.py — do not edit by hand; run `make roadmap-table`) -->
| ID | Item | Priority | Effort | Bump |
|----|------|----------|--------|------|
| `0.1.0-F5` | parallax env prints the environment fingerprint | high | small | minor |
| `0.1.0-F4` | parallax provenance shows what built an installed package | high | medium | minor |
| `0.1.0-F6` | parallax record --scenario vkmark-windowed records compositor frame timing, and parallax runs lists the recorded runs | high | large | minor |
| `0.1.0-F8` | parallax compare renders a verdict between two labels | high | large | minor |
| `0.1.0-B1` | 32-bit Vulkan applications are logged too | med | medium | patch |
| `0.1.0-F7` | parallax record --scenario startup measures how long an application takes from exec to its window being mapped | med | medium | minor |
| `0.1.0-F10` | the Vulkan layer logs when each frame was actually shown | med | large | minor |
| `0.1.0-B3` | a layer log stops growing at a size limit | low | small | patch |
| `0.1.0-B4` | make layer-run finds the layer when CARGO_TARGET_DIR is set | low | small | patch |
| `0.1.0-B5` | a child process that forks without exec logs its own frames | low | small | patch |
| `0.1.0-DEV1` | a headless test with several Vulkan devices alive at once | low | small | patch |
| `0.1.0-DEV2` | make release-patch, release-minor and release-major cut a release | low | small | patch |
| `0.1.0-B2` | sandboxed applications are logged too | low | medium | patch |
| `0.1.0-Q2` | whether layer logs go into the run store | low | medium | minor |
| `0.1.0-Q3` | whether parallax drives the training workload for a PGO build | low | medium | minor |
| `0.1.0-Q5` | whether parallax measures under a capped GPU clock or power limit | low | medium | minor |
| `0.1.0-Q6` | whether parallax measures under a restricted CPU | low | medium | minor |
| `0.1.0-Q7` | whether parallax measures with software rendering | low | medium | minor |
| `0.1.0-Q8` | whether parallax measures with driver features hidden | low | medium | minor |
| `0.1.0-F9` | the Vulkan layer logs how long the GPU spent on each frame | low | large | minor |
| `0.1.0-F11` | a frame-pacing layer, judged by parallax | low | large | minor |
| `0.1.0-Q1` | what NVK shader-compiler change to make, and how to measure it | low | large | minor |
| `0.1.0-Q4` | which workloads closer to real use parallax runs | low | large | minor |
<!-- END roadmap-table -->

### Features

- **`0.1.0-F4` — `parallax provenance` shows what built an installed
  package.** Given a package name, it prints the pkgver, whether the package came from a repository or
  was built locally (foreign), and the toolchain read from the ELF `.comment`
  section of its binaries (rustc, cc, linker), never from pacman metadata, which
  keeps no `.BUILDINFO`. `provenance::parse_comment` is written; the stub is
  `provenance::package_state`, which reads pacman's local database and the
  package's file list. Testable without a compositor, over fixtures.
  *Priority: high · Effort: medium · Bump: minor* — every run records the
  provenance of what it measured; without it a result cannot be attributed to a
  build.

---

- **`0.1.0-F5` — `parallax env` prints the environment fingerprint.** Kernel,
  Mesa, GPU and driver, CPU governor, display mode, refresh rate and VRR state,
  plus the fingerprint hash over them. `env::hash` is written; the stub is
  `env::capture`. Two runs with different fingerprints are never compared.
  *Priority: high · Effort: small · Bump: minor* — the comparison's gate depends
  on it, and it is the cheapest piece of the first milestone.

---

- **`0.1.0-F6` — `parallax record --scenario vkmark-windowed` records compositor
  frame timing, and `parallax runs` lists the recorded runs.** The probe is a
  minimal Wayland client binding `wp_presentation`, collecting per-frame
  presentation timestamps, refresh interval and vsync flags for its own surface
  while the stimulus runs `vkmark` windowed and rate-limited. The first 2 s are
  discarded. Each run is stored with its label, its environment (`0.1.0-F5`) and
  the provenance of the measured packages (`0.1.0-F4`), the frame series as one
  zstd blob. Before a run, a sysforge restore-point manifest is read to confirm
  one exists, warning on entries no longer in the package cache. Stubs:
  `probe::record`, `stimulus::launch`. The probe gets an integration test against
  a nested headless compositor.
  *Priority: high · Effort: large · Bump: minor* — the first actual measurement;
  nothing can be compared before it.

---

- **`0.1.0-F7` — `parallax record --scenario startup` measures how long an
  application takes from exec to its window being mapped.** Watches
  `ext_foreign_toplevel_list_v1`, so it needs no cooperation from the
  application. The output says it measures exec to *window mapped*, not to first
  pixels, and never calls it "startup time". Stub: `probe::toplevel_watch`.
  *Priority: med · Effort: medium · Bump: minor* — a second, independent signal;
  frame timing alone can already answer the main question.

---

- **`0.1.0-F8` — `parallax compare` renders a verdict between two labels.**
  Refuses to compare runs whose environment fingerprints differ. Needs at least 3
  sessions per label and reports the between-session variance. Leads with the
  effect in milliseconds at the median, p99 and p99.9 with bootstrap confidence
  intervals, then the p-value, and can conclude "no detectable difference". Warns
  when the two labels' pkgvers have drifted apart by more than a few commits,
  since `-git` builds move and stock does not. The statistics (`stats`) are
  written and validated against synthetic distributions.
  *Priority: high · Effort: large · Bump: minor* — the verdict is the tool's
  whole output; everything before it only gathers data.

---

- **`0.1.0-F9` — the Vulkan layer logs how long the GPU spent on each frame.**
  Timestamp queries around the work an application submits, reported per
  swapchain alongside the present-call interval. Needs its own design: query
  pools per queue, reading results without stalling the application, and
  queues that present without rendering.
  *Priority: low · Effort: large · Bump: minor* — learning work, and the GPU
  timing a shader-compiler change (`0.1.0-Q1`) would be judged by.

---

- **`0.1.0-F10` — the Vulkan layer logs when each frame was actually shown.**
  Uses `VK_EXT_present_timing`, which the installed NVIDIA driver (620.85.02)
  exposes, so the layer can report presentation times instead of only
  present-call intervals. The two must stay separate series that are never
  compared with each other. Needs its own design.
  *Priority: med · Effort: large · Bump: minor* — gives Vulkan applications the
  same kind of number the compositor probe gives, without a Wayland client.

---

- **`0.1.0-F11` — a frame-pacing layer, judged by parallax.** A separate crate
  that changes when an application presents, to even out frame times, measured
  with this layer before and after. The layer in `layer/` stays a pure observer.
  Needs its own design.
  *Priority: low · Effort: large · Bump: minor* — the first step from measuring
  frame performance to affecting it; learning work rather than something the
  main question needs.

---

### Bugs

- **`0.1.0-B1` — 32-bit Vulkan applications are logged too.** The layer is built
  for x86_64 only, so a 32-bit application's loader cannot load it, skips the
  layer, and the application runs without logging anything. Fix: build an i686
  library and list both in the manifest (or ship two manifests), and test it
  under lavapipe's 32-bit driver.
  *Priority: med · Effort: medium · Bump: patch* — older games are 32-bit, and
  they record nothing without a word.

---

- **`0.1.0-B2` — sandboxed applications are logged too.** A sandboxed
  application cannot see the layer's manifest and library in this checkout, nor
  write to `~/.local/share/parallax/layer`, so it records nothing. Fix: document
  how to expose both to a sandbox, or install the layer to a path sandboxes
  already see.
  *Priority: low · Effort: medium · Bump: patch* — affects only sandboxed
  installs, and the application still runs normally.

---

- **`0.1.0-B3` — a layer log stops growing at a size limit.** A log is one line
  per present (about 55 bytes) and has no limit: about 30 MB an hour at
  165 presents a second, 200 MB an hour at 1000, for as long as the application
  runs. Fix: stop
  recording at a cap, count what was not written, and say so in the footer the
  reader already checks.
  *Priority: low · Effort: small · Bump: patch* — slow to bite, but unbounded.

---

- **`0.1.0-B4` — `make layer-run` finds the layer when `CARGO_TARGET_DIR` is
  set.** The manifest points at `../../target/release/libparallax_layer.so`
  relative to itself, so with the target directory elsewhere the loader cannot
  find the library and the application runs without the layer. Fix: generate the
  manifest into the target directory at build time with the real path, and have
  `layer-run` point `VK_ADD_LAYER_PATH` there.
  *Priority: low · Effort: small · Bump: patch* — only a custom setup hits it,
  but nothing reports that the layer did not load.

---

- **`0.1.0-B5` — a child process that forks without exec logs its own frames.**
  Threads do not survive `fork`, so in a child that keeps presenting, the writer
  thread is gone: its presents fill the queue and are counted as dropped, nothing
  is written, and destroying its device waits the full 1 s for a thread that does
  not exist. Fix: detect the fork (`pthread_atfork` or a pid check) and start a
  new recorder with its own log in the child.
  *Priority: low · Effort: small · Bump: patch* — rare for Vulkan applications.

---

### Dev

- **`0.1.0-DEV1` — a headless test with several Vulkan devices alive at once.**
  Each device gets its own recorder and log; nothing automated checks that two
  live devices keep separate swapchain numbering and both finish their logs.
  Eight at once were run by hand during review. Extend the headless harness to
  create two devices in one process and check both logs.
  *Priority: low · Effort: small · Bump: patch* — behaviour already checked by
  hand; this keeps it checked.

---

- **`0.1.0-DEV2` — `make release-patch`, `release-minor` and `release-major`
  cut a release.** Bumps
  the version in both crates, renames `docs/release-notes/unreleased.md` to
  `v<version>.md` with the version and date in its title, reseeds a fresh
  accumulator, refuses to run when `make next-bump` requires a larger bump, and
  tags the commit. Never pushes.
  *Priority: low · Effort: small · Bump: patch* — until it exists these steps are
  done by hand at each release, and the first is not planned yet.

---

### Open questions

- **`0.1.0-Q1` — what NVK shader-compiler change to make, and how to measure
  it.** The planned driver-work step after the layer: a change to NVK's Rust
  shader compiler, judged with the layer's GPU timing (`0.1.0-F9`). Two things
  are undecided. Testing NVK on this machine means switching from NVIDIA's
  driver to nouveau. And comparing two Mesa builds needs a way to declare Mesa as
  the thing under test, because the environment fingerprint currently refuses
  runs where Mesa differs.
  *Priority: low · Effort: large · Bump: minor* — learning work; blocked on
  `0.1.0-F9`.

---

- **`0.1.0-Q2` — whether layer logs go into the run store.** The layer's
  present-call intervals are summarised by `parallax frames` but never stored,
  so they cannot be compared across builds the way probe runs will be. Storing
  them needs a series type that `compare` refuses to mix with presentation
  timestamps, and a label and provenance for a run that parallax did not start.
  *Priority: low · Effort: medium · Bump: minor* — `parallax frames` already
  answers a single run; this only matters once `compare` (`0.1.0-F8`) exists.

---

- **`0.1.0-Q3` — whether parallax drives the training workload for a PGO
  build.** A PGO build needs a repeatable workload run against an instrumented
  binary, and the stimulus already provides one. The profile itself comes from
  the compiler runtime (`LLVM_PROFILE_FILE`) or from `perf`, never from
  parallax: frame timestamps say nothing about which code paths ran. Four things
  are undecided. First, whether this belongs in parallax at all, or is a script
  that calls the stimulus. Second, how training runs are kept out of the store:
  an instrumented binary is slower, and its frames describe a build nobody ships,
  so the mode should have no path to the store rather than a flag that skips it.
  `record` could also refuse to measure a binary that exports
  `__llvm_profile_runtime`. Third, which workload to train on. Training on the
  scenario that later judges the build lets the verdict reward overfitting, and
  one rate-limited window on an idle desktop exercises far less than a normal
  session: no window moves, few surfaces, little damage. Fourth, how a PGO variant is labelled,
  since the ELF `.comment` section records the compiler but not whether a
  profile was used. Instrumentation and sampling (`perf record -b` with
  `llvm-profgen`, or BOLT) may need different answers.
  *Priority: low · Effort: medium · Bump: minor* — measuring a PGO build
  against a plain one already works without it, through labels; blocked on
  `stimulus::launch` (`0.1.0-F6`).

---

- **`0.1.0-Q4` — which workloads closer to real use parallax runs.** One
  rate-limited `vkmark` window on an idle desktop exercises far less of the
  compositor than a normal session: no window moves, few surfaces, little
  damage. A regression on those paths would go unseen. None of the candidates
  uses synthetic input, so this does not reopen `0.1.0-F13`. They are:
  parallax's own Wayland clients that reproduce how applications load a
  compositor (many windows and subsurfaces, partial damage, popups,
  translucency, a surface updating at 24 or 30 fps, fractional scaling, buffer
  resizes), each paced by its own frame callbacks so every run is identical;
  workspace switches, moves and maximizes requested through the workspace and
  toplevel-management protocols instead of input, after checking which ones the
  installed `cosmic-comp` exposes; and real applications showing fixed content
  without interaction, such as `mpv` on a local file or a terminal printing a
  fixed file, whose own package versions provenance would then have to record.
  What decides it is between-session variance: a load that widens the
  confidence intervals until every verdict is "no detectable difference" is
  worse than the current one. A spike measures each candidate's variance
  against `vkmark-windowed` before any is promoted. Also undecided: what makes a
  synthetic client representative, and whether a scenario set should be split
  so a PGO build (`0.1.0-Q3`) is trained on some scenarios and judged on others.
  *Priority: low · Effort: large · Bump: minor* — matters once the first
  scenario produces verdicts; blocked on `stimulus::launch` (`0.1.0-F6`).

---

- **`0.1.0-Q5` — whether parallax measures under a capped GPU clock or power
  limit.** Old hardware is the main target for improvements, and nothing can
  emulate an old GPU: a VM's virtio-gpu still renders on this machine's GPU.
  Locking GPU clocks or lowering the power limit (`nvidia-smi -lgc`, `-lmc`,
  `-pl`) leaves this GPU less headroom, so a regression hidden by a fast GPU
  may show. It scales compute and memory bandwidth down together, though, and
  keeps the architecture, driver and VRAM, so a result says how a build behaves
  on a capped modern GPU, never on an old one. Undecided: which caps the
  installed driver honours on this GPU, and whether they hold steady across a
  run; how the cap enters the environment fingerprint, since two runs under
  different caps must never be compared; and whether parallax only records the
  cap, leaving setting it to the operator as with build swaps (it needs root
  and persists until reset).
  *Priority: low · Effort: medium · Bump: minor* — a proxy for the main target
  only, and only once runs can be recorded; blocked on `env::capture`
  (`0.1.0-F5`) and `0.1.0-F6`.

---

- **`0.1.0-Q6` — whether parallax measures under a restricted CPU.** On old
  machines a compositor often runs out of CPU before GPU: damage tracking,
  buffer handling and protocol work are CPU-side. Restricting cores with a
  cgroup `cpuset`, capping `scaling_max_freq`, or turning SMT off reproduces
  that pressure more faithfully than a GPU cap (`0.1.0-Q5`), though a large
  shared cache still makes this CPU unlike an old one. Undecided: whether the
  restriction applies to the compositor alone, the stimulus alone, or the whole
  session, since each answers a different question; which settings the
  fingerprint records (cpuset, frequency cap, SMT state, beyond the governor it
  already lists); and, as with `0.1.0-Q5`, whether parallax only records the
  restriction.
  *Priority: low · Effort: medium · Bump: minor* — likely the most realistic
  old-hardware proxy available on this machine; blocked on `env::capture`
  (`0.1.0-F5`) and `0.1.0-F6`.

---

- **`0.1.0-Q7` — whether parallax measures with software rendering.**
  `lavapipe` and `llvmpipe` with few threads (`LP_NUM_THREADS`) make a slow,
  fairly deterministic renderer whose low variance may expose CPU-side
  regressions that a hardware GPU hides. It says nothing about any real GPU:
  the whole bottleneck moves to the CPU. Undecided: whether software rendering
  applies to the stimulus only, which leaves the compositor on the hardware GPU,
  or to the compositor too, which needs its own session or a nested compositor;
  whether the fingerprint's GPU and driver fields already tell such runs apart
  or the thread count must be recorded too; and whether its lower variance
  makes it worth a scenario of its own.
  *Priority: low · Effort: medium · Bump: minor* — a regression detector, not
  an old-hardware proxy; blocked on `0.1.0-F6`.

---

- **`0.1.0-Q8` — whether parallax measures with driver features hidden.**
  Old GPUs lack extensions and API versions this one has, so the compositor and
  applications take fallback paths there. Hiding features
  (`MESA_VK_VERSION_OVERRIDE`, disabling extensions) sends them down those
  paths on this machine, which tests the fallback code but not its speed on old
  hardware. Undecided: which overrides the installed NVIDIA driver honours, since
  most are Mesa-only and so need `0.1.0-Q1`'s switch to nouveau; which
  processes they apply to; and how they enter the fingerprint, which records no
  environment variables today.
  *Priority: low · Effort: medium · Bump: minor* — tests whether fallback paths
  work rather than how fast they are; blocked on `env::capture` (`0.1.0-F5`)
  and `0.1.0-F6`.
