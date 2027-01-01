use std::fmt;

/// Why a value is not a `RegistrantId` (D2 a, D17): not a UUID in its
/// canonical form, or the nil UUID.
#[derive(Debug, PartialEq, Eq)]
pub enum InvalidRegistrantId {
    Nil,
    WrongFormat,
}

impl fmt::Display for InvalidRegistrantId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            InvalidRegistrantId::Nil => write!(f, "The account ID is invalid"),
            InvalidRegistrantId::WrongFormat => write!(f, "The account ID format is invalid"),
        }
    }
}
