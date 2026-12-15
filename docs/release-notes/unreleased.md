# parallax (unreleased)

<!--
Running accumulator for the next release. Every commit that COMPLETES a ROADMAP
item appends its entry here, in the same commit that drops the item from
ROADMAP.md, under the matching Keep a Changelog section: one of Added, Changed,
Deprecated, Removed, Fixed, Security, in that order. An entry leads with its
roadmap ID, in the same shape ROADMAP.md entries use:

    - **`0.1.0-F35` — <title sentence>.** **Now:** <body>

    ---

    - **`0.1.0-F36` — …

The title states the behaviour AFTER the change, never the defect (rewrite a
bug's ROADMAP title). The body labels each part, so no sentence leaves the
reader guessing whether it describes the old behaviour or the new one:

    - **`0.1.0-B7` — <the behaviour now>.** **Before:** <what it did>. **Now:** <what it does>.

`**Now:**` is required on every entry, `**Before:**` on every `B` entry (and on
any other entry that replaces a behaviour); `make check` enforces both. Entries
are separated by a `---` rule and kept in ascending ID order within each
section; an ID filing two or more entries in one section suffixes each lead
`(n/N)`. Flag breaking changes with a **Breaking:** prefix opening the body,
plus the migration path. `make next-bump` prints the version bump these entries
require. At release this file is renamed to vX.Y.Z.md, its title stamped with
the version and date, this comment replaced by a one-line summary, and a fresh
accumulator seeded (by hand until `0.1.0-DEV2`). Keep a Changelog:
https://keepachangelog.com/en/1.1.0/
-->

## Added

- **`0.1.0-F1` — the `parallax` command lists its subcommands, and each one not
  built yet names its roadmap item.** **Now:** `record`, `runs`, `compare`,
  `provenance` and `env` exist with their flags and exit with `not yet
  implemented: see ROADMAP.md, <ID>`, rather than printing numbers they cannot
  back. The library parts the comparison will use are written and tested: the
  statistics (quantiles, bootstrap confidence intervals with a fixed seed so a
  verdict is stable across re-runs, and a Mann-Whitney U test), the run store's
  schema, the environment fingerprint hash, the toolchain parser for an ELF
  `.comment` section, and the reader for sysforge's restore-point manifest. The
  statistics are checked against synthetic distributions: they must detect a
  planted regression, find no difference between samples from one
  distribution, and catch a tail regression that leaves the median unchanged.

---

- **`0.1.0-F2` — `parallax frames <log>` summarises a frame log from the Vulkan
  layer.** **Now:** for each swapchain it prints the number of intervals between
  present calls and the median, p95, p99 and p99.9 of those intervals, after
  discarding the first 2 s of the log. A quantile is printed only with enough
  intervals to support it (20 for p95, 100 for p99, 1000 for p99.9). When the
  layer dropped any records it prints no quantiles at all, since a gap would read
  as a stutter, and when the log has no footer (the application exited without
  destroying its device) it warns that the drop count is unknown. It never
  reports an average frame rate.

---

- **`0.1.0-F3` — a Vulkan layer logs when any Vulkan application presents each
  frame.** **Now:** `make layer-run APP="vkcube --c 2000"` runs an application
  with the layer, which timestamps every successful present call and changes
  nothing else; nothing is installed system-wide. Each device writes one JSON
  Lines log to `~/.local/share/parallax/layer/<process>-<pid>-<n>.jsonl`
  (`PARALLAX_LAYER_DIR` overrides it), in format version 1. Swapchains are
  numbered per device at creation, because drivers reuse a handle after a
  resize. The layer never crashes, blocks or alters its host: records go through
  a bounded queue and are dropped and counted rather than waited for, a thread
  with all signals blocked opens the log, writes it and prints any warning, and
  a destroyed device waits at most 1 s for its log to finish. It sees Vulkan
  applications only, not OpenGL ones such as `cosmic-comp`. Its tests run with
  no GPU or display, on lavapipe.

## Changed

- **`0.1.0-STD1` — planned work, abandoned ideas and release notes share one ID
  scheme.** **Before:** planned work was a milestone list in `docs/design.md`,
  ideas that had been decided against were scattered through the design, and
  nothing recorded what had shipped. **Now:** `ROADMAP.md` holds planned work
  with a priority, effort and bump tag on each item and a generated summary
  table; `docs/ROADMAP-ABANDONED.md` holds decisions against an idea with their
  reasons and reopen conditions; `docs/release-notes/` holds what shipped, as
  Keep a Changelog entries with `**Before:**` and `**Now:**` parts. One ID
  namespace spans the three. `make check` checks the IDs, the accumulator's
  entries and the table's freshness, and runs the tools' tests. New targets:
  `make next-id TYPE=<B|DEV|DOC|F|Q|STD>`, `make next-bump`, `make roadmap-table`
  and `make roadmap-view SORT=<column>`.
