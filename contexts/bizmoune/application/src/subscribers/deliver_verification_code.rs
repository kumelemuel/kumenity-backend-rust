use super::super::ports::{
    inbound::account_event_subscriber::AccountEventSubscriber,
    outbound::{
        verification_code_delivery_gateway::VerificationCodeDeliveryGateway,
        verification_code_sealing_service::VerificationCodeSealingService,
    },
};
use bizmoune_domain::events::AccountEvent;
use kernel::{BoxFuture, Clock, Fault};
use std::sync::Arc;

/// Delivers each new verification code (D23, D48): opens the sealed code of
/// the event for its account and hands it to its email. It runs from the
/// outbox, out of the request that issued the code, so a mail server that is
/// down changes no answer: its `Fault` goes back to the dispatcher, which
/// tries again later. At least once: a repeated event delivers the same code
/// again.
///
/// An event past the lifetime of its code (`is_expired`, D24) is not
/// delivered: the code no longer confirms. It answers `Ok`, so the
/// dispatcher marks it processed and the outbox erases its seal (D48).
pub struct DeliverVerificationCodeSubscriber {
    code_sealing: Arc<dyn VerificationCodeSealingService>,
    code_delivery: Arc<dyn VerificationCodeDeliveryGateway>,
    clock: Arc<dyn Clock>,
}

impl DeliverVerificationCodeSubscriber {
    pub fn new(
        code_sealing: Arc<dyn VerificationCodeSealingService>,
        code_delivery: Arc<dyn VerificationCodeDeliveryGateway>,
        clock: Arc<dyn Clock>,
    ) -> Self {
        Self {
            code_sealing,
            code_delivery,
            clock,
        }
    }
}

impl AccountEventSubscriber for DeliverVerificationCodeSubscriber {
    fn on<'a>(&'a self, event: &'a AccountEvent) -> BoxFuture<'a, Result<(), Fault>> {
        Box::pin(async move {
            match event {
                AccountEvent::VerificationCodeIssued(issued) => {
                    if issued.is_expired(self.clock.now()) {
                        return Ok(());
                    }
                    // `?` propagates the `Fault` as tree B; none carries the
                    // code (port contracts).
                    let code = self
                        .code_sealing
                        .open(&issued.account_id, &issued.sealed_code)
                        .await?;
                    self.code_delivery.deliver(&issued.email, &code).await
                }
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::{
        super::super::testing::{
            FakeClockAdapter, FixedVerificationCodeSealingAdapter,
            SpyVerificationCodeDeliveryAdapter, block_on,
        },
        *,
    };
    use bizmoune_domain::{
        events::VerificationCodeIssued,
        model::account::{
            account_id::AccountId, email::Email, pending_code::CODE_LIFETIME,
            sealed_code::SealedCode,
        },
    };
    use std::time::{Duration, SystemTime};

    fn issued(sealed_code: SealedCode) -> AccountEvent {
        AccountEvent::VerificationCodeIssued(VerificationCodeIssued {
            account_id: AccountId::new("id-ana".to_string()),
            email: Email::new("ana@example.com".to_string()).expect("a valid email"),
            sealed_code,
            issued_at: issued_at(),
        })
    }

    fn issued_at() -> SystemTime {
        SystemTime::UNIX_EPOCH + Duration::from_secs(1_800_000_000)
    }

    fn subscriber_at(
        now: SystemTime,
        sealing: FixedVerificationCodeSealingAdapter,
        delivery: Arc<SpyVerificationCodeDeliveryAdapter>,
    ) -> DeliverVerificationCodeSubscriber {
        DeliverVerificationCodeSubscriber::new(
            Arc::new(sealing),
            delivery,
            Arc::new(FakeClockAdapter::at(now)),
        )
    }

    fn subscriber(
        sealing: FixedVerificationCodeSealingAdapter,
        delivery: Arc<SpyVerificationCodeDeliveryAdapter>,
    ) -> DeliverVerificationCodeSubscriber {
        subscriber_at(issued_at(), sealing, delivery)
    }

    /// D24: at the last second of its code's life, the event is delivered.
    #[test]
    fn delivers_up_to_the_lifetime_of_the_code() {
        let delivery = Arc::new(SpyVerificationCodeDeliveryAdapter::new());

        let result = block_on(
            subscriber_at(
                issued_at() + CODE_LIFETIME,
                FixedVerificationCodeSealingAdapter::new(),
                delivery.clone(),
            )
            .on(&issued(FixedVerificationCodeSealingAdapter::sealed_of(
                424_242,
            ))),
        );

        assert!(result.is_ok(), "{result:?}");
        assert_eq!(delivery.deliveries().len(), 1);
    }

    /// D48: an expired code is not delivered, and the event is done (`Ok`):
    /// the dispatcher marks it processed and its seal is erased. It does not
    /// even open the seal.
    #[test]
    fn an_expired_event_is_done_without_opening_nor_delivering() {
        let delivery = Arc::new(SpyVerificationCodeDeliveryAdapter::new());

        let result = block_on(
            subscriber_at(
                issued_at() + CODE_LIFETIME + Duration::from_secs(1),
                FixedVerificationCodeSealingAdapter::failing(),
                delivery.clone(),
            )
            .on(&issued(FixedVerificationCodeSealingAdapter::sealed_of(
                424_242,
            ))),
        );

        assert!(result.is_ok(), "{result:?}");
        assert!(delivery.deliveries().is_empty());
    }

    /// D48: the code that was sealed is the one the email gets.
    #[test]
    fn delivers_the_sealed_code_to_the_email_of_the_event() {
        let delivery = Arc::new(SpyVerificationCodeDeliveryAdapter::new());

        let result = block_on(
            subscriber(FixedVerificationCodeSealingAdapter::new(), delivery.clone()).on(&issued(
                FixedVerificationCodeSealingAdapter::sealed_of(424_242),
            )),
        );

        assert!(result.is_ok(), "{result:?}");
        assert_eq!(
            delivery.deliveries(),
            [("ana@example.com".to_string(), 424_242)]
        );
    }

    /// A seal that does not open is a `Fault`, and nothing is delivered.
    #[test]
    fn a_seal_that_does_not_open_is_a_fault_and_delivers_nothing() {
        let delivery = Arc::new(SpyVerificationCodeDeliveryAdapter::new());

        let result = block_on(
            subscriber(FixedVerificationCodeSealingAdapter::new(), delivery.clone())
                .on(&issued(SealedCode::new(b"not sealed".to_vec()))),
        );

        assert!(result.is_err(), "{result:?}");
        assert!(delivery.deliveries().is_empty());
    }

    #[test]
    fn fails_when_the_sealing_fails() {
        let delivery = Arc::new(SpyVerificationCodeDeliveryAdapter::new());

        let result = block_on(
            subscriber(
                FixedVerificationCodeSealingAdapter::failing(),
                delivery.clone(),
            )
            .on(&issued(FixedVerificationCodeSealingAdapter::sealed_of(
                424_242,
            ))),
        );

        assert!(result.is_err(), "{result:?}");
        assert!(delivery.deliveries().is_empty());
    }

    /// D48: a mail server that is down is the subscriber's `Fault`: the
    /// dispatcher tries again.
    #[test]
    fn fails_when_the_delivery_fails() {
        let result = block_on(
            subscriber(
                FixedVerificationCodeSealingAdapter::new(),
                Arc::new(SpyVerificationCodeDeliveryAdapter::failing()),
            )
            .on(&issued(FixedVerificationCodeSealingAdapter::sealed_of(
                424_242,
            ))),
        );

        assert!(result.is_err(), "{result:?}");
    }
}
