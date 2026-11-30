/// Leaf (ERR-2): a field of the input breaks a rule. `field` names the field
/// (and, when it carries one, the reason), so the edge can pick its code;
/// never the value.
///
/// `F` is the closed field enum of each use case (D18): it names only the
/// fields that use case refuses, so the edge `fold` has no arm for a field
/// the use case cannot emit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Validation<F> {
    pub field: F,
}
