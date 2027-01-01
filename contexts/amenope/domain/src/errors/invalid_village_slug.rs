use std::fmt;

#[derive(Debug, PartialEq)]
pub struct InvalidVillageSlug;

impl fmt::Display for InvalidVillageSlug {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "invalid community slug")
    }
}
