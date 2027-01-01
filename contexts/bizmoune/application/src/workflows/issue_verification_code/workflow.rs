use super::super::super::ports::outbound::{
    verification_code_hashing_service::VerificationCodeHashingService,
    verification_code_service::VerificationCodeService,
};
use bizmoune_domain::model::account::{
    account_id::AccountId, code_digest::CodeDigest, code_validation::CodeValidation,
};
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
/// it, hash it for its account and stamp it with the clock's `now`. Not a use case: no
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

    /// A new code for `account`: its digest is bound to it (D24).
    pub async fn run(&self, account: &AccountId) -> Result<IssuedVerificationCode, Fault> {
        let code = self.codes.generate().await?;
        let digest = self.hasher.hash(account, &code).await?;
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
            FakeClockAdapter, FixedVerificationCodeAdapter, SpyVerificationCodeHashingAdapter,
            block_on,
        },
        *,
    };
    use std::time::Duration;

    fn now() -> SystemTime {
        SystemTime::UNIX_EPOCH + Duration::from_secs(1_800_000_123)
    }

    fn account() -> AccountId {
        AccountId::new("id-ana".to_string())
    }

    fn workflow(
        codes: FixedVerificationCodeAdapter,
        hasher: SpyVerificationCodeHashingAdapter,
    ) -> IssueVerificationCodeWorkflow {
        workflow_with(codes, Arc::new(hasher))
    }

    fn workflow_with(
        codes: FixedVerificationCodeAdapter,
        hasher: Arc<SpyVerificationCodeHashingAdapter>,
    ) -> IssueVerificationCodeWorkflow {
        IssueVerificationCodeWorkflow::new(
            Arc::new(codes),
            hasher,
            Arc::new(FakeClockAdapter::at(now())),
        )
    }

    /// D24: the digest is bound to the account the code is for.
    #[test]
    fn hashes_the_code_for_the_given_account() {
        let hasher = Arc::new(SpyVerificationCodeHashingAdapter::new());

        block_on(
            workflow_with(FixedVerificationCodeAdapter::new(456_456), hasher.clone())
                .run(&account()),
        )
        .expect("healthy ports");

        assert_eq!(hasher.hashed_for(), vec![account()]);
    }

    #[test]
    fn issues_the_drawn_code_with_its_digest_now() {
        let issued = block_on(
            workflow(
                FixedVerificationCodeAdapter::new(456_456),
                SpyVerificationCodeHashingAdapter::new(),
            )
            .run(&account()),
        )
        .expect("healthy ports");

        assert_eq!(*issued.code.value(), 456_456);
        assert_eq!(
            issued.digest,
            SpyVerificationCodeHashingAdapter::digest_of(456_456)
        );
        assert_eq!(issued.issued_at, now());
    }

    #[test]
    fn debug_prints_neither_the_code_nor_the_digest() {
        let issued = block_on(
            workflow(
                FixedVerificationCodeAdapter::new(456_456),
                SpyVerificationCodeHashingAdapter::new(),
            )
            .run(&account()),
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
                SpyVerificationCodeHashingAdapter::new(),
            )
            .run(&account()),
        );

        assert!(issued.is_err());
    }

    #[test]
    fn fails_when_hashing_fails() {
        let issued = block_on(
            workflow(
                FixedVerificationCodeAdapter::new(456_456),
                SpyVerificationCodeHashingAdapter::failing(),
            )
            .run(&account()),
        );

        assert!(issued.is_err());
    }
}
