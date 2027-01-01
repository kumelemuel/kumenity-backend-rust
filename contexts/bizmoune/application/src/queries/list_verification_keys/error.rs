/// Closed error contract (ERR-2): listing the keys has no expected error,
/// only the `Fault` of the port (tree B).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ListVerificationKeysError {}
