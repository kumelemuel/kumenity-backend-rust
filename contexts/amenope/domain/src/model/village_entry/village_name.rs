use super::super::super::errors::invalid_village_name::InvalidVillageName;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct VillageName(String);

impl VillageName {
    pub fn new(value: String) -> Result<Self, InvalidVillageName> {
        let trimmed = value.trim();

        if trimmed.is_empty() {
            return Err(InvalidVillageName);
        }

        let length = trimmed.chars().count();
        if !(5..=64).contains(&length) {
            return Err(InvalidVillageName);
        }

        Ok(Self(trimmed.to_string()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn creates_valid_community_name() {
        let village_name = VillageName::new("Community Name".to_string());

        assert!(village_name.is_ok());
        assert_eq!(village_name.unwrap().as_str(), "Community Name");
    }

    #[test]
    fn trims_whitespace() {
        let village_name = VillageName::new("  Community Name  ".to_string()).unwrap();

        assert_eq!(village_name.as_str(), "Community Name");
    }

    #[test]
    fn rejects_empty_community_name() {
        let result = VillageName::new("   ".to_string());

        assert_eq!(result, Err(InvalidVillageName));
    }

    #[test]
    fn rejects_too_short_community_name() {
        let result = VillageName::new("abcd".to_string());

        assert_eq!(result, Err(InvalidVillageName));
    }

    #[test]
    fn rejects_too_long_community_name() {
        let value = "a".repeat(65);
        let result = VillageName::new(value);

        assert_eq!(result, Err(InvalidVillageName));
    }

    #[test]
    fn rejects_community_name_of_4_multibyte_characters() {
        // 4 characters, 6 bytes: the minimum counts characters.
        let result = VillageName::new("ñañu".to_string());

        assert_eq!(result, Err(InvalidVillageName));
    }

    #[test]
    fn accepts_community_name_of_64_accented_characters() {
        // 64 characters, 128 bytes: the limit counts characters.
        let value = "á".repeat(64);

        let village_name = VillageName::new(value.clone());

        assert_eq!(village_name.map(|n| n.as_str().to_string()), Ok(value));
    }

    #[test]
    fn community_names_with_same_value_are_equal() {
        let u1 = VillageName::new("Community Name".to_string()).unwrap();
        let u2 = VillageName::new("Community Name".to_string()).unwrap();

        assert_eq!(u1, u2);
    }
}
