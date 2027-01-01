//! Entrega del código de verificación por SMTP (D23), con `lettre`.

mod settings;
mod smtp_fault;
mod smtp_verification_code_delivery;

pub use settings::{SmtpCredentials, SmtpSettings, SmtpTls};
pub use smtp_verification_code_delivery::SmtpVerificationCodeDeliveryAdapter;
