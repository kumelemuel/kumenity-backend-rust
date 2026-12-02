pub mod application;
pub mod domain;
pub mod infrastructure;

// Temporary (R28): the contract macros name `$crate::testing`, the path they
// keep in `iam-application`. Goes away with this file.
#[cfg(any(test, feature = "testing"))]
pub use application::testing;
