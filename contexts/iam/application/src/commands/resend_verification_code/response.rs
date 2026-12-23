/// Resending returns no data: the code travels out of band (D23). The type
/// exists so the use case answers its own contract. The HTTP edge does not
/// serialize it.
#[derive(Debug, PartialEq, Eq)]
pub struct ResendVerificationCodeResponse;
