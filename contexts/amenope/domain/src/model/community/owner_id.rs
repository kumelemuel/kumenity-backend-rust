use super::super::super::errors::invalid_owner_id::InvalidOwnerId;
use std::str::FromStr;

/// Who owns a community, in this context's own terms (HEX-1). It is the
/// subject of the verified identity; `communities` does not know `bizmoune`'s
/// `AccountId`.
///
/// Only the canonical UUID form that bizmoune issues, 8-4-4-4-12 hexadecimal
/// digits with hyphens, in either case, and never the nil UUID (D2 a, D17).
/// It keeps the lowercase form, so both cases are the same owner.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct OwnerId(String);

/// Where the canonical form has its hyphens.
const HYPHENS: [usize; 4] = [8, 13, 18, 23];

impl FromStr for OwnerId {
    type Err = InvalidOwnerId;

    fn from_str(value: &str) -> Result<Self, InvalidOwnerId> {
        let canonical = value.len() == 36
            && value.bytes().enumerate().all(|(index, byte)| {
                if HYPHENS.contains(&index) {
                    byte == b'-'
                } else {
                    byte.is_ascii_hexdigit()
                }
            });
        if !canonical {
            return Err(InvalidOwnerId::WrongFormat);
        }
        if value.bytes().all(|byte| byte == b'0' || byte == b'-') {
            return Err(InvalidOwnerId::Nil);
        }
        Ok(Self(value.to_ascii_lowercase()))
    }
}

impl OwnerId {
    pub fn as_str(&self) -> &str {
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

        assert_eq!(owner_id.as_str(), VALID);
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
    fn owner_id_rejects_trailing_characters() {
        assert_eq!(
            OwnerId::from_str(&format!("{VALID}0")),
            Err(InvalidOwnerId::WrongFormat)
        );
    }

    #[test]
    fn owner_id_rejects_hex_where_a_hyphen_goes() {
        assert_eq!(
            OwnerId::from_str("6f1c2a4e08b3d04c5e09f7a01b2c3d4e5f60"),
            Err(InvalidOwnerId::WrongFormat)
        );
    }

    /// The format is checked before the nil: an empty value is not the nil.
    #[test]
    fn owner_id_rejects_an_empty_value() {
        assert_eq!(OwnerId::from_str(""), Err(InvalidOwnerId::WrongFormat));
    }

    #[test]
    fn owner_id_rejects_hyphens_out_of_place() {
        assert_eq!(
            OwnerId::from_str("6f1c2a4e8-b3d-4c5e-9f7a-1b2c3d4e5f60"),
            Err(InvalidOwnerId::WrongFormat)
        );
    }

    /// D17: only the canonical form, the one bizmoune issues.
    #[test]
    fn owner_id_rejects_the_simple_form() {
        assert_eq!(
            OwnerId::from_str("6f1c2a4e8b3d4c5e9f7a1b2c3d4e5f60"),
            Err(InvalidOwnerId::WrongFormat)
        );
    }

    /// D17.
    #[test]
    fn owner_id_rejects_the_braced_form() {
        assert_eq!(
            OwnerId::from_str("{6f1c2a4e-8b3d-4c5e-9f7a-1b2c3d4e5f60}"),
            Err(InvalidOwnerId::WrongFormat)
        );
    }

    /// D17.
    #[test]
    fn owner_id_rejects_the_urn_form() {
        assert_eq!(
            OwnerId::from_str("urn:uuid:6f1c2a4e-8b3d-4c5e-9f7a-1b2c3d4e5f60"),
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
