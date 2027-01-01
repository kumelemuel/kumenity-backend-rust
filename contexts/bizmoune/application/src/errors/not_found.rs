/// Leaf (ERR-2): something the use case requires does not exist. `resource`
/// names what is missing, never the value looked up.
///
/// `R` is the closed resource enum of each use case (D18).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NotFound<R> {
    pub resource: R,
}
