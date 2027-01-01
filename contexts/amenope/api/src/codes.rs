//! Stable client codes and messages (ERR-4.4): transport vocabulary, so they
//! live in the HTTP adapter and not in the core. Byte for byte the ones the
//! characterization tests fix (`apps/oasis/tests/communities_api.rs`).

/// `code` of the 500 for a `Fault` (D14), without `detail`.
pub const INTERNAL_ERROR: &str = "INTERNAL_ERROR";

// `POST /communities/create` (RegisterVillage).
pub const COMMUNITIES_INVALID_COMMUNITY_SLUG: &str = "COMMUNITIES_INVALID_COMMUNITY_SLUG";
pub const COMMUNITIES_INVALID_COMMUNITY_SLUG_MESSAGE: &str = "Please enter a valid community slug.";
pub const COMMUNITIES_INVALID_COMMUNITY_NAME: &str = "COMMUNITIES_INVALID_COMMUNITY_NAME";
pub const COMMUNITIES_INVALID_COMMUNITY_NAME_MESSAGE: &str = "Please enter a valid community name.";
pub const COMMUNITIES_SLUG_ALREADY_EXISTS: &str = "COMMUNITIES_SLUG_ALREADY_EXISTS";
pub const COMMUNITIES_SLUG_ALREADY_EXISTS_MESSAGE: &str = "This community slug is already in use.";

// D2 a): an invalid registrant keeps the `IDENTITY_` codes that
// `apps/oasis/tests/communities_api.rs` fixes, even though this is not `bizmoune`.
pub const IDENTITY_INVALID_ACCOUNT_ID: &str = "IDENTITY_INVALID_ACCOUNT_ID";
pub const IDENTITY_INVALID_ACCOUNT_ID_MESSAGE: &str = "The account ID is invalid.";
pub const IDENTITY_INVALID_ACCOUNT_ID_FORMAT: &str = "IDENTITY_INVALID_ACCOUNT_ID_FORMAT";
pub const IDENTITY_INVALID_ACCOUNT_ID_FORMAT_MESSAGE: &str = "The account ID format is invalid.";
