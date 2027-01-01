use std::fmt::{Display, Formatter};

#[derive(Debug)]
pub enum ConfigError {
    Missing(&'static str),
    Invalid(&'static str),
    /// A file or directory of `var` that cannot be read.
    Unreadable {
        var: &'static str,
        path: String,
        reason: String,
    },
    /// A `.pem` of `OASIS_SIGNING_KEYS_DIR` that is not a signing key.
    InvalidSigningKey {
        path: String,
        reason: String,
    },
    /// No key of `OASIS_SIGNING_KEYS_DIR` has the `kid` of
    /// `OASIS_ACTIVE_SIGNING_KEY_ID`; `available` are the `kid` of the
    /// directory, with their files, which are public (the JWKS shows them),
    /// so the operator can pick one.
    ActiveSigningKeyMissing {
        available: Vec<(String, String)>,
    },
    /// The same key twice in `OASIS_SIGNING_KEYS_DIR`.
    DuplicateSigningKey {
        kid: String,
    },
}

impl Display for ConfigError {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            ConfigError::Missing(var) => {
                write!(f, "Missing required environment variable: {}", var)
            }
            ConfigError::Invalid(var) => {
                write!(f, "Invalid value for environment variable: {}", var)
            }
            ConfigError::Unreadable { var, path, reason } => {
                write!(f, "Cannot read {path} ({var}): {reason}")
            }
            ConfigError::InvalidSigningKey { path, reason } => {
                write!(
                    f,
                    "Invalid signing key {path} (OASIS_SIGNING_KEYS_DIR): {reason}"
                )
            }
            ConfigError::ActiveSigningKeyMissing { available } => {
                write!(
                    f,
                    "No key of OASIS_SIGNING_KEYS_DIR has the kid of OASIS_ACTIVE_SIGNING_KEY_ID"
                )?;
                if available.is_empty() {
                    write!(f, "; the directory has no .pem")
                } else {
                    write!(f, "; the directory has:")?;
                    for (path, kid) in available {
                        write!(f, " {kid} ({path})")?;
                    }
                    Ok(())
                }
            }
            ConfigError::DuplicateSigningKey { kid } => {
                write!(
                    f,
                    "The signing key {kid} is twice in OASIS_SIGNING_KEYS_DIR"
                )
            }
        }
    }
}

impl std::error::Error for ConfigError {}
