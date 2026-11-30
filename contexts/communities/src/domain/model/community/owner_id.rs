use crate::domain::errors::invalid_owner_id::InvalidOwnerId;
use std::str::FromStr;
use uuid::Uuid;

/// Who owns a community, in this context's own terms (HEX-1). It is the
/// subject of the verified identity; `communities` does not know `iam`'s
/// `AccountId`.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct OwnerId(Uuid);

impl FromStr for OwnerId {
    type Err = InvalidOwnerId;

    fn from_str(value: &str) -> Result<Self, InvalidOwnerId> {
        let uuid = Uuid::parse_str(value).map_err(|_| InvalidOwnerId::WrongFormat)?;
        if uuid.is_nil() {
            return Err(InvalidOwnerId::Nil);
        }
        Ok(Self(uuid))
    }
}

impl OwnerId {
    pub fn as_uuid(&self) -> &Uuid {
        &self.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const VALID: &str = "6f1c2a4e-8b3d-4c5e-9f7a-1b2c3d4e5f60";

    #[test]
    fn owner_id_accepts_a_uuid() {
        let owner_id = OwnerId::from_str(VALID).expect("a non-nil UUID is an owner id");

        assert_eq!(owner_id.as_uuid().to_string(), VALID);
    }

    #[test]
    fn owner_id_accepts_uppercase_as_the_same_owner() {
        let upper = OwnerId::from_str(&VALID.to_ascii_uppercase())
            .expect("the uppercase form is an owner id");

        assert_eq!(
            upper,
            OwnerId::from_str(VALID).expect("a non-nil UUID is an owner id")
        );
    }

    #[test]
    fn owner_id_rejects_a_short_group() {
        assert_eq!(
            OwnerId::from_str("6f1c2a4-8b3d-4c5e-9f7a-1b2c3d4e5f60"),
            Err(InvalidOwnerId::WrongFormat)
        );
    }

    #[test]
    fn owner_id_rejects_a_non_hexadecimal_character() {
        assert_eq!(
            OwnerId::from_str("6f1c2a4e-8b3d-4c5e-9f7a-1b2c3d4e5f6g"),
            Err(InvalidOwnerId::WrongFormat)
        );
    }

    #[test]
    fn owner_id_rejects_hyphens_out_of_place() {
        assert_eq!(
            OwnerId::from_str("6f1c2a4e8-b3d-4c5e-9f7a-1b2c3d4e5f60"),
            Err(InvalidOwnerId::WrongFormat)
        );
    }

    #[test]
    fn owner_id_rejects_non_uuid() {
        assert_eq!(
            OwnerId::from_str("not-a-uuid"),
            Err(InvalidOwnerId::WrongFormat)
        );
    }

    #[test]
    fn owner_id_rejects_nil() {
        assert_eq!(
            OwnerId::from_str("00000000-0000-0000-0000-000000000000"),
            Err(InvalidOwnerId::Nil)
        );
    }
}
