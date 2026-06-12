//! Binary entry point for the `lynx` executable.
//!
//! Rust projects can contain both a **library** (`src/lib.rs`) and a **binary**
//! (`src/main.rs`). Most logic lives in the library so it can be documented,
//! tested, and reused.
//!
//! # Subcommand dispatch
//!
//! | Subcommand | Handler |
//! |------------|---------|
//! | `serve` | [`lynx::commands::serve::run`] |
//! | `status` | [`lynx::commands::status::run`] |
//! | `stop` | [`lynx::commands::status::stop`] |

use clap::Parser;
use lynx::cli::{Cli, Commands};

/// Program entry point.
///
/// The `#[tokio::main]` attribute wraps this `async fn` in a tokio runtime.
/// Only the `serve` subcommand needs async; `status` and `stop` are synchronous.
#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let cli = Cli::parse();

    match cli.command {
        Commands::Serve(ref args) => lynx::commands::serve::run(&cli, args).await,
        Commands::Status => {
            lynx::commands::status::run(&cli)?;
            Ok(())
        }
        Commands::Stop => {
            lynx::commands::status::stop(&cli)?;
            Ok(())
        }
    }
}
