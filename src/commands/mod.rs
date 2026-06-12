//! CLI subcommand implementations.
//!
//! | Module | CLI | Description |
//! |--------|-----|-------------|
//! | [`serve`] | `lynx serve` | Start all services |
//! | [`instance`] | — | PID file / single-instance guard |
//! | [`status`] | `lynx status` | Check PID file |
//! | [`stop`] | `lynx stop` | Send SIGTERM |

pub mod instance;
pub mod serve;
pub mod status;
pub mod stop;
