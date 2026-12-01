pub mod application;
pub mod domain;
pub mod infrastructure;

// Temporary (R27): the contract macro names `$crate::testing`, the path it
// keeps in `communities-application`. Goes away with this file.
#[cfg(any(test, feature = "testing"))]
pub use application::testing;
