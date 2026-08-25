//! Wayland presentation-time probe.
//!
//! Binds `wp_presentation` (v2, CLOCK_MONOTONIC on this compositor) and records
//! per-frame presentation timestamps, refresh interval and vsync flags.
//!
//! Why a dedicated client rather than an overlay: presentation feedback is
//! delivered per-surface to the *owning* client, so an external observer cannot
//! read another app's frame timing. This probe measures the compositor by
//! presenting its own surface and asking when frames actually landed.
//!
//! Startup latency is a separate mechanism for the same reason — see
//! `toplevel_watch`, which uses `ext_foreign_toplevel_list_v1` to observe other
//! applications' windows being mapped.

use anyhow::Result;

/// One presented frame, as reported by the compositor.
#[derive(Debug, Clone, Copy, serde::Serialize, serde::Deserialize)]
pub struct Frame {
    /// Presentation timestamp, nanoseconds on CLOCK_MONOTONIC.
    pub presented_ns: u64,
    /// Compositor-reported refresh interval in nanoseconds.
    pub refresh_ns: u32,
    /// Frame was completed by hardware (vs. a software path).
    pub hw_completion: bool,
    /// Frame was presented on a vsync boundary.
    pub vsync: bool,
}

/// Frame intervals in milliseconds, which is what the stats layer consumes.
pub fn intervals_ms(frames: &[Frame]) -> Vec<f64> {
    frames
        .windows(2)
        .map(|w| (w[1].presented_ns.saturating_sub(w[0].presented_ns)) as f64 / 1e6)
        .collect()
}

/// Drop frames recorded during the warmup window.
///
/// Shader-cache population and GPU clock ramp make early frames systematically
/// unrepresentative, and — critically — unrepresentative *differently* between
/// a cold and warm run, which would show up as a fake build difference.
pub fn discard_warmup(frames: &[Frame], warmup_secs: f64) -> &[Frame] {
    let Some(first) = frames.first() else {
        return frames;
    };
    let cutoff = first.presented_ns + (warmup_secs * 1e9) as u64;
    let idx = frames.partition_point(|f| f.presented_ns < cutoff);
    &frames[idx..]
}

pub fn record(_duration_secs: u64) -> Result<Vec<Frame>> {
    anyhow::bail!("not yet implemented: see docs/design.md, Milestone 2")
}

pub fn toplevel_watch(_app: &str) -> Result<f64> {
    anyhow::bail!("not yet implemented: see docs/design.md, Milestone 3")
}
