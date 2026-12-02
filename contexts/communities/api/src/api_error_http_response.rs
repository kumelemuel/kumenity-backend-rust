use serde::Serialize;

/// Interim `{code,message}` error body, one copy per context until R30
/// replaces it with Problem Details (HEX-8.8, ERR-4.6).
#[derive(Serialize)]
pub struct ApiErrorHttpResponse {
    pub code: String,
    pub message: String,
}
