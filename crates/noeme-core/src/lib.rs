//! Types communs de Noème (cahier des charges, « Structures de données »).

pub mod config;
pub mod counts;
pub mod error;
pub mod hash;
pub mod types;

pub use config::Config;
pub use counts::SparseCounts;
pub use error::{Error, Result};
pub use types::*;
