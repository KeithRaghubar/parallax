//! Reader for the frame log written by the Vulkan layer (`layer/`).
//!
//! The log records when an application *called* present, which is not when the
//! frame reached the screen. These intervals are therefore never interchangeable
//! with the presentation timestamps in `probe`, and are labelled accordingly.
//!
//! The coupling to the layer is this file format only; neither crate depends on
//! the other. `tests/data/layer-log-v1.jsonl` pins the format for both.

use crate::stats::quantile;
use anyhow::{bail, Context, Result};
use serde::Deserialize;
use std::fmt::Write;

const FORMAT_VERSION: u32 = 1;
const WARMUP_SECS: f64 = 2.0;

#[derive(Debug, Clone, Deserialize)]
pub struct Header {
    pub version: u32,
    pub process: String,
    pub pid: u32,
    pub device: String,
    /// Raw `VkPhysicalDeviceProperties::driverVersion`; its encoding is
    /// vendor-specific.
    pub driver_version: u32,
}

#[derive(Debug, Clone, Copy, Deserialize)]
pub struct FrameRecord {
    /// Numbered per device in creation order. Not the Vulkan handle, which
    /// drivers reuse once a swapchain is destroyed.
    pub swapchain: u64,
    /// When present was called, nanoseconds on CLOCK_MONOTONIC.
    pub t_ns: u64,
}

#[derive(Debug, Clone)]
pub struct LayerLog {
    pub header: Header,
    pub frames: Vec<FrameRecord>,
    /// Records the layer discarded rather than block the application. `None`
    /// when the application died before the layer could write the count.
    pub dropped: Option<u64>,
}

#[derive(Debug, Clone)]
pub struct SwapchainIntervals {
    pub swapchain: u64,
    pub intervals_ms: Vec<f64>,
}

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
enum Line {
    Header(Header),
    Frame(FrameRecord),
    End { dropped: u64 },
}

/// Just enough of a header to reject a version before its fields are read.
#[derive(Deserialize)]
struct VersionOnly {
    version: u32,
}

pub fn parse(text: &str) -> Result<LayerLog> {
    let mut header = None;
    let mut frames = Vec::new();
    let mut dropped = None;

    for (i, raw) in text.split_inclusive('\n').enumerate() {
        let number = i + 1;
        if header.is_none() {
            if let Ok(VersionOnly { version }) = serde_json::from_str(raw) {
                if version != FORMAT_VERSION {
                    bail!(
                        "log format version {version} is not supported (expected {FORMAT_VERSION})"
                    );
                }
            }
        }
        let line = match serde_json::from_str(raw) {
            Ok(line) => line,
            // A killed application leaves its final line half-written. Anything
            // else that fails to parse means the series cannot be trusted.
            Err(_) if !raw.ends_with('\n') => break,
            Err(e) => return Err(e).with_context(|| format!("line {number} is corrupt")),
        };
        match line {
            Line::Header(h) if header.is_none() => header = Some(h),
            Line::Header(_) => bail!("line {number}: unexpected second header"),
            _ if header.is_none() => bail!("line {number}: expected a header first"),
            Line::Frame(f) => frames.push(f),
            Line::End { dropped: n } => dropped = Some(n),
        }
    }

    Ok(LayerLog {
        header: header.context("log has no header")?,
        frames,
        dropped,
    })
}

/// Intervals between present calls, per swapchain, in order of first appearance.
///
/// Warmup is measured from the first frame in the log rather than per
/// swapchain: it covers shader compilation and clock ramp, which a resize does
/// not repeat.
pub fn present_call_intervals(log: &LayerLog, warmup_secs: f64) -> Vec<SwapchainIntervals> {
    let Some(first) = log.frames.first() else {
        return Vec::new();
    };
    let cutoff = first.t_ns + (warmup_secs * 1e9) as u64;

    let mut series: Vec<(u64, SwapchainIntervals)> = Vec::new();
    for f in &log.frames {
        match series.iter_mut().find(|(_, s)| s.swapchain == f.swapchain) {
            Some((previous_ns, s)) => {
                if *previous_ns >= cutoff {
                    s.intervals_ms
                        .push(f.t_ns.saturating_sub(*previous_ns) as f64 / 1e6);
                }
                *previous_ns = f.t_ns;
            }
            None => series.push((
                f.t_ns,
                SwapchainIntervals {
                    swapchain: f.swapchain,
                    intervals_ms: Vec::new(),
                },
            )),
        }
    }
    series.into_iter().map(|(_, s)| s).collect()
}

/// Human-readable summary. Fails rather than print quantiles that a dropped
/// record would have corrupted: a missing record looks exactly like a stutter.
pub fn report(log: &LayerLog) -> Result<String> {
    if let Some(n @ 1..) = log.dropped {
        bail!("{n} frame records were dropped while recording; a gap would read as a stutter");
    }

    let h = &log.header;
    let mut out = String::new();
    writeln!(out, "{} (pid {}) on {}", h.process, h.pid, h.device)?;
    writeln!(
        out,
        "present-call interval: time between the application's calls to present, \
         not when frames reached the screen"
    )?;
    if log.dropped.is_none() {
        writeln!(
            out,
            "warning: dropped count unknown (the application did not shut down \
             cleanly), so long intervals may be missing records"
        )?;
    }

    let series = present_call_intervals(log, WARMUP_SECS);
    if series.is_empty() {
        writeln!(out, "not enough frames: none were recorded")?;
    }
    for s in &series {
        let xs = &s.intervals_ms;
        writeln!(out, "\nswapchain {}", s.swapchain)?;
        if xs.is_empty() {
            writeln!(out, "  not enough frames after the {WARMUP_SECS} s warmup")?;
            continue;
        }
        writeln!(out, "  intervals  {}", xs.len())?;
        // A quantile needs at least one sample expected beyond it; with fewer,
        // it is just the maximum under a more authoritative name.
        for (label, q, needed) in [
            ("median", 0.50, 1),
            ("p95", 0.95, 20),
            ("p99", 0.99, 100),
            ("p99.9", 0.999, 1000),
        ] {
            if xs.len() >= needed {
                writeln!(out, "  {label:<9}  {:.3} ms", quantile(xs, q))?;
            } else {
                writeln!(out, "  {label:<9}  needs {needed} frames")?;
            }
        }
    }
    Ok(out)
}
