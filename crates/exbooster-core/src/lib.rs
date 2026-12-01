pub mod cleaner;
pub mod fsutil;
pub mod gamemode;
pub mod hardware;
pub mod os;
pub mod settings;
pub mod snapshot;
pub mod telemetry;
pub mod tweaks;
mod error;

pub use error::{CoreError, Result};
