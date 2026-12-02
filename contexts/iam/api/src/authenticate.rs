use super::{IamApi, unexpected::unexpected};
use axum::{
    extract::{Request, State},
    http::{StatusCode, header::AUTHORIZATION},
    middleware::Next,
    response::{IntoResponse, Response},
};
use edge_http::AuthenticatedAccount;
use iam_application::queries::verify_access_token::{
    VerifyAccessTokenError, VerifyAccessTokenQuery,
};
use kernel::Failure;

/// Middleware of `IamApi::protect`. Until R30 (D5), the 401 goes without a
/// body.
pub(crate) async fn handle(
    State(api): State<IamApi>,
    mut request: Request,
    next: Next,
) -> Response {
    let token = request
        .headers()
        .get(AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "));

    let Some(raw_token) = token else {
        return StatusCode::UNAUTHORIZED.into_response();
    };

    match api
        .verify_access_token
        .execute(VerifyAccessTokenQuery {
            token: raw_token.to_string(),
        })
        .await
    {
        Ok(response) => {
            request.extensions_mut().insert(AuthenticatedAccount {
                account_id: response.account_id,
            });
            next.run(request).await
        }
        Err(Failure::Expected(VerifyAccessTokenError::Unauthenticated(_))) => {
            StatusCode::UNAUTHORIZED.into_response()
        }
        // Tree B: not a 401. `unexpected` answers the 500 of D7 and reports
        // the `Fault` to the `FaultReporter`.
        Err(Failure::Unexpected(fault)) => unexpected(&fault, api.faults.as_ref()),
    }
}
