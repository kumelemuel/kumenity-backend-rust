use super::{BizmouneApi, codes};
use axum::{
    extract::{Request, State},
    http::header::AUTHORIZATION,
    middleware::Next,
    response::{IntoResponse, Response},
};
use bizmoune_application::queries::verify_access_token::{
    VerifyAccessTokenError, VerifyAccessTokenQuery,
};
use edge_http::{AuthenticatedAccount, Problem, unexpected};
use kernel::Failure;

/// Middleware of `BizmouneApi::protect`. Every 401 carries the same Problem with
/// `IDENTITY_UNAUTHENTICATED` (D22): it does not say why the token was refused.
pub(crate) async fn handle(
    State(api): State<BizmouneApi>,
    mut request: Request,
    next: Next,
) -> Response {
    let token = request
        .headers()
        .get(AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "));

    let Some(raw_token) = token else {
        return unauthenticated();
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
        Err(Failure::Expected(VerifyAccessTokenError::Unauthenticated(_))) => unauthenticated(),
        // Tree B: not a 401. `unexpected` answers the 500 of D14 and reports
        // the `Fault` to the `FaultReporter`.
        Err(Failure::Unexpected(fault)) => unexpected(&fault, api.faults.as_ref())
            .with_code(codes::INTERNAL_ERROR)
            .into_response(),
    }
}

fn unauthenticated() -> Response {
    Problem::unauthorized()
        .with_code(codes::IDENTITY_UNAUTHENTICATED)
        .into_response()
}
