//! The restore-point manifest shared with sysforge.
//!
//! parallax does not create or apply these — it only reads one to confirm a
//! restore point exists before you downgrade 29 interdependent packages to
//! stock. sysforge owns writing and restoring. The two tools are coupled by
//! this schema and nothing else; neither links the other.
//!
//! See docs/design.md, "Interoperation with sysforge".

use anyhow::{Context, Result};
use std::path::Path;

pub const SCHEMA_VERSION: u32 = 1;

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct SnapshotEntry {
    pub name: String,
    pub version: String,
    pub cache_file: String,
    /// False when this exact version is no longer in the pacman cache — i.e.
    /// the restore point cannot actually be applied. Surfacing this *before*
    /// the experiment is the entire point of reading the manifest.
    pub present: bool,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct Snapshot {
    pub schema: u32,
    pub tag: String,
    pub created: String,
    pub packages: Vec<SnapshotEntry>,
}

impl Snapshot {
    pub fn load(path: &Path) -> Result<Self> {
        let raw = std::fs::read_to_string(path)
            .with_context(|| format!("reading snapshot manifest {}", path.display()))?;
        let snap: Snapshot = serde_json::from_str(&raw).context("parsing snapshot manifest")?;
        anyhow::ensure!(
            snap.schema == SCHEMA_VERSION,
            "unsupported manifest schema {} (expected {})",
            snap.schema,
            SCHEMA_VERSION
        );
        Ok(snap)
    }

    /// Packages the manifest claims but cannot actually restore.
    pub fn unrestorable(&self) -> Vec<&SnapshotEntry> {
        self.packages.iter().filter(|p| !p.present).collect()
    }
}
