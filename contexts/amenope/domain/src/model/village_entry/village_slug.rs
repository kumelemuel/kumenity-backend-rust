use super::super::super::errors::invalid_village_slug::InvalidVillageSlug;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct VillageSlug(String);

impl VillageSlug {
    pub fn new(value: String) -> Result<Self, InvalidVillageSlug> {
        let trimmed = value.trim();

        if trimmed.is_empty() {
            return Err(InvalidVillageSlug);
        }

        let length = trimmed.len();
        if !(3..=32).contains(&length) {
            return Err(InvalidVillageSlug);
        }

        let normalized = trimmed.to_ascii_lowercase();

        if !normalized
            .chars()
            .all(|c| c.is_ascii_alphabetic() || c == '-')
        {
            return Err(InvalidVillageSlug);
        }

        if normalized.starts_with('-') || normalized.ends_with('-') {
            return Err(InvalidVillageSlug);
        }

        if normalized.contains("--") {
            return Err(InvalidVillageSlug);
        }

        Ok(Self(normalized.to_string()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn creates_valid_community_slug() {
        let village_slug = VillageSlug::new("John-Doe".to_string());

        assert!(village_slug.is_ok());
        assert_eq!(village_slug.unwrap().as_str(), "john-doe");
    }

    #[test]
    fn trims_whitespace() {
        let village_slug = VillageSlug::new("  alice  ".to_string()).unwrap();

        assert_eq!(village_slug.as_str(), "alice");
    }

    #[test]
    fn rejects_non_alphabetic_community_slug() {
        let result = VillageSlug::new("   ".to_string());
        let result2 = VillageSlug::new("test 123".to_string());
        let result3 = VillageSlug::new("test123".to_string());
        let result4 = VillageSlug::new("test@!%".to_string());

        assert_eq!(result, Err(InvalidVillageSlug));
        assert_eq!(result2, Err(InvalidVillageSlug));
        assert_eq!(result3, Err(InvalidVillageSlug));
        assert_eq!(result4, Err(InvalidVillageSlug));
    }

    #[test]
    fn rejects_double_hyphen_community_slug() {
        let result = VillageSlug::new("test--123".to_string());

        assert_eq!(result, Err(InvalidVillageSlug));
    }

    #[test]
    fn rejects_hyphen_on_start_or_end_community_slug() {
        let result = VillageSlug::new("-test123".to_string());
        let result2 = VillageSlug::new("test123-".to_string());

        assert_eq!(result, Err(InvalidVillageSlug));
        assert_eq!(result2, Err(InvalidVillageSlug));
    }

    #[test]
    fn rejects_too_short_community_slug() {
        let result = VillageSlug::new("ab".to_string());

        assert_eq!(result, Err(InvalidVillageSlug));
    }

    #[test]
    fn rejects_too_long_community_slug() {
        let value = "a".repeat(33);
        let result = VillageSlug::new(value);

        assert_eq!(result, Err(InvalidVillageSlug));
    }

    #[test]
    fn rejects_community_slug_with_spaces() {
        let result = VillageSlug::new("john doe".to_string());

        assert_eq!(result, Err(InvalidVillageSlug));
    }

    #[test]
    fn community_slugs_with_same_value_are_equal() {
        let u1 = VillageSlug::new("bob".to_string()).unwrap();
        let u2 = VillageSlug::new("bob".to_string()).unwrap();

        assert_eq!(u1, u2);
    }
}
