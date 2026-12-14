use anyhow::{Context, Result};
use clap::{Parser, Subcommand};
use parallax_bench::layer_log;
use std::path::PathBuf;

#[derive(Parser)]
#[command(
    name = "parallax",
    about = "Provenance-aware A/B runtime measurement for self-built packages",
    version
)]
struct Cli {
    /// Run store location.
    #[arg(long, default_value = "~/.local/share/parallax/runs.sqlite")]
    store: String,

    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Record a labelled run against whatever is currently installed.
    Record {
        /// Label identifying the build under test, e.g. "clang-build" or "stock".
        #[arg(long)]
        label: String,
        #[arg(long, default_value = "vkmark-windowed")]
        scenario: String,
        #[arg(long, default_value_t = 60)]
        duration: u64,
        /// Apps to measure for the "startup" scenario.
        #[arg(long, value_delimiter = ',')]
        apps: Vec<String>,
    },
    /// List recorded runs with their provenance.
    Runs,
    /// Compare two labels and render a verdict.
    Compare {
        baseline: String,
        candidate: String,
        /// Smallest median shift worth reporting, in ms. Should be derived from
        /// observed between-session variance, not guessed.
        #[arg(long, default_value_t = 0.1)]
        noise_floor: f64,
    },
    /// Show what built a package, right now.
    Provenance { package: String },
    /// Show the current environment fingerprint.
    Env,
    /// Summarise a frame log written by the parallax Vulkan layer.
    Frames { log: PathBuf },
}

fn main() -> Result<()> {
    let cli = Cli::parse();
    match cli.command {
        Command::Record { .. } => {
            anyhow::bail!("not yet implemented: see docs/design.md, Milestone 2")
        }
        Command::Runs => anyhow::bail!("not yet implemented: see docs/design.md, Milestone 1"),
        Command::Compare { .. } => {
            anyhow::bail!("not yet implemented: see docs/design.md, Milestone 4")
        }
        Command::Provenance { .. } => {
            anyhow::bail!("not yet implemented: see docs/design.md, Milestone 1")
        }
        Command::Env => anyhow::bail!("not yet implemented: see docs/design.md, Milestone 1"),
        Command::Frames { log } => {
            let text = std::fs::read_to_string(&log)
                .map_err(anyhow::Error::from)
                .and_then(|text| layer_log::report(&layer_log::parse(&text)?))
                .with_context(|| log.display().to_string())?;
            print!("{text}");
            Ok(())
        }
    }
}
