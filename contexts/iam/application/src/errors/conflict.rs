/// Leaf (ERR-2): the input collides with something that already exists.
/// `resource` names what is taken, never the value.
///
/// `R` is the closed resource enum of each use case (D18).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Conflict<R> {
    pub resource: R,
}
