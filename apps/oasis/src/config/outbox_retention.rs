use crate::config::error::ConfigError;
use bizmoune_infrastructure::events::outbox_account_event_dispatcher::DEFAULT_RETENTION;
use std::{num::NonZeroU32, time::Duration};

const VARIABLE: &str = "IDENTITY_OUTBOX_RETENTION_DAYS";

/// How long a processed event stays in the outbox of `bizmoune` before the
/// purge deletes it (`IDENTITY_OUTBOX_RETENTION_DAYS`, D48): whole days,
/// optional, 7 by default. Empty or absent is the default; 0 or anything but
/// a whole number is invalid.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OutboxRetention(Duration);

impl Default for OutboxRetention {
    fn default() -> Self {
        Self(DEFAULT_RETENTION)
    }
}

impl OutboxRetention {
    /// Reads the retention with `var`, which answers the value of a variable.
    pub(crate) fn from_vars(var: impl Fn(&str) -> Option<String>) -> Result<Self, ConfigError> {
        let Some(value) = var(VARIABLE).filter(|value| !value.trim().is_empty()) else {
            return Ok(Self::default());
        };
        let days = value
            .trim()
            .parse::<NonZeroU32>()
            .map_err(|_| ConfigError::Invalid(VARIABLE))?;
        Ok(Self(Duration::from_secs(
            u64::from(days.get()) * 24 * 60 * 60,
        )))
    }

    pub fn duration(self) -> Duration {
        self.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(value: Option<&str>) -> Result<OutboxRetention, ConfigError> {
        OutboxRetention::from_vars(|name| {
            assert_eq!(name, VARIABLE);
            value.map(str::to_string)
        })
    }

    const DAY: Duration = Duration::from_secs(24 * 60 * 60);

    #[test]
    fn absent_or_empty_is_seven_days() {
        assert_eq!(
            read(None).ok().map(OutboxRetention::duration),
            Some(DAY * 7)
        );
        assert_eq!(
            read(Some("  ")).ok().map(OutboxRetention::duration),
            Some(DAY * 7)
        );
    }

    #[test]
    fn a_whole_number_is_that_many_days() {
        assert_eq!(
            read(Some(" 30 ")).ok().map(OutboxRetention::duration),
            Some(DAY * 30)
        );
        assert_eq!(
            read(Some("4294967295")).ok().map(OutboxRetention::duration),
            Some(DAY * u32::MAX)
        );
    }

    #[test]
    fn zero_or_anything_else_is_invalid() {
        for value in ["0", "-1", "7d", "1.5", "seven", "4294967296"] {
            assert!(
                matches!(read(Some(value)), Err(ConfigError::Invalid(VARIABLE))),
                "{value}"
            );
        }
    }
}
