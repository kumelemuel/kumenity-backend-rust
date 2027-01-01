//! The binary `oasis` itself, as the image starts it: with the signing keys
//! wrong, it does not start (D45).

use std::{path::PathBuf, process::Command};

/// `testdata/` of this package.
fn testdata(path: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("testdata")
        .join(path)
}

/// Runs `oasis` with a whole configuration in memory, the keys of `keys_dir`
/// and `active` as the active `kid`, from a directory without `.env`.
/// Answers its exit code and its stderr.
fn start(keys_dir: PathBuf, active: &str) -> (Option<i32>, String) {
    let output = Command::new(env!("CARGO_BIN_EXE_oasis"))
        .env_clear()
        .current_dir(std::env::temp_dir())
        .env("OASIS_SIGNING_KEYS_DIR", keys_dir)
        .env("OASIS_ACTIVE_SIGNING_KEY_ID", active)
        .env("OASIS_ISSUER_URL", "https://oasis.test")
        .env("JWT_EXPIRATION_TIME", "3600")
        .env(
            "VERIFICATION_CODE_KEY",
            "a-verification-code-key-of-32-bytes-or-more",
        )
        .env("IDENTITY_STORE", "memory")
        .env("DIRECTORY_STORE", "memory")
        .env("SMTP_HOST", "127.0.0.1")
        .env("SMTP_PORT", "1025")
        .env("SMTP_FROM", "no-reply@example.com")
        .env("SMTP_TLS", "none")
        .output()
        .expect("the binary runs");
    (
        output.status.code(),
        String::from_utf8_lossy(&output.stderr).to_string(),
    )
}

#[test]
fn oasis_does_not_start_without_the_active_key() {
    let (code, stderr) = start(testdata("signing-keys"), "a-kid-of-no-key");

    assert_eq!(code, Some(1), "{stderr}");
    assert!(stderr.contains("OASIS_ACTIVE_SIGNING_KEY_ID"), "{stderr}");
    // The `kid` of the two keys of the directory, for the operator.
    assert!(
        stderr.contains("L-fbXMI9wAZayHw6feh0ILIjSW2VBQR7P4LD8bLloXA"),
        "{stderr}"
    );
    assert!(
        stderr.contains("oVxYwHTMlzsCy1C6vLIS_ED71BuB_3nAvEpn8hyPWSA"),
        "{stderr}"
    );
}

#[test]
fn oasis_does_not_start_with_a_key_shorter_than_2048_bits() {
    let (code, stderr) = start(testdata("short-key"), "any-kid");

    assert_eq!(code, Some(1), "{stderr}");
    assert!(stderr.contains("rsa-1024.pem"), "{stderr}");
    assert!(stderr.contains("1024 bits"), "{stderr}");
}
