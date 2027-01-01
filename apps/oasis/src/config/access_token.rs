use crate::config::error::ConfigError;
use bizmoune_infrastructure::services::jwt_access_token::{
    SigningKey, SigningKeys, SigningKeysError,
};
use std::{fs, path::Path};

/// The access tokens of the `oasis` (D45): `RS256` with the keys of
/// `OASIS_SIGNING_KEYS_DIR`, the one of `OASIS_ACTIVE_SIGNING_KEY_ID`
/// signing, `OASIS_ISSUER_URL` as `iss` and `JWT_EXPIRATION_TIME` as their
/// life in seconds.
///
/// `Debug` only shows the `kid` of each key (ERR-4).
#[derive(Debug, Clone)]
pub struct AccessTokenConfig {
    pub keys: SigningKeys,
    pub issuer: String,
    pub expiration_time: u64,
}

impl AccessTokenConfig {
    /// Lee la configuración con `var`, que devuelve el valor de una variable.
    ///
    /// Fails, and the server does not start, if a variable is missing, if a
    /// `.pem` of the directory is not an RSA private key of 2048 bits or
    /// more, or if none has the active `kid`.
    pub(crate) fn from_vars(var: impl Fn(&str) -> Option<String>) -> Result<Self, ConfigError> {
        let dir =
            var("OASIS_SIGNING_KEYS_DIR").ok_or(ConfigError::Missing("OASIS_SIGNING_KEYS_DIR"))?;
        let active = var("OASIS_ACTIVE_SIGNING_KEY_ID")
            .ok_or(ConfigError::Missing("OASIS_ACTIVE_SIGNING_KEY_ID"))?;
        let issuer = issuer(var("OASIS_ISSUER_URL"))?;
        let expiration_time: u64 = var("JWT_EXPIRATION_TIME")
            .ok_or(ConfigError::Missing("JWT_EXPIRATION_TIME"))?
            .parse()
            .map_err(|_| ConfigError::Invalid("JWT_EXPIRATION_TIME"))?;

        let read = read_keys(Path::new(&dir))?;
        let available: Vec<(String, String)> = read
            .iter()
            .map(|(path, key)| (path.clone(), key.kid().to_string()))
            .collect();
        let keys = SigningKeys::new(read.into_iter().map(|(_, key)| key).collect(), &active)
            .map_err(|error| match error {
                SigningKeysError::ActiveKeyMissing => {
                    ConfigError::ActiveSigningKeyMissing { available }
                }
                SigningKeysError::DuplicateKey { kid } => ConfigError::DuplicateSigningKey { kid },
            })?;

        Ok(Self {
            keys,
            issuer,
            expiration_time,
        })
    }
}

/// An `http` or `https` URL without a query or a fragment, which is what
/// an `iss` is (RFC 9068, §2.2; OpenID Connect Discovery 1.0, §3, asks
/// `https` in production).
fn issuer(value: Option<String>) -> Result<String, ConfigError> {
    let value = value.ok_or(ConfigError::Missing("OASIS_ISSUER_URL"))?;
    let host = value
        .strip_prefix("https://")
        .or_else(|| value.strip_prefix("http://"));
    match host {
        Some(host) if !host.is_empty() && !value.contains(['?', '#']) => Ok(value),
        _ => Err(ConfigError::Invalid("OASIS_ISSUER_URL")),
    }
}

/// Every `.pem` of `dir`, with its path, in the order of their names; other
/// files are ignored. A `.pem` that is not a signing key stops the start,
/// with its path.
fn read_keys(dir: &Path) -> Result<Vec<(String, SigningKey)>, ConfigError> {
    let unreadable = |error: std::io::Error| ConfigError::Unreadable {
        var: "OASIS_SIGNING_KEYS_DIR",
        path: dir.display().to_string(),
        reason: error.kind().to_string(),
    };
    let mut paths = Vec::new();
    for entry in fs::read_dir(dir).map_err(unreadable)? {
        let path = entry.map_err(unreadable)?.path();
        if path.extension().is_some_and(|ext| ext == "pem") && path.is_file() {
            paths.push(path);
        }
    }
    paths.sort();
    paths
        .into_iter()
        .map(|path| {
            let pem = fs::read(&path).map_err(|error| ConfigError::Unreadable {
                var: "OASIS_SIGNING_KEYS_DIR",
                path: path.display().to_string(),
                reason: error.kind().to_string(),
            })?;
            let shown = path.display().to_string();
            match SigningKey::from_pem(&pem) {
                Ok(key) => Ok((shown, key)),
                Err(reason) => Err(ConfigError::InvalidSigningKey {
                    path: shown,
                    reason: reason.to_string(),
                }),
            }
        })
        .collect()
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use std::path::PathBuf;

    pub(crate) const KEY_A: &str = include_str!("../../testdata/signing-keys/rsa-2048-a.pem");
    pub(crate) const KEY_B: &str = include_str!("../../testdata/signing-keys/rsa-2048-b.pem");
    const KEY_1024: &str = include_str!("../../testdata/short-key/rsa-1024.pem");

    /// A directory of its own under the system's temporary one, with
    /// `files`; removed when dropped.
    pub(crate) struct KeyDir(PathBuf);

    impl KeyDir {
        pub(crate) fn with(files: &[(&str, &str)]) -> Self {
            static NEXT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
            let path = std::env::temp_dir().join(format!(
                "oasis-signing-keys-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
            ));
            fs::create_dir_all(&path).expect("creates the directory");
            for (name, content) in files {
                fs::write(path.join(name), content).expect("writes the file");
            }
            Self(path)
        }

        pub(crate) fn path(&self) -> &str {
            self.0.to_str().expect("a UTF-8 path")
        }
    }

    impl Drop for KeyDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    pub(crate) fn kid_of(pem: &str) -> String {
        SigningKey::from_pem(pem.as_bytes())
            .expect("a valid key")
            .kid()
            .to_string()
    }

    fn read(dir: &str, active: &str, issuer: &str) -> Result<AccessTokenConfig, ConfigError> {
        let pairs = [
            ("OASIS_SIGNING_KEYS_DIR", dir.to_string()),
            ("OASIS_ACTIVE_SIGNING_KEY_ID", active.to_string()),
            ("OASIS_ISSUER_URL", issuer.to_string()),
            ("JWT_EXPIRATION_TIME", "60".to_string()),
        ];
        AccessTokenConfig::from_vars(|name| {
            pairs
                .iter()
                .find(|(k, _)| *k == name)
                .map(|(_, v)| v.clone())
        })
    }

    #[test]
    fn reads_every_key_of_the_directory_with_the_active_one() {
        let dir = KeyDir::with(&[("a.pem", KEY_A), ("b.pem", KEY_B), ("README", "not a key")]);

        let config = read(dir.path(), &kid_of(KEY_B), "https://oasis.example").expect("valid");

        let shown = format!("{config:?}");
        assert!(shown.contains(&kid_of(KEY_A)), "{shown}");
        assert!(shown.contains(&kid_of(KEY_B)), "{shown}");
        assert_eq!(config.issuer, "https://oasis.example");
        assert_eq!(config.expiration_time, 60);
    }

    #[test]
    fn does_not_start_without_the_active_key() {
        let dir = KeyDir::with(&[("a.pem", KEY_A)]);

        let result = read(dir.path(), &kid_of(KEY_B), "https://oasis.example");

        match result {
            Err(ConfigError::ActiveSigningKeyMissing { available }) => {
                assert_eq!(available.len(), 1, "{available:?}");
                assert!(available[0].0.ends_with("a.pem"), "{available:?}");
                assert_eq!(available[0].1, kid_of(KEY_A));
            }
            other => panic!("without the active key it does not start: {other:?}"),
        }
    }

    /// The message tells the operator which `kid` the directory has.
    #[test]
    fn the_error_without_the_active_key_lists_the_kids_of_the_directory() {
        let dir = KeyDir::with(&[("a.pem", KEY_A)]);

        let error = read(dir.path(), "a-kid-of-no-key", "https://oasis.example")
            .expect_err("does not start");

        let shown = error.to_string();
        assert!(shown.contains("OASIS_ACTIVE_SIGNING_KEY_ID"), "{shown}");
        assert!(shown.contains(&kid_of(KEY_A)), "{shown}");
    }

    #[test]
    fn does_not_start_with_an_empty_directory() {
        let dir = KeyDir::with(&[]);

        let result = read(dir.path(), &kid_of(KEY_A), "https://oasis.example");

        assert!(
            matches!(
                result,
                Err(ConfigError::ActiveSigningKeyMissing { ref available }) if available.is_empty()
            ),
            "{result:?}"
        );
    }

    /// Even if it is not the active one: every key of the directory
    /// verifies, so a short one would weaken them all.
    #[test]
    fn does_not_start_with_a_key_shorter_than_2048_bits() {
        let dir = KeyDir::with(&[("a.pem", KEY_A), ("short.pem", KEY_1024)]);

        let result = read(dir.path(), &kid_of(KEY_A), "https://oasis.example");

        match result {
            Err(ConfigError::InvalidSigningKey { path, reason }) => {
                assert!(path.ends_with("short.pem"), "{path}");
                assert!(reason.contains("1024"), "{reason}");
            }
            other => panic!("a short key stops the start: {other:?}"),
        }
    }

    #[test]
    fn does_not_start_with_a_pem_that_is_not_a_key() {
        let dir = KeyDir::with(&[("a.pem", KEY_A), ("broken.pem", "not a key")]);

        let result = read(dir.path(), &kid_of(KEY_A), "https://oasis.example");

        assert!(
            matches!(result, Err(ConfigError::InvalidSigningKey { ref path, .. }) if path.ends_with("broken.pem")),
            "{result:?}"
        );
    }

    #[test]
    fn does_not_start_with_the_same_key_twice() {
        let dir = KeyDir::with(&[("a.pem", KEY_A), ("copy.pem", KEY_A)]);

        let result = read(dir.path(), &kid_of(KEY_A), "https://oasis.example");

        assert!(
            matches!(result, Err(ConfigError::DuplicateSigningKey { ref kid }) if *kid == kid_of(KEY_A)),
            "{result:?}"
        );
    }

    #[test]
    fn does_not_start_without_the_directory() {
        let result = read(
            "/nonexistent/oasis-signing-keys",
            &kid_of(KEY_A),
            "https://oasis.example",
        );

        assert!(
            matches!(
                result,
                Err(ConfigError::Unreadable {
                    var: "OASIS_SIGNING_KEYS_DIR",
                    ..
                })
            ),
            "{result:?}"
        );
    }

    #[test]
    fn each_variable_is_required() {
        for missing in [
            "OASIS_SIGNING_KEYS_DIR",
            "OASIS_ACTIVE_SIGNING_KEY_ID",
            "OASIS_ISSUER_URL",
            "JWT_EXPIRATION_TIME",
        ] {
            let dir = KeyDir::with(&[("a.pem", KEY_A)]);
            let pairs = [
                ("OASIS_SIGNING_KEYS_DIR", dir.path().to_string()),
                ("OASIS_ACTIVE_SIGNING_KEY_ID", kid_of(KEY_A)),
                ("OASIS_ISSUER_URL", "https://oasis.example".to_string()),
                ("JWT_EXPIRATION_TIME", "60".to_string()),
            ];

            let result = AccessTokenConfig::from_vars(|name| {
                pairs
                    .iter()
                    .find(|(k, _)| *k == name && *k != missing)
                    .map(|(_, v)| v.clone())
            });

            assert!(
                matches!(result, Err(ConfigError::Missing(name)) if name == missing),
                "{missing}: {result:?}"
            );
        }
    }

    #[test]
    fn the_issuer_is_an_http_url_without_query_nor_fragment() {
        let dir = KeyDir::with(&[("a.pem", KEY_A)]);
        for valid in ["https://oasis.example", "http://localhost:3000"] {
            assert!(read(dir.path(), &kid_of(KEY_A), valid).is_ok(), "{valid}");
        }
        for invalid in [
            "",
            "oasis.example",
            "https://",
            "ftp://oasis.example",
            "https://oasis.example?x=1",
            "https://oasis.example#top",
        ] {
            let result = read(dir.path(), &kid_of(KEY_A), invalid);
            assert!(
                matches!(result, Err(ConfigError::Invalid("OASIS_ISSUER_URL"))),
                "{invalid}: {result:?}"
            );
        }
    }

    #[test]
    fn fails_when_the_expiration_is_not_a_number() {
        let dir = KeyDir::with(&[("a.pem", KEY_A)]);
        let pairs = [
            ("OASIS_SIGNING_KEYS_DIR", dir.path().to_string()),
            ("OASIS_ACTIVE_SIGNING_KEY_ID", kid_of(KEY_A)),
            ("OASIS_ISSUER_URL", "https://oasis.example".to_string()),
            ("JWT_EXPIRATION_TIME", "one hour".to_string()),
        ];

        let result = AccessTokenConfig::from_vars(|name| {
            pairs
                .iter()
                .find(|(k, _)| *k == name)
                .map(|(_, v)| v.clone())
        });

        assert!(
            matches!(result, Err(ConfigError::Invalid("JWT_EXPIRATION_TIME"))),
            "{result:?}"
        );
    }

    #[test]
    fn debug_does_not_reveal_the_private_keys() {
        let dir = KeyDir::with(&[("a.pem", KEY_A)]);

        let shown = format!(
            "{:?}",
            read(dir.path(), &kid_of(KEY_A), "https://oasis.example").expect("valid")
        );

        assert!(!shown.contains("PRIVATE"), "{shown}");
        assert!(
            !shown.contains(&KEY_A.lines().nth(1).expect("a body line")[..40]),
            "{shown}"
        );
    }
}
