use std::fmt;

#[derive(Debug, PartialEq)]
pub struct InvalidVillageName;

impl fmt::Display for InvalidVillageName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "invalid community name")
    }
}
