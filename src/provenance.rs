//! Answers "what actually built this binary, right now".
//!
//! Two independent sources, because neither is sufficient alone:
//!
//!   * pacman's local db: pkgver, and whether the package came from a repo or
//!     was built locally (foreign).
//!   * the ELF `.comment` section: the real toolchain, read from the artifact.
//!
//! The second matters because pacman does NOT retain `.BUILDINFO` in the local
//! db (only desc/files/mtree), so the package database cannot tell you how
//! something was compiled. `.comment` can, and it cannot drift from the binary
//! because it *is* the binary.
//!
//! v0.1 shells out to `pacman` and `readelf`. Swapping in libalpm bindings and
//! a real ELF parser is a contained change behind these signatures.

use anyhow::{Context, Result};
use std::process::Command;

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Origin {
    /// Installed from a configured repository.
    Repo,
    /// Built locally / not present in any repo (pacman's "foreign").
    Foreign,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct Toolchain {
    pub rustc: Option<String>,
    pub cc: Option<String>,
    pub linker: Option<String>,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct PackageState {
    pub name: String,
    pub version: String,
    pub origin: Origin,
    pub toolchain: Toolchain,
}

/// Parse an ELF `.comment` section into its toolchain components.
///
/// Real output on this system looks like:
///   Linker: LLD 22.1.6 (...)
///   GCC: (GNU) 16.2.1 20260810
///   rustc version 1.97.1 (8bab26f4f 2026-07-14)
///
/// Split out as a pure function so it is testable without a binary on disk.
pub fn parse_comment(section: &str) -> Toolchain {
    let find = |needle: &str| {
        section
            .lines()
            .map(str::trim)
            .find(|l| l.contains(needle))
            .map(|l| {
                l.trim_start_matches(|c: char| !c.is_alphanumeric())
                    .to_string()
            })
    };
    Toolchain {
        rustc: find("rustc version"),
        cc: find("GCC:").or_else(|| find("clang version")),
        linker: find("Linker:"),
    }
}

pub fn toolchain_of_binary(path: &str) -> Result<Toolchain> {
    let out = Command::new("readelf")
        .args(["-p", ".comment", path])
        .output()
        .with_context(|| format!("running readelf on {path}"))?;
    Ok(parse_comment(&String::from_utf8_lossy(&out.stdout)))
}

pub fn package_state(_pkgname: &str) -> Result<PackageState> {
    anyhow::bail!("not yet implemented: see docs/design.md, Milestone 1")
}
