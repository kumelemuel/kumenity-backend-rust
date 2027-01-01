//! Stable client codes and messages (ERR-4.4): transport vocabulary, so they
//! live in the HTTP adapter and not in the core. Byte for byte the ones the
//! characterization tests fix (`apps/oasis/tests/villages_api.rs`).

/// `code` of the 500 for a `Fault` (D14), without `detail`.
pub const INTERNAL_ERROR: &str = "INTERNAL_ERROR";

// `POST /villages/register` (RegisterVillage).
pub const DIRECTORY_INVALID_VILLAGE_SLUG: &str = "DIRECTORY_INVALID_VILLAGE_SLUG";
pub const DIRECTORY_INVALID_VILLAGE_SLUG_MESSAGE: &str = "Please enter a valid community slug.";
pub const DIRECTORY_INVALID_VILLAGE_NAME: &str = "DIRECTORY_INVALID_VILLAGE_NAME";
pub const DIRECTORY_INVALID_VILLAGE_NAME_MESSAGE: &str = "Please enter a valid community name.";
pub const DIRECTORY_SLUG_ALREADY_EXISTS: &str = "DIRECTORY_SLUG_ALREADY_EXISTS";
pub const DIRECTORY_SLUG_ALREADY_EXISTS_MESSAGE: &str = "This community slug is already in use.";

// D2 a): an invalid registrant keeps the `IDENTITY_` codes that
// `apps/oasis/tests/villages_api.rs` fixes, even though this is not `bizmoune`.
pub const IDENTITY_INVALID_ACCOUNT_ID: &str = "IDENTITY_INVALID_ACCOUNT_ID";
pub const IDENTITY_INVALID_ACCOUNT_ID_MESSAGE: &str = "The account ID is invalid.";
pub const IDENTITY_INVALID_ACCOUNT_ID_FORMAT: &str = "IDENTITY_INVALID_ACCOUNT_ID_FORMAT";
pub const IDENTITY_INVALID_ACCOUNT_ID_FORMAT_MESSAGE: &str = "The account ID format is invalid.";
