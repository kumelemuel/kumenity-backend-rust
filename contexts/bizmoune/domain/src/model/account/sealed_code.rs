use kernel::ValueObject;
use std::fmt;

/// A verification code sealed for its delivery (D48): what the event of a
/// new code carries instead of the code. Opaque to the domain, like
/// `CodeDigest`: the `VerificationCodeSealingService` seals and opens it, and
/// the domain never sees the code.
#[derive(Clone, PartialEq, Eq)]
pub struct SealedCode(Vec<u8>);

impl ValueObject for SealedCode {}

impl SealedCode {
    pub fn new(bytes: Vec<u8>) -> Self {
        Self(bytes)
    }

    pub fn as_bytes(&self) -> &[u8] {
        &self.0
    }
}

/// Without the bytes: a `Debug` of an event ends up in a log or in the
/// message of an `assert` (ERR-4).
impl fmt::Debug for SealedCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("SealedCode(<oculto>)")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn debug_does_not_print_the_bytes() {
        let shown = format!("{:?}", SealedCode::new(vec![0xde, 0xad, 0xbe, 0xef]));

        assert_eq!(shown, "SealedCode(<oculto>)");
    }
}
