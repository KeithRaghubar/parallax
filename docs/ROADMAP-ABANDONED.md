# parallax roadmap — abandoned / decided against

Ideas that were considered and **purposely excluded**, with the rationale and,
where one exists, the condition that would reopen them. This is the second half
of `/ROADMAP.md`: that file carries forward-looking work (`## Planned`), this one
carries the decisions not to do something.

An entry lives here so the reasoning survives the decision: the common failure
is re-proposing a rejected idea because nothing recorded why it was rejected.
Each entry therefore states what it would have done, why it was dropped, and
what would have to change for it to come back.

**Abandoned IDs stay spent.** They share one namespace with planned and shipped
items, and `make next-id` reads this file too, so a retired number is never
handed out twice. An ID may appear in `/ROADMAP.md` **or** here, never both;
`make check` enforces that.

Entries carry no `*Priority · Effort · Bump*` tag and are not in the generated
table. Otherwise they follow `/ROADMAP.md`'s conventions: each opens
``- **`<ID>` — <title sentence> — decided against <date>.**`` and is separated
from its neighbour by a `---` rule. Ordering here is **newest decision first**,
not ascending ID order: these are decisions, and the most recent reasoning is the
one a reader is usually checking against.

---

- **`0.1.0-F16` — the first driver-work project is Nova, the Rust kernel driver
  for NVIDIA GPUs — decided against 2026-12-14.** Asked whether parallax could
  go past measuring frame performance into affecting it, three ways into driver
  work in Rust were weighed: a Vulkan layer, patches to NVK's Rust shader
  compiler, and Nova. Nova offers kernel and firmware experience, but it is the
  hardest to debug and gives parallax nothing to measure for a long time. The
  Vulkan layer was picked; NVK compiler work stays planned as `0.1.0-Q1`.
  **Reopen if** the goal shifts to kernel work specifically, or Nova reaches the
  point of rendering on this GPU so a change to it can be measured.

---

- **`0.1.0-F12` — parallax installs or swaps the builds it compares — decided
  against 2026-08-25.** Recording both builds unattended would mean installing
  the stock packages, recording, then reinstalling the local builds. parallax
  never installs, downgrades or removes a package: downgrading 29
  interdependent COSMIC packages can leave a session that will not start, and a
  measuring tool that can break the desktop it measures cannot be trusted to run
  unattended. Swapping builds is a manual step, with sysforge's restore-point
  manifest as the way back. **Reopen: never.** This is a hard boundary, not a
  current limitation.

---

- **`0.1.0-F13` — scripted input drives the applications under test — decided
  against 2026-08-25.** Synthetic input through `uinput` would let parallax
  measure interactive paths (scrolling, dragging, typing). It is large and
  fragile: timing, focus and layout differ from run to run, which adds exactly
  the variance the statistics are trying to see through. The stimulus is a
  windowed, rate-limited benchmark instead. **Reopen if** a regression shows up
  only under interaction and a benchmark cannot reproduce it.

---

- **`0.1.0-F14` — parallax benchmarks CPU-bound libraries — decided against
  2026-08-25.** Locally built libraries such as `opus` and `harfbuzz` could be
  timed the same way, stock against local. They share almost nothing with the
  graphics path beyond the run store, and a library benchmark is a different
  tool. **Reopen if** a library regression needs the same A/B statistics, as a
  separate component that reuses the store and `stats`.

---

- **`0.1.0-F15` — parallax reports average FPS — decided against 2026-08-25.**
  The number most frame-timing tools lead with. An average hides exactly what
  matters: a build at 240 fps that stutters every 300 frames scores better than
  a solid 165 fps build while feeling worse. parallax reports the distribution
  (median, p99, p99.9) and effect sizes in milliseconds instead. **Reopen:
  never.**
