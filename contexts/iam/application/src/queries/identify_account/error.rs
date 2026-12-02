use super::super::super::errors::not_found::NotFound;

/// Closed error contract (ERR-2): the only leaf this use case produces.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IdentifyAccountError {
    NotFound(NotFound<IdentifyAccountResource>),
}

/// What identify requires and may not find (ERR-2, D18).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IdentifyAccountResource {
    Account,
}

impl From<NotFound<IdentifyAccountResource>> for IdentifyAccountError {
    fn from(leaf: NotFound<IdentifyAccountResource>) -> Self {
        Self::NotFound(leaf)
    }
}
