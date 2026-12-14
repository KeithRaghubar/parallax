# Vulkan Layer (First Version) Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** A Vulkan layer that logs when an unmodified application presents each frame, and a `parallax frames` command that summarises the log.

**Architecture:** `layer/` is a new `cdylib` crate that forwards every Vulkan call and timestamps `vkQueuePresentKHR`; a background thread writes JSON lines. `parallax-bench` reads that file. The crates share only the file format, pinned by one fixture both test against.

**Tech Stack:** Rust 2021, `ash` 0.38, `libc`, `serde`/`serde_json`; lavapipe (`vulkan-swrast`) for tests.

**Spec:** `docs/superpowers/specs/2026-12-14-vulkan-layer-design.md`

## Global Constraints

- The layer must never crash, block, or alter the host application.
- Neither crate depends on the other, including as a dev-dependency.
- Output is labelled `present-call interval`, never "presentation time" or FPS.
- Discard the first 2 seconds. Report each swapchain separately.
- A dropped count above zero means no quantiles are printed.
- Nothing is installed system-wide.
- Do not implement or alter existing `bail!` stubs.
- Run tests through Make. `make check` must exit 0 at the end of every task.
- Work on branch `vulkan-layer`, never `main`. Do not push.
- Commit messages end with `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`.

## Review Focus

1. **Application killed mid-run:** the log still reads, with a warning that the dropped count is unknown (Tasks 1, 4).
2. **Window resized, so the swapchain is replaced:** reported separately, without discarding another 2 seconds (Task 1).
3. **Run too short for the warmup or for a tail quantile:** a plain message, never `NaN` or a p99.9 from 50 frames (Task 1).
4. **Log directory unset or unwritable:** the application runs normally (Task 4).
5. **Application creates more than one device:** one file each, no crash (Task 4).

## Log format, version 1

`tests/data/layer-log-v1.jsonl`, exactly, with a newline after every line:

```json
{"kind":"header","version":1,"process":"vkcube","pid":4242,"device":"Test GPU","driver_version":7}
{"kind":"frame","swapchain":10,"t_ns":1000000000}
{"kind":"frame","swapchain":10,"t_ns":1016000000}
{"kind":"end","dropped":0}
```

`driver_version` is the raw `VkPhysicalDeviceProperties::driverVersion`.

---

### Task 1: Read and summarise logs

**Files:**
- Create: `src/layer_log.rs`, `tests/layer_log.rs`, `tests/data/layer-log-v1.jsonl`
- Modify: `src/lib.rs`, `src/main.rs`

**Interfaces:**
- Consumes: `stats::quantile(&[f64], f64) -> f64`
- Produces:
  - `struct Header { version: u32, process: String, pid: u32, device: String, driver_version: u32 }`
  - `struct FrameRecord { swapchain: u64, t_ns: u64 }`
  - `struct LayerLog { header: Header, frames: Vec<FrameRecord>, dropped: Option<u64> }`
  - `struct SwapchainIntervals { swapchain: u64, intervals_ms: Vec<f64> }`
  - `fn parse(text: &str) -> anyhow::Result<LayerLog>`
  - `fn present_call_intervals(log: &LayerLog, warmup_secs: f64) -> Vec<SwapchainIntervals>`
  - `fn report(log: &LayerLog) -> anyhow::Result<String>`

- [ ] **Step 1: Create the branch and commit the approved documents**

```bash
git switch -c vulkan-layer
git add docs/superpowers && git commit -m "Add Vulkan layer design and plan"
```

- [ ] **Step 2: Add the fixture and write failing tests**

| Test | Asserts |
|---|---|
| `parses_v1_fixture` | process `vkcube`, two frames, `dropped == Some(0)`; with warmup 0.0, one swapchain with intervals `[16.0]` |
| `killed_app_log_is_readable` | fixture without its last line, plus a trailing `{"kind":"fra` with no newline, gives two frames and `dropped == None` |
| `corrupt_middle_line_is_an_error` | `garbage\n` between frames gives an error naming line 3 |
| `unknown_version_is_an_error` | `"version":2` gives an error containing `version 2` |
| `warmup_runs_once_from_first_frame_in_log` | swapchain 1 at 0, 1, 2, 3 s and swapchain 2 at 4, 5 s, warmup 2.0: intervals `[1000.0]` for each |
| `interleaved_swapchains_stay_separate` | alternating frames from two swapchains, each 10 ms apart, give only 10.0 ms intervals |
| `report_refuses_when_frames_dropped` | `dropped: Some(3)` gives an error containing `3` and `dropped` |
| `report_warns_when_drop_count_unknown` | `dropped: None` gives text containing `dropped count unknown` |
| `short_run_says_so` | one second of frames gives text containing `not enough frames` and not `NaN` |
| `report_omits_unsupported_tail` | 500 intervals: has `p99 ` and shows `p99.9` as `needs 1000 frames`; 1000 intervals: numeric p99.9 |
| `report_is_labelled` | contains `present-call interval`; does not contain `fps` in any case |

- [ ] **Step 3: Confirm they fail**

Run: `make test ARGS="--test layer_log"`. Expected: compile error, `layer_log` not found.

- [ ] **Step 4: Implement `src/layer_log.rs`**

Only an unterminated final line may be ignored if it does not parse. The warmup cutoff is the log's first frame plus `warmup_secs`; keep an interval when the frame that *starts* it is at or past the cutoff. List swapchains in order of first appearance. `report` uses a 2.0 s warmup and prints interval count, median, p95, p99 and p99.9. p95 needs 20 intervals, p99 needs 100, p99.9 needs 1000.

- [ ] **Step 5: Add the `Frames { log: PathBuf }` subcommand**

It reads the file, prints `report`, and adds the path to any error.

- [ ] **Step 6: Verify and commit**

Run: `make check`. Expected: exit 0.
Run: `cargo run -- frames tests/data/layer-log-v1.jsonl`. Expected: `not enough frames`, exit 0.

```bash
git add src tests && git commit -m "Add layer log reader and frames command"
```

---

### Task 2: Layer crate and recorder

**Files:**
- Create: `layer/Cargo.toml`, `layer/src/lib.rs`, `layer/src/recorder.rs`
- Modify: `Cargo.toml`, `Makefile`, `Cargo.lock`

**Interfaces:**
- Consumes: the log format and fixture above
- Produces:
  - `struct DeviceInfo { process: String, pid: u32, device: String, driver_version: u32 }`
  - `struct Frame { swapchain: u64, t_ns: u64 }`
  - `Recorder::start(dir: &Path, info: DeviceInfo) -> std::io::Result<Recorder>`
  - `Recorder::offer(&self, frame: Frame)`: never blocks
  - `Recorder::finish(self)`: waits at most 1 second
  - `fn now_ns() -> u64`: `CLOCK_MONOTONIC` through `libc::clock_gettime`

- [ ] **Step 1: Add the workspace member**

Root `Cargo.toml` gains `[workspace]` with `members = ["layer"]` and `default-members = [".", "layer"]`, so plain cargo commands cover both crates and `-p` still selects one. The crate is `parallax-layer`, licence and `rust-version` as the root, `crate-type = ["cdylib"]`. Dependencies: `ash` 0.38 with `default-features = false, features = ["std"]`, `libc`, `serde` with `derive`, `serde_json`. Dev-dependencies: `ash` with `["std", "loaded"]`, `tempfile`.

In the Makefile, only formatting changes: `cargo fmt` gains `--all` in `fmt` and `check`. Do not add `--workspace`; it conflicts with `ARGS="-p ..."`. Declare modules `pub` in `layer/src/lib.rs`, so the not-yet-used recorder does not trip the dead-code lint.

- [ ] **Step 2: Write failing unit tests in `recorder.rs`**

The writer thread takes `impl Write + Send + 'static` through a private constructor, so tests can supply a slow or failing writer.

| Test | Asserts |
|---|---|
| `writes_v1_fixture` | the fixture's values produce the fixture byte for byte |
| `slow_writer_never_blocks_offer` | writer blocked, queue capacity 4, 100 offers: all return within 100 ms total; once released, frames written + footer `dropped` == 100 |
| `finish_is_bounded` | writer blocked forever: `finish` returns in under 2 s |
| `write_error_disables_recording` | failing writer: later `offer` and `finish` do not panic |
| `flushes_without_finish` | an offered frame is readable from the file within 2 s, recorder still alive |
| `existing_file_is_not_overwritten` | two recorders with the same `DeviceInfo` create two files |
| `process_name_is_sanitised` | `a/b c` gives a file inside `dir` whose name starts with `a_b_c` |

- [ ] **Step 3: Confirm they fail**

Run: `make test ARGS="-p parallax-layer"`. Expected: compile error.

- [ ] **Step 4: Implement `recorder.rs`**

Use `std::sync::mpsc::sync_channel` with capacity 4096 and `try_send`; count failures in an atomic. The thread uses `recv_timeout` so it flushes at least once a second. Files are `<process>-<pid>-<n>.jsonl`, opened with `create_new`, increasing `n` from 0 on collision; create `dir` if missing. Replace characters outside `[A-Za-z0-9._-]` with `_`. After the first write error, print one `parallax-layer:` line to stderr and write nothing more, including the footer.

- [ ] **Step 5: Verify and commit**

Run: `make check`. Expected: exit 0, with tests from both crates listed.

```bash
git add Cargo.toml Cargo.lock Makefile layer && git commit -m "Add parallax-layer crate with non-blocking frame recorder"
```

---

### Task 3: Load into an application and forward everything

**Files:**
- Create: `layer/src/loader.rs`, `layer/src/dispatch.rs`, `layer/tests/headless.rs`, `layer/tests/common/mod.rs`
- Modify: `layer/src/lib.rs`

**Interfaces:**
- Produces:
  - Exported symbol `vkNegotiateLoaderLayerInterfaceVersion`
  - `loader.rs`: `#[repr(C)]` versions of `VkNegotiateLayerInterface`, `VkLayerInstanceCreateInfo`, `VkLayerInstanceLink`, `VkLayerDeviceCreateInfo`, `VkLayerDeviceLink`, matching `/usr/include/vulkan/vk_layer.h`. `ash` provides the two `LOADER_*_CREATE_INFO` constants but not these structs.
  - `dispatch.rs`: `InstanceData` and `DeviceData` tables keyed by dispatch key, holding the next layer's function pointers. `DeviceData` has `recorder: Option<Recorder>`, always `None` in this task.
  - `common::run_presenter(opts: &PresenterOpts) -> std::process::Output`, with `PresenterOpts { frames: u32, pause_at: Option<u32>, devices: u32, log_dir: Option<PathBuf>, kill_self: bool }`

- [ ] **Step 1: Write the test harness**

The test binary runs itself as the application. `run_presenter` spawns `current_exe()` with `--exact presenter_child --nocapture` and passes options as `PARALLAX_TEST_*` variables. `presenter_child` is a `#[test]` that returns at once when those are unset.

The child creates a headless surface and FIFO swapchain, then per frame: acquires with a fence, waits, transitions the image to `PRESENT_SRC_KHR`, submits, and presents. `pause_at` sleeps 50 ms before that frame. `devices` repeats the whole sequence, one device after another. `kill_self` raises `SIGKILL` 1.5 s after the last frame. On success it prints `presented <n>`.

Environment for the child:

- `VK_DRIVER_FILES`: `/usr/share/vulkan/icd.d/lvp_icd.json`, or `PARALLAX_TEST_ICD`. If the file is missing, panic with `lavapipe not found: install vulkan-swrast`.
- `VK_LOADER_LAYERS_DISABLE=~implicit~`, so overlays cannot interfere.
- `VK_ADD_LAYER_PATH`: a temporary directory with a generated manifest.
- `VK_INSTANCE_LAYERS=VK_LAYER_PARALLAX_frames`
- `PARALLAX_LAYER_DIR`: `log_dir`, or removed when `None`.

The manifest needs the `.so` path. **Do not derive it from `current_exe()`**: the installed nightly cargo puts test binaries and libraries in separate hashed directories (checked 2026-12-14). Run `env!("CARGO") build -p parallax-layer --message-format=json` once and take the `.so` from the `compiler-artifact` message.

- [ ] **Step 2: Write the failing test**

`app_runs_unchanged_with_layer`: 30 frames, no log directory. The child succeeds and prints `presented 30`. The child also asserts that `vkEnumerateInstanceLayerProperties` lists `VK_LAYER_PARALLAX_frames`, and that `/proc/self/maps` contains `libparallax_layer.so` after instance creation, so the test cannot pass without the layer.

Run: `make test ARGS="-p parallax-layer --test headless"`. Expected: FAIL, the layer exports no negotiate function.

- [ ] **Step 3: Implement the loader interface**

- **Negotiate:** accept interface version 2 or higher and reply 2; return `ERROR_INITIALIZATION_FAILED` for lower. Set `pfnGetPhysicalDeviceProcAddr` to null.
- **Create instance/device:** find the `pNext` entry with the matching `LOADER_*_CREATE_INFO` type *and* `function == VK_LAYER_LINK_INFO`. Save the next pointers, **advance `pLayerInfo` to its `pNext` before calling down**, then call the next create function. Return its error unchanged; store data only on success. No link entry: `ERROR_INITIALIZATION_FAILED`.
- **Dispatch key:** the first pointer-sized word the handle points to. An instance shares it with its physical devices, and a device with its queues, so queue creation need not be intercepted.
- **GetInstanceProcAddr:** return our function for intercepted names, including with a null instance for `vkCreateInstance`; otherwise ask the next layer, or return null when there is no instance.
- **GetDeviceProcAddr:** the same, but return our `vkQueuePresentKHR` only if the next layer returns non-null for it.
- **Destroy:** remove the table entry before calling down. Accept null handles.

Tables are `RwLock<HashMap<usize, Arc<_>>>`. Recover from poisoning with `into_inner`. Hold no lock while calling down. `vkQueuePresentKHR` only forwards in this task.

- [ ] **Step 4: Verify and commit**

Run: `make check`. Expected: exit 0.

```bash
git add layer && git commit -m "Load as a Vulkan layer and forward all calls"
```

---

### Task 4: Record presents

**Files:**
- Modify: `layer/src/lib.rs`, `layer/src/dispatch.rs`, `layer/tests/headless.rs`

**Interfaces:**
- Consumes: everything Tasks 2 and 3 produce
- Produces: a working layer that writes version 1 logs

- [ ] **Step 1: Write failing tests in `headless.rs`**

| Test | Asserts |
|---|---|
| `logs_every_present` | 120 frames: one file, 120 frame lines with one swapchain, increasing `t_ns`, footer `dropped` 0, header device contains `llvmpipe` |
| `planted_pause_is_visible` | 60 frames, `pause_at: Some(30)`: the interval ending at frame index 30 is at least 50 ms and is the longest |
| `killed_app_leaves_readable_log` | `kill_self`, 30 frames: 30 frame lines, no footer |
| `two_devices_two_logs` | `devices: 2`, 10 frames: two files with 10 frames each |
| `unwritable_dir_does_not_affect_app` | `log_dir` is a path beneath a regular file: child succeeds, stderr has exactly one `parallax-layer:` line |
| `no_dir_means_no_recording` | `log_dir: None`: child succeeds, stderr has no `parallax-layer:` line |

Run: `make test ARGS="-p parallax-layer --test headless"`. Expected: every test except `no_dir_means_no_recording` fails.

- [ ] **Step 2: Start and stop the recorder with the device**

In `vkCreateDevice`, when `PARALLAX_LAYER_DIR` is set and non-empty, build `DeviceInfo` from `vkGetPhysicalDeviceProperties` and `/proc/self/comm`, then start the recorder. On error, print one stderr line and continue with `None`. In `vkDestroyDevice`, call `finish` before calling down.

- [ ] **Step 3: Record in `vkQueuePresentKHR`**

Read `now_ns()` first, offer one `Frame` per entry in `pSwapchains`, then call down and return its result unchanged. Put only our recording code inside `catch_unwind`; the forwarded call always happens.

- [ ] **Step 4: Verify and commit**

Run: `make check`, then `make test ARGS="-p parallax-layer --test headless"` five times to expose flakiness. Expected: all pass.

```bash
git add layer && git commit -m "Record present calls per swapchain"
```

---

### Task 5: Run it on real applications, and document it

**Files:**
- Create: `layer/manifest/VkLayer_PARALLAX_frames.json`
- Modify: `Makefile`, `README.md`, `CLAUDE.md`, `docs/design.md`

- [ ] **Step 1: Add the manifest and `make layer-run`**

The manifest has name `VK_LAYER_PARALLAX_frames`, type `GLOBAL`, `file_format_version` `1.2.0`, `api_version` `1.4.303`, and `library_path` `../../target/release/libparallax_layer.so`, which the loader resolves relative to the manifest.

`layer-run` builds the release layer, then runs `$(APP)` with absolute `VK_ADD_LAYER_PATH`, `VK_INSTANCE_LAYERS=$(LAYERS)` and `PARALLAX_LAYER_DIR`. Defaults, all overridable: `APP ?= vkcube`, `LAYERS ?= VK_LAYER_PARALLAX_frames`, `PARALLAX_LAYER_DIR ?= $(HOME)/.local/share/parallax/layer`.

- [ ] **Step 2: Check it on the RTX 5070 (needs the desktop session)**

1. `make layer-run APP="vkcube --c 2000"` runs normally and leaves one log.
2. `cargo run -- frames <that log>` prints all four quantiles. With vsync on, the median should be close to the display's refresh interval; report the actual numbers.
3. Run `vkcube --c 300` with only `VK_LAYER_KHRONOS_validation`, then with `LAYERS=VK_LAYER_PARALLAX_frames:VK_LAYER_KHRONOS_validation`. The second must show no message absent from the first.

If no display is available, say this step was not done. Do not mark it complete.

- [ ] **Step 3: Update the documents**

- `README.md`: how to run the layer and read a log, and what a present-call interval is not.
- `CLAUDE.md`: add `make layer-run`; list the layer and `layer_log` as implemented; add the file-format-only rule and the rule against comparing present-call intervals with probe timestamps.
- `docs/design.md`: add the layer as a second frame source, linking to the spec. Leave the existing milestones unchanged.

- [ ] **Step 4: Verify and commit**

Run: `make check`. Expected: exit 0.

```bash
git add Makefile README.md CLAUDE.md docs layer && git commit -m "Add layer-run target and document the Vulkan layer"
```
