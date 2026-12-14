# Vulkan layer, first version: design

*Status: approved, 2026-12-14.*

Items marked **(call)** are proposals made while writing this, not decisions
Keith has made.

## Why

Keith wants to learn driver work through a Rust project with some practical use.
There is no deadline and no personal performance problem to solve. The idea began
with a friend suggesting parallax could go past measuring frames to affecting them.

A Vulkan layer sits between an application and its driver. Building one teaches
the API a driver implements, works on the installed NVIDIA driver, and gives
parallax frame data from inside other Vulkan applications.

## Goal

A layer that loads into an unmodified Vulkan application, records when each frame
is submitted for presentation, and changes nothing else.

Done means:

1. `vkcube` runs normally with the layer enabled and produces a log.
2. `parallax frames <log>` prints median, p95, p99 and p99.9 intervals.
3. An automated test proves the layer works with no GPU or display.
4. `make check` passes.

## Not in this version

- GPU timestamps, frame pacing, or any change to application behaviour.
- Writing to the SQLite store, `record`, or `compare`.
- OpenGL applications. `cosmic-comp` uses OpenGL ES, so compositor measurement
  still needs the Wayland probe in `docs/design.md`.

## Must never happen

- The layer crashes, blocks, or alters the host application.
- Its numbers are presented as something they are not (see "What is measured").

## Approaches considered

| Approach | Trade-off |
|---|---|
| **Vulkan layer (picked)** | Own project, useful on any Vulkan driver, gentle start. Teaches the driver's interface rather than its internals. |
| Patches to NVK's Rust shader compiler | Deeper driver work, but contributions rather than an own project, and needs a switch to nouveau to test on this GPU. Planned as a later step. |
| Nova, the Rust kernel driver | Kernel and firmware experience, but the hardest to debug. |

Picked because it suits the learning goal now, and later provides the GPU timing
needed to judge a compiler patch.

## Design

### Layout

A new workspace member, `layer/`, crate `parallax-layer`, built as a `cdylib`.
The existing package stays at the repository root. Both crates are default
workspace members, so `make check` covers both.

The layer does not depend on `parallax-bench`, and vice versa. They share a file
format only, like the sysforge coupling. This keeps SQLite, clap and Wayland out
of other applications' processes. **(call)**

Vulkan types come from `ash`. The loader's layer-interface structs from
`vk_layer.h` are defined by hand if `ash` does not provide them. **(call)**

### Intercepted calls

`vkNegotiateLoaderLayerInterfaceVersion`, `vkGetInstanceProcAddr`,
`vkGetDeviceProcAddr`, `vkCreateInstance`, `vkDestroyInstance`,
`vkCreateDevice`, `vkDestroyDevice`, `vkQueuePresentKHR`.

Added after the final review: `vkCreateSwapchainKHR` and
`vkCreateSharedSwapchainsKHR`, only to number swapchains. Drivers reuse the handle
of a destroyed swapchain, so logging handles merged separate swapchains after a
resize and reported the time between them as one long interval.

Everything else goes straight to the next layer or driver.

### Data flow

1. `vkQueuePresentKHR` reads `CLOCK_MONOTONIC` on entry.
2. It offers one record per swapchain to a bounded queue, without blocking.
3. It calls the next `vkQueuePresentKHR` and returns that result unchanged.
4. A background thread writes the records, flushing at least once a second.

If the queue is full, the record is dropped and counted. A dropped record would
look like a stutter, so `parallax frames` reports the count and refuses to print
quantiles when it is above zero. **(call)**

### Log format

One file per Vulkan device, in `$PARALLAX_LAYER_DIR`, named with the process name,
PID and a counter. If the variable is unset, nothing is recorded.

JSON lines **(call)**, because it can be inspected by hand:

- header: format version, process name, PID, device name, driver version
- frame: swapchain number (per device, in creation order), timestamp in nanoseconds
- footer: dropped count, written on clean device destruction

A missing footer means the application was killed. The reader accepts the file,
ignores a partial last line, and warns that the dropped count is unknown.

### What is measured

The time between **calls to present**, as seen by the application. This is not
when frames reached the screen, so the output is labelled `present-call interval`
and must not be compared with the Wayland probe's presentation timestamps.

The reader discards the first 2 seconds and reports each swapchain separately.

### Enabling it

An explicit layer, switched on per launch with `VK_ADD_LAYER_PATH` and
`VK_INSTANCE_LAYERS`. A `make layer-run APP="vkcube"` target sets these up.
Nothing is installed system-wide. **(call)**

### Failure handling

Recording failures (unwritable directory, full disk) disable recording, print one
line to stderr, and leave the application running. The log is opened on the
background thread too: a dead network mount could otherwise hang the application,
and a warning to a closed stderr could kill it with SIGPIPE. Panics in the layer's own
recording code are caught before they can cross into C.

## Testing

- **Unit:** log writing and reading, including truncated files, dropped records
  and multiple swapchains.
- **Integration:** a small `ash` program presents a known number of frames to a
  headless swapchain on lavapipe with the layer enabled. The log must contain
  exactly that many frames. A planted 50 ms pause must appear as one long interval.
  If lavapipe is missing, the test fails with a message naming what to install.
- **Manual:** `vkcube` on the RTX 5070, with the validation layer enabled, reports
  no errors that are absent without our layer.

Checked on this machine, 2026-12-14: lavapipe exposes `VK_EXT_headless_surface`
and `VK_KHR_swapchain`; `vkcube` is installed; `vkmark` is not, and is not needed.

## Left to the builder

Module structure, queue implementation, lookup tables for dispatch, and exact
field names.

## Later, each with its own design

1. **GPU timing**, using timestamp queries around submitted work.
2. **Real presentation times**, using `VK_EXT_present_timing`, which the installed
   NVIDIA driver (620.85.02) exposes.
3. **Frame pacing**, in a separate crate, judged by parallax.
4. **An NVK compiler change**, measured with the above. Comparing Mesa builds also
   needs a way to declare Mesa as the thing under test, because the environment
   fingerprint currently rejects runs where it differs.
