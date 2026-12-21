use iam_application::ports::outbound::verification_code_service::VerificationCodeService;
use iam_domain::model::account::code_validation::CodeValidation;
use kernel::{BoxFuture, Fault};
use std::sync::Arc;

/// `VerificationCodeService` that wraps another one and writes each code it
/// answers to stderr. Only for development: there is no email yet, so this
/// is how whoever registers an account gets its code.
///
/// The composition root wires it only when `LOG_VERIFICATION_CODES=true`:
/// a code in the logs lets anyone who reads them verify the account.
pub struct StderrVerificationCodeAdapter {
    inner: Arc<dyn VerificationCodeService>,
    write: Box<dyn Fn(&CodeValidation) + Send + Sync>,
}

impl StderrVerificationCodeAdapter {
    pub fn new(inner: Arc<dyn VerificationCodeService>) -> Self {
        Self {
            inner,
            write: Box::new(|code| eprintln!("[dev] verification code: {}", code.value())),
        }
    }
}

impl VerificationCodeService for StderrVerificationCodeAdapter {
    fn generate(&self) -> BoxFuture<'_, Result<CodeValidation, Fault>> {
        Box::pin(async move {
            let code = self.inner.generate().await?;
            (self.write)(&code);
            Ok(code)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use iam_application::{
        testing::{FixedVerificationCodeAdapter, block_on},
        verification_code_service_contract,
    };
    use std::sync::Mutex;

    verification_code_service_contract! {
        new_service: StderrVerificationCodeAdapter::new(
            Arc::new(FixedVerificationCodeAdapter::new(123_456)),
        ),
        run: block_on,
    }

    /// The adapter with its writes captured instead of sent to stderr.
    fn capturing(
        inner: Arc<dyn VerificationCodeService>,
    ) -> (StderrVerificationCodeAdapter, Arc<Mutex<Vec<u32>>>) {
        let written = Arc::new(Mutex::new(Vec::new()));
        let sink = written.clone();
        let adapter = StderrVerificationCodeAdapter {
            inner,
            write: Box::new(move |code| {
                sink.lock()
                    .expect("invariante: nadie suelta el lock con pánico")
                    .push(*code.value());
            }),
        };
        (adapter, written)
    }

    #[test]
    fn answers_the_code_of_the_wrapped_service_and_writes_it() {
        let (adapter, written) = capturing(Arc::new(FixedVerificationCodeAdapter::new(654_321)));

        let code = block_on(adapter.generate()).expect("el doble sano no falla");

        assert_eq!(*code.value(), 654_321);
        assert_eq!(*written.lock().expect("lock"), vec![654_321]);
    }

    #[test]
    fn a_failure_of_the_wrapped_service_is_propagated_and_nothing_is_written() {
        let (adapter, written) = capturing(Arc::new(FixedVerificationCodeAdapter::failing()));

        let result = block_on(adapter.generate());

        assert!(result.is_err(), "{result:?}");
        assert!(written.lock().expect("lock").is_empty());
    }
}
