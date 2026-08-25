//! Environment fingerprint.
//!
//! `compare` refuses to render a verdict across differing fingerprints. A Mesa
//! or kernel bump between two runs invalidates the comparison outright, and
//! silently comparing across it would produce a confident wrong answer — the
//! single worst failure mode this tool has.

use anyhow::Result;

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct EnvFingerprint {
    pub kernel: String,
    pub mesa: String,
    pub gpu: String,
    pub driver: String,
    pub governor: String,
    pub mode: String,
    pub refresh_hz: f64,
    pub vrr: bool,
}

impl EnvFingerprint {
    /// Stable hash of the fields that must match for a comparison to be valid.
    pub fn hash(&self) -> String {
        // FNV-1a over the comparison-critical fields. Deliberately excludes
        // load average and thermal state: those are recorded for diagnosis but
        // must not block a comparison, since they never match exactly.
        let joined = format!(
            "{}|{}|{}|{}|{}|{}|{}",
            self.kernel, self.mesa, self.gpu, self.driver, self.mode, self.refresh_hz, self.vrr
        );
        let mut h: u64 = 0xcbf2_9ce4_8422_2325;
        for b in joined.as_bytes() {
            h ^= *b as u64;
            h = h.wrapping_mul(0x0100_0000_01b3);
        }
        format!("{h:016x}")
    }

    pub fn capture() -> Result<Self> {
        anyhow::bail!("not yet implemented: see docs/design.md, Milestone 1")
    }
}
