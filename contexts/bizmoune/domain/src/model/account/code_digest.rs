use kernel::ValueObject;
use std::{fmt, hint::black_box};

/// The keyed digest of a verification code (D24): what the account keeps
/// instead of the code. Opaque to the domain: it does not know how it was
/// computed (the `VerificationCodeHashingService` does), only that two
/// digests of the same code with the same key are equal.
///
/// Compared in constant time, so that how long a comparison takes says
/// nothing about how many bytes matched.
#[derive(Clone, Copy, Eq)]
pub struct CodeDigest([u8; CodeDigest::LEN]);

impl ValueObject for CodeDigest {}

impl CodeDigest {
    /// Bytes of a digest (the output of HMAC-SHA256).
    pub const LEN: usize = 32;

    pub fn new(bytes: [u8; Self::LEN]) -> Self {
        Self(bytes)
    }

    pub fn as_bytes(&self) -> &[u8; Self::LEN] {
        &self.0
    }
}

/// Constant time: every byte is compared, whatever the first difference.
/// `black_box` keeps the compiler from cutting the loop short.
impl PartialEq for CodeDigest {
    fn eq(&self, other: &Self) -> bool {
        let difference = self
            .0
            .iter()
            .zip(other.0.iter())
            .fold(0u8, |difference, (a, b)| black_box(difference | (a ^ b)));
        black_box(difference) == 0
    }
}

/// Without the bytes: a `Debug` of `Account` ends up in a log or in the
/// message of an `assert` (ERR-4).
impl fmt::Debug for CodeDigest {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("CodeDigest(<oculto>)")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn digest(first: u8, last: u8) -> CodeDigest {
        let mut bytes = [7; CodeDigest::LEN];
        bytes[0] = first;
        bytes[CodeDigest::LEN - 1] = last;
        CodeDigest::new(bytes)
    }

    #[test]
    fn digests_with_the_same_bytes_are_equal() {
        assert_eq!(digest(1, 2), digest(1, 2));
    }

    #[test]
    fn a_difference_in_any_byte_makes_them_different() {
        assert_ne!(digest(1, 2), digest(9, 2));
        assert_ne!(digest(1, 2), digest(1, 9));
    }

    #[test]
    fn debug_does_not_print_the_bytes() {
        let shown = format!("{:?}", CodeDigest::new([0xab; CodeDigest::LEN]));

        assert_eq!(shown, "CodeDigest(<oculto>)");
    }
}
