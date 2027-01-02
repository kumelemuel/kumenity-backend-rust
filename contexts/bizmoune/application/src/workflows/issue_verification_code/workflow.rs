use super::super::super::ports::outbound::{
    verification_code_hashing_service::VerificationCodeHashingService,
    verification_code_sealing_service::VerificationCodeSealingService,
    verification_code_service::VerificationCodeService,
};
use bizmoune_domain::model::account::{
    account_id::AccountId, code_digest::CodeDigest, sealed_code::SealedCode,
};
use kernel::{Clock, Fault};
use std::{sync::Arc, time::SystemTime};

/// A new verification code, as `RegisterAccountHandler` and
/// `ResendVerificationCodeHandler` issue it: its digest, the only thing the
/// account keeps (D24); the code sealed for its delivery, which the event of
/// the account carries to the outbox (D48); and when it was issued, from
/// which it expires (D24). The code in clear never leaves the workflow.
///
/// `Debug` hides the digest and the sealed code (ERR-4).
#[derive(Debug)]
pub struct IssuedVerificationCode {
    pub digest: CodeDigest,
    pub sealed: SealedCode,
    pub issued_at: SystemTime,
}

/// The steps that register and resend share to issue a code (HEX-4): draw
/// it, hash it and seal it for its account, and stamp it with the clock's
/// `now`. Not a use case: no inbound port, and `api` never sees it.
///
/// Without expected errors (ERR-1): any failure of its ports is a `Fault`.
pub struct IssueVerificationCodeWorkflow {
    codes: Arc<dyn VerificationCodeService>,
    hasher: Arc<dyn VerificationCodeHashingService>,
    sealer: Arc<dyn VerificationCodeSealingService>,
    clock: Arc<dyn Clock>,
}

impl IssueVerificationCodeWorkflow {
    pub fn new(
        codes: Arc<dyn VerificationCodeService>,
        hasher: Arc<dyn VerificationCodeHashingService>,
        sealer: Arc<dyn VerificationCodeSealingService>,
        clock: Arc<dyn Clock>,
    ) -> Self {
        Self {
            codes,
            hasher,
            sealer,
            clock,
        }
    }

    /// A new code for `account`: its digest and its seal are bound to it
    /// (D24, D48).
    pub async fn run(&self, account: &AccountId) -> Result<IssuedVerificationCode, Fault> {
        let code = self.codes.generate().await?;
        let digest = self.hasher.hash(account, &code).await?;
        let sealed = self.sealer.seal(account, &code).await?;
        Ok(IssuedVerificationCode {
            digest,
            sealed,
            issued_at: self.clock.now(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::{
        super::super::super::testing::{
            FakeClockAdapter, FixedVerificationCodeAdapter, FixedVerificationCodeSealingAdapter,
            SpyVerificationCodeHashingAdapter, block_on,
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

    fn workflow_with(
        codes: FixedVerificationCodeAdapter,
        hasher: Arc<SpyVerificationCodeHashingAdapter>,
        sealer: FixedVerificationCodeSealingAdapter,
    ) -> IssueVerificationCodeWorkflow {
        IssueVerificationCodeWorkflow::new(
            Arc::new(codes),
            hasher,
            Arc::new(sealer),
            Arc::new(FakeClockAdapter::at(now())),
        )
    }

    fn workflow(codes: FixedVerificationCodeAdapter) -> IssueVerificationCodeWorkflow {
        workflow_with(
            codes,
            Arc::new(SpyVerificationCodeHashingAdapter::new()),
            FixedVerificationCodeSealingAdapter::new(),
        )
    }

    /// D24: the digest is bound to the account the code is for.
    #[test]
    fn hashes_the_code_for_the_given_account() {
        let hasher = Arc::new(SpyVerificationCodeHashingAdapter::new());

        block_on(
            workflow_with(
                FixedVerificationCodeAdapter::new(456_456),
                hasher.clone(),
                FixedVerificationCodeSealingAdapter::new(),
            )
            .run(&account()),
        )
        .expect("healthy ports");

        assert_eq!(hasher.hashed_for(), vec![account()]);
    }

    /// D48: the same drawn code is hashed for the account and sealed for
    /// its delivery.
    #[test]
    fn issues_the_digest_and_the_seal_of_the_drawn_code_now() {
        let issued = block_on(workflow(FixedVerificationCodeAdapter::new(456_456)).run(&account()))
            .expect("healthy ports");

        assert_eq!(
            issued.digest,
            SpyVerificationCodeHashingAdapter::digest_of(456_456)
        );
        assert_eq!(
            issued.sealed,
            FixedVerificationCodeSealingAdapter::sealed_of(456_456)
        );
        assert_eq!(issued.issued_at, now());
    }

    #[test]
    fn debug_prints_neither_the_digest_nor_the_seal() {
        let issued = block_on(workflow(FixedVerificationCodeAdapter::new(456_456)).run(&account()))
            .expect("healthy ports");

        let shown = format!("{issued:?}");

        assert!(!shown.contains("fake-sealed"), "{shown}");
        assert!(shown.contains("<oculto>"), "{shown}");
    }

    #[test]
    fn fails_when_generate_fails() {
        let issued = block_on(workflow(FixedVerificationCodeAdapter::failing()).run(&account()));

        assert!(issued.is_err());
    }

    #[test]
    fn fails_when_hashing_fails() {
        let issued = block_on(
            workflow_with(
                FixedVerificationCodeAdapter::new(456_456),
                Arc::new(SpyVerificationCodeHashingAdapter::failing()),
                FixedVerificationCodeSealingAdapter::new(),
            )
            .run(&account()),
        );

        assert!(issued.is_err());
    }

    #[test]
    fn fails_when_sealing_fails() {
        let issued = block_on(
            workflow_with(
                FixedVerificationCodeAdapter::new(456_456),
                Arc::new(SpyVerificationCodeHashingAdapter::new()),
                FixedVerificationCodeSealingAdapter::failing(),
            )
            .run(&account()),
        );

        assert!(issued.is_err());
    }
}
