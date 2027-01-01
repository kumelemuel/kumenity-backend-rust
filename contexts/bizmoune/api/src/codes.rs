//! Stable client codes and messages (ERR-4.4): transport vocabulary, so they
//! live in the HTTP adapter and not in the core. Byte for byte the ones the
//! characterization tests fix (`apps/oasis/tests/`).

/// `code` of the 500 for a `Fault` (D14), without `detail`.
pub const INTERNAL_ERROR: &str = "INTERNAL_ERROR";

/// `code` of the 401 of `BizmouneApi::protect` (D22), without `detail`.
pub const IDENTITY_UNAUTHENTICATED: &str = "IDENTITY_UNAUTHENTICATED";

// `POST /auth/register` (RegisterAccount).
pub const IDENTITY_PASSWORD_TOO_SHORT: &str = "IDENTITY_PASSWORD_TOO_SHORT";
pub const IDENTITY_PASSWORD_TOO_SHORT_MESSAGE: &str =
    "Password must be at least 8 characters long.";
pub const IDENTITY_INVALID_USERNAME: &str = "IDENTITY_INVALID_USERNAME";
pub const IDENTITY_INVALID_USERNAME_MESSAGE: &str = "Please enter a valid username.";
pub const IDENTITY_INVALID_EMAIL: &str = "IDENTITY_INVALID_EMAIL";
pub const IDENTITY_INVALID_EMAIL_MESSAGE: &str = "Please enter a valid email address.";
pub const IDENTITY_ACCOUNT_EMAIL_ALREADY_EXISTS: &str = "IDENTITY_ACCOUNT_EMAIL_ALREADY_EXISTS";
pub const IDENTITY_ACCOUNT_EMAIL_ALREADY_EXISTS_MESSAGE: &str = "This email is already in use.";
pub const IDENTITY_ACCOUNT_USERNAME_ALREADY_EXISTS: &str =
    "IDENTITY_ACCOUNT_USERNAME_ALREADY_EXISTS";
pub const IDENTITY_ACCOUNT_USERNAME_ALREADY_EXISTS_MESSAGE: &str =
    "This username is already in use.";

// `POST /auth/verify` (VerifyAccount).
pub const IDENTITY_ACCOUNT_NOT_FOUND: &str = "IDENTITY_ACCOUNT_NOT_FOUND";
pub const IDENTITY_ACCOUNT_NOT_FOUND_MESSAGE: &str =
    "No account was found with the provided information.";
pub const IDENTITY_INVALID_CODE_VALIDATION: &str = "IDENTITY_INVALID_CODE_VALIDATION";
pub const IDENTITY_INVALID_CODE_VALIDATION_MESSAGE: &str = "The verification code is invalid.";
pub const IDENTITY_WRONG_VERIFICATION_CODE: &str = "IDENTITY_WRONG_VERIFICATION_CODE";
pub const IDENTITY_WRONG_VERIFICATION_CODE_MESSAGE: &str = "Verification process is invalid.";
/// D29: an expired code (D24) or one out of attempts (D25).
pub const IDENTITY_VERIFICATION_CODE_EXPIRED: &str = "IDENTITY_VERIFICATION_CODE_EXPIRED";
pub const IDENTITY_VERIFICATION_CODE_EXPIRED_MESSAGE: &str =
    "The verification code has expired. Please request a new one.";
pub const IDENTITY_ACCOUNT_ALREADY_VERIFIED: &str = "IDENTITY_ACCOUNT_ALREADY_VERIFIED";
pub const IDENTITY_ACCOUNT_ALREADY_VERIFIED_MESSAGE: &str = "This account is already verified.";

// `POST /auth/authenticate` (AuthenticateAccount).
pub const IDENTITY_LOGIN_FAILED: &str = "IDENTITY_LOGIN_FAILED";
pub const IDENTITY_LOGIN_FAILED_MESSAGE: &str = "The username or password is incorrect.";
pub const IDENTITY_CANNOT_AUTHENTICATE: &str = "IDENTITY_CANNOT_AUTHENTICATE";
pub const IDENTITY_CANNOT_AUTHENTICATE_MESSAGE: &str =
    "This account is not allowed to sign in at the moment.";

// `POST /auth/verification-code/resend` (ResendVerificationCode). Not found
// and already verified answer the codes of verify.

/// `code` of the 429 of a rate limit (D30, D31), the same in every limited
/// route of `bizmoune`: identify, register, authenticate, verify and resend.
pub const IDENTITY_RATE_LIMITED: &str = "IDENTITY_RATE_LIMITED";
pub const IDENTITY_RATE_LIMITED_MESSAGE: &str = "Too many requests. Please try again later.";
