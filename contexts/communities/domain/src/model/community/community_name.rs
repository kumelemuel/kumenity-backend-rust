use super::super::super::errors::invalid_community_name::InvalidCommunityName;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct CommunityName(String);

impl CommunityName {
    pub fn new(value: String) -> Result<Self, InvalidCommunityName> {
        let trimmed = value.trim();

        if trimmed.is_empty() {
            return Err(InvalidCommunityName);
        }

        let length = trimmed.chars().count();
        if !(5..=64).contains(&length) {
            return Err(InvalidCommunityName);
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
        let community_name = CommunityName::new("Community Name".to_string());

        assert!(community_name.is_ok());
        assert_eq!(community_name.unwrap().as_str(), "Community Name");
    }

    #[test]
    fn trims_whitespace() {
        let community_name = CommunityName::new("  Community Name  ".to_string()).unwrap();

        assert_eq!(community_name.as_str(), "Community Name");
    }

    #[test]
    fn rejects_empty_community_name() {
        let result = CommunityName::new("   ".to_string());

        assert_eq!(result, Err(InvalidCommunityName));
    }

    #[test]
    fn rejects_too_short_community_name() {
        let result = CommunityName::new("abcd".to_string());

        assert_eq!(result, Err(InvalidCommunityName));
    }

    #[test]
    fn rejects_too_long_community_name() {
        let value = "a".repeat(65);
        let result = CommunityName::new(value);

        assert_eq!(result, Err(InvalidCommunityName));
    }

    #[test]
    fn rejects_community_name_of_4_multibyte_characters() {
        // 4 characters, 6 bytes: the minimum counts characters.
        let result = CommunityName::new("ñañu".to_string());

        assert_eq!(result, Err(InvalidCommunityName));
    }

    #[test]
    fn accepts_community_name_of_64_accented_characters() {
        // 64 characters, 128 bytes: the limit counts characters.
        let value = "á".repeat(64);

        let community_name = CommunityName::new(value.clone());

        assert_eq!(community_name.map(|n| n.as_str().to_string()), Ok(value));
    }

    #[test]
    fn community_names_with_same_value_are_equal() {
        let u1 = CommunityName::new("Community Name".to_string()).unwrap();
        let u2 = CommunityName::new("Community Name".to_string()).unwrap();

        assert_eq!(u1, u2);
    }
}
