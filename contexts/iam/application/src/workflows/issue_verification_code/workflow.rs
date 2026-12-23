use super::super::super::ports::outbound::{
    verification_code_hashing_service::VerificationCodeHashingService,
    verification_code_service::VerificationCodeService,
};
use iam_domain::model::account::{code_digest::CodeDigest, code_validation::CodeValidation};
use kernel::{Clock, Fault};
use std::{sync::Arc, time::SystemTime};

/// A new verification code, as `RegisterAccountHandler` and
/// `ResendVerificationCodeHandler` issue it: the code in clear, only to
/// deliver it; its digest, the only thing the account keeps (D24); and when
/// it was issued, from which it expires (D24).
///
/// `Debug` hides the code and the digest (ERR-4).
pub struct IssuedVerificationCode {
    pub code: CodeValidation,
    pub digest: CodeDigest,
    pub issued_at: SystemTime,
}

impl std::fmt::Debug for IssuedVerificationCode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("IssuedVerificationCode")
            .field("code", &self.code)
            .field("digest", &self.digest)
            .field("issued_at", &self.issued_at)
            .finish()
    }
}

/// The steps that register and resend share to issue a code (HEX-4): draw
/// it, hash it and stamp it with the clock's `now`. Not a use case: no
/// inbound port, and `api` never sees it.
///
/// Without expected errors (ERR-1): any failure of its ports is a `Fault`.
pub struct IssueVerificationCodeWorkflow {
    codes: Arc<dyn VerificationCodeService>,
    hasher: Arc<dyn VerificationCodeHashingService>,
    clock: Arc<dyn Clock>,
}

impl IssueVerificationCodeWorkflow {
    pub fn new(
        codes: Arc<dyn VerificationCodeService>,
        hasher: Arc<dyn VerificationCodeHashingService>,
        clock: Arc<dyn Clock>,
    ) -> Self {
        Self {
            codes,
            hasher,
            clock,
        }
    }

    pub async fn run(&self) -> Result<IssuedVerificationCode, Fault> {
        let code = self.codes.generate().await?;
        let digest = self.hasher.hash(&code).await?;
        Ok(IssuedVerificationCode {
            code,
            digest,
            issued_at: self.clock.now(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::{
        super::super::super::testing::{
            FakeClockAdapter, FixedVerificationCodeAdapter, FixedVerificationCodeHashingAdapter,
            block_on,
        },
        *,
    };
    use std::time::Duration;

    fn now() -> SystemTime {
        SystemTime::UNIX_EPOCH + Duration::from_secs(1_800_000_123)
    }

    fn workflow(
        codes: FixedVerificationCodeAdapter,
        hasher: FixedVerificationCodeHashingAdapter,
    ) -> IssueVerificationCodeWorkflow {
        IssueVerificationCodeWorkflow::new(
            Arc::new(codes),
            Arc::new(hasher),
            Arc::new(FakeClockAdapter::at(now())),
        )
    }

    #[test]
    fn issues_the_drawn_code_with_its_digest_now() {
        let issued = block_on(
            workflow(
                FixedVerificationCodeAdapter::new(456_456),
                FixedVerificationCodeHashingAdapter::new(),
            )
            .run(),
        )
        .expect("healthy ports");

        assert_eq!(*issued.code.value(), 456_456);
        assert_eq!(
            issued.digest,
            FixedVerificationCodeHashingAdapter::digest_of(456_456)
        );
        assert_eq!(issued.issued_at, now());
    }

    #[test]
    fn debug_prints_neither_the_code_nor_the_digest() {
        let issued = block_on(
            workflow(
                FixedVerificationCodeAdapter::new(456_456),
                FixedVerificationCodeHashingAdapter::new(),
            )
            .run(),
        )
        .expect("healthy ports");

        let shown = format!("{issued:?}");

        assert!(!shown.contains("456456"), "{shown}");
        assert!(shown.contains("<oculto>"), "{shown}");
    }

    #[test]
    fn fails_when_generate_fails() {
        let issued = block_on(
            workflow(
                FixedVerificationCodeAdapter::failing(),
                FixedVerificationCodeHashingAdapter::new(),
            )
            .run(),
        );

        assert!(issued.is_err());
    }

    #[test]
    fn fails_when_hashing_fails() {
        let issued = block_on(
            workflow(
                FixedVerificationCodeAdapter::new(456_456),
                FixedVerificationCodeHashingAdapter::failing(),
            )
            .run(),
        );

        assert!(issued.is_err());
    }
}
