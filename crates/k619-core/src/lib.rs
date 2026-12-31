//! K619 configuration codecs. No operating system or device dependencies.
pub mod keys;
pub mod library;
pub mod macros;
mod profile;
pub mod report;
pub use profile::*;
pub type Result<T> = std::result::Result<T, String>;
