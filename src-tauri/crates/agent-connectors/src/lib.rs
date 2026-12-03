//! The process supervisor, private scratch storage and executable selection shared by GU's
//! Apple Foundation Models adapter, image engines and configuration. CLI agent connectors moved
//! to the `alt-ai` package.
mod launch;
pub mod process;
pub mod runtime;

pub use launch::select_executable;
