/// Leaf (ERR-2): a field of the input breaks a rule. `field` names the field
/// (and, when it has several, the reason), so the edge can pick its code;
/// never the value.
///
/// `F` is the closed field enum of each use case (D18): it names only the
/// fields that use case refuses.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Validation<F> {
    pub field: F,
}
