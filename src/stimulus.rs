//! Reproducible workload driven at the compositor.
//!
//! Uses vkmark/glmark2 as the stimulus rather than shipping a benchmark: they
//! are mature and deterministic, and we are not benchmarking them — we are
//! benchmarking how `cosmic-comp` presents them.
//!
//! Run **windowed and rate-limited** on purpose. A fullscreen unthrottled
//! benchmark saturates the GPU, so what you would measure is GPU contention
//! rather than compositor efficiency.

use anyhow::Result;

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Scenario {
    VkmarkWindowed,
    Glmark2Windowed,
    Startup,
}

impl Scenario {
    pub fn as_str(&self) -> &'static str {
        match self {
            Scenario::VkmarkWindowed => "vkmark-windowed",
            Scenario::Glmark2Windowed => "glmark2-windowed",
            Scenario::Startup => "startup",
        }
    }
}

pub fn launch(_scenario: Scenario) -> Result<std::process::Child> {
    anyhow::bail!("not yet implemented: see docs/design.md, Milestone 2")
}
