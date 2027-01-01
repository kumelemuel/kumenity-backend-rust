//! The access tokens of the `oasis` over HTTP (D45, D46): the token that
//! `POST /auth/authenticate` issues (RS256, `typ` `at+jwt`, the `kid` of the
//! active key and the claims of RFC 9068, §2.2), the JWKS of
//! `GET /.well-known/jwks.json`, which verifies it on its own, and what the
//! middleware of the protected routes rejects.

mod common;

use axum::Router;
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use common::*;
use http::StatusCode;
use serde_json::{Value, json};
use std::time::{SystemTime, UNIX_EPOCH};

const JWKS: &str = "/.well-known/jwks.json";
const PROTECTED: &str = "/villages/register";

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("clock after the Unix epoch")
        .as_secs()
}

/// Registers, verifies and signs in `ana`: the token the API issues.
async fn issued_token(app: &Router) -> (String, Value) {
    let registered = register(app, "ana", "ana@example.com", PASSWORD).await;
    let verified = send(
        app,
        post_json(
            "/auth/verify",
            json!({ "email": "ana@example.com", "validation_code": VERIFICATION_CODE }),
        ),
    )
    .await;
    assert_eq!(verified.status, StatusCode::OK, "{}", verified.raw_body);
    let authenticated = send(
        app,
        post_json(
            "/auth/authenticate",
            json!({ "username": "ana", "password": PASSWORD }),
        ),
    )
    .await;
    assert_eq!(
        authenticated.status,
        StatusCode::OK,
        "{}",
        authenticated.raw_body
    );
    let token = authenticated.body["token"]
        .as_str()
        .expect("token")
        .to_string();
    (token, registered.body["uuid"].clone())
}

fn claims_of(token: &str) -> Value {
    let payload = token.split('.').nth(1).expect("three parts");
    serde_json::from_slice(&URL_SAFE_NO_PAD.decode(payload).expect("base64url")).expect("JSON")
}

/// `POST /villages/register` with `Bearer token`.
async fn create_with(app: &Router, token: &str) -> TestResponse {
    send(
        app,
        post_json_with_auth(
            PROTECTED,
            &format!("Bearer {token}"),
            json!({ "slug": "rustaceans", "name": "Rustaceans", "is_public": true }),
        ),
    )
    .await
}

async fn assert_rejected(token: &str) {
    let app = app().await;

    let response = create_with(&app, token).await;

    assert_unauthenticated(&response);
}

async fn assert_accepted(token: &str) {
    let app = app().await;

    let response = create_with(&app, token).await;

    assert_eq!(response.status, StatusCode::OK, "{}", response.raw_body);
}

// ---------- the token of /auth/authenticate ----------

#[tokio::test]
async fn authenticate_issues_an_rs256_at_jwt_with_the_kid_of_the_active_key() {
    let app = app().await;

    let (token, _) = issued_token(&app).await;

    let header = header_of(&token);
    assert_eq!(header["alg"], "RS256");
    assert_eq!(header["typ"], "at+jwt");
    assert_eq!(header["kid"], kid_of(KEY_A));
}

#[tokio::test]
async fn authenticate_issues_the_claims_of_rfc_9068() {
    let app = app().await;
    let before = now();

    let (token, uuid) = issued_token(&app).await;

    let claims = claims_of(&token);
    let mut names: Vec<&str> = claims
        .as_object()
        .expect("an object")
        .keys()
        .map(String::as_str)
        .collect();
    names.sort_unstable();
    assert_eq!(
        names,
        ["aud", "client_id", "exp", "iat", "iss", "jti", "sub"]
    );
    assert_eq!(claims["iss"], ISSUER);
    assert_eq!(claims["aud"], ISSUER);
    assert_eq!(claims["client_id"], ISSUER);
    assert_eq!(claims["sub"], uuid);
    let iat = claims["iat"].as_u64().expect("iat");
    assert!(iat >= before && iat <= now(), "{iat}");
    assert_eq!(claims["exp"].as_u64(), Some(iat + 3600));
    assert!(claims["jti"].as_str().is_some_and(|jti| !jti.is_empty()));
}

#[tokio::test]
async fn the_issued_token_opens_the_protected_routes() {
    let app = app().await;
    let (token, _) = issued_token(&app).await;

    let response = create_with(&app, &token).await;

    assert_eq!(response.status, StatusCode::OK, "{}", response.raw_body);
}

// ---------- GET /.well-known/jwks.json ----------

#[tokio::test]
async fn the_jwks_publishes_the_public_key_of_every_key_of_the_directory() {
    let app = app().await;

    let response = send(&app, get(JWKS)).await;

    assert_eq!(response.status, StatusCode::OK, "{}", response.raw_body);
    assert_eq!(response.content_type.as_deref(), Some("application/json"));
    let keys = response.body["keys"].as_array().expect("keys");
    let mut kids: Vec<&str> = keys
        .iter()
        .map(|key| key["kid"].as_str().expect("kid"))
        .collect();
    kids.sort_unstable();
    let mut expected = [kid_of(KEY_A), kid_of(KEY_B)];
    expected.sort_unstable();
    assert_eq!(kids, expected);
    for key in keys {
        let mut members: Vec<&str> = key
            .as_object()
            .expect("a JWK")
            .keys()
            .map(String::as_str)
            .collect();
        members.sort_unstable();
        // Only public members: no `d`, `p`, `q`, `dp`, `dq` nor `qi`.
        assert_eq!(members, ["alg", "e", "kid", "kty", "n", "use"], "{key}");
        assert_eq!(key["kty"], "RSA");
        assert_eq!(key["use"], "sig");
        assert_eq!(key["alg"], "RS256");
    }
}

#[tokio::test]
async fn the_jwks_needs_no_token() {
    let app = app().await;

    let response = send(&app, get(JWKS)).await;

    assert_eq!(response.status, StatusCode::OK, "{}", response.raw_body);
}

/// What a third party does: takes from the JWKS the key of the `kid` and
/// checks the token with it alone, with `RS256`, the issuer and the
/// audience.
#[tokio::test]
async fn the_jwks_alone_verifies_the_issued_token() {
    let app = app().await;
    let (token, uuid) = issued_token(&app).await;
    let jwks: jsonwebtoken::jwk::JwkSet =
        serde_json::from_value(send(&app, get(JWKS)).await.body).expect("a JWK Set");
    let kid = header_of(&token)["kid"].as_str().expect("kid").to_string();

    let jwk = jwks.find(&kid).expect("the key of the kid is published");
    let mut validation = jsonwebtoken::Validation::new(jsonwebtoken::Algorithm::RS256);
    validation.set_issuer(&[ISSUER]);
    validation.set_audience(&[ISSUER]);
    let decoded = jsonwebtoken::decode::<Value>(
        &token,
        &jsonwebtoken::DecodingKey::from_jwk(jwk).expect("an RSA public key"),
        &validation,
    )
    .expect("verifies with the JWKS");

    assert_eq!(decoded.claims["sub"], uuid);
}

// ---------- what the middleware rejects ----------

#[tokio::test]
async fn a_token_with_alg_none_is_rejected() {
    let header = json!({ "alg": "none", "typ": "at+jwt", "kid": kid_of(KEY_A) });
    let token = format!(
        "{}.{}.",
        URL_SAFE_NO_PAD.encode(header.to_string()),
        URL_SAFE_NO_PAD.encode(claims_for(ACCOUNT_ID, now() + 3600).to_string())
    );

    assert_rejected(&token).await;
}

/// An HS256 token with the `kid` of the active key, signed with `secret`.
fn hs256_token(secret: &[u8]) -> String {
    let mut header = jsonwebtoken::Header::new(jsonwebtoken::Algorithm::HS256);
    header.typ = Some("at+jwt".to_string());
    header.kid = Some(kid_of(KEY_A));
    jsonwebtoken::encode(
        &header,
        &claims_for(ACCOUNT_ID, now() + 3600),
        &jsonwebtoken::EncodingKey::from_secret(secret).expect("an HMAC key"),
    )
    .expect("HS256 signs")
}

#[tokio::test]
async fn an_hs256_token_is_rejected() {
    assert_rejected(&hs256_token(b"a-secret-of-thirty-two-bytes-or-more")).await;
}

/// The algorithm confusion attack: HS256 with the public key, which the
/// JWKS gives to anyone, as the secret: its `n` and its PEM.
#[tokio::test]
async fn an_hs256_token_signed_with_the_public_key_is_rejected() {
    let app = app().await;
    let jwks = send(&app, get(JWKS)).await.body;
    let active = jwks["keys"]
        .as_array()
        .expect("keys")
        .iter()
        .find(|key| key["kid"] == kid_of(KEY_A))
        .expect("the active key")
        .clone();
    let public_pem = public_pem_of(KEY_A);

    for secret in [
        active["n"].as_str().expect("n").as_bytes(),
        active.to_string().as_bytes(),
        public_pem.as_bytes(),
    ] {
        let response = create_with(&app, &hs256_token(secret)).await;
        assert_unauthenticated(&response);
    }
}

/// The public key of `pem` in PEM (SubjectPublicKeyInfo), as `openssl pkey
/// -pubout` writes it.
fn public_pem_of(pem: &str) -> String {
    let output = std::process::Command::new("openssl")
        .args(["pkey", "-pubout"])
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .spawn()
        .and_then(|mut child| {
            use std::io::Write;
            child
                .stdin
                .take()
                .expect("stdin")
                .write_all(pem.as_bytes())?;
            child.wait_with_output()
        })
        .expect("openssl writes the public key");
    String::from_utf8(output.stdout).expect("PEM is ASCII")
}

#[tokio::test]
async fn a_token_with_an_unknown_kid_is_rejected() {
    let token = signed_with(
        KEY_A,
        &header_with("an-unknown-kid"),
        &claims_for(ACCOUNT_ID, now() + 3600),
    );

    assert_rejected(&token).await;
}

#[tokio::test]
async fn a_token_of_a_key_outside_the_directory_is_rejected() {
    assert_rejected(&token_signed_with(FOREIGN_KEY, ACCOUNT_ID, now() + 3600)).await;
}

#[tokio::test]
async fn a_token_of_another_key_with_the_kid_of_the_active_one_is_rejected() {
    let token = signed_with(
        FOREIGN_KEY,
        &header_with(&kid_of(KEY_A)),
        &claims_for(ACCOUNT_ID, now() + 3600),
    );

    assert_rejected(&token).await;
}

#[tokio::test]
async fn a_token_without_typ_at_jwt_is_rejected() {
    let mut header = header_with(&kid_of(KEY_A));
    header.typ = Some("JWT".to_string());

    assert_rejected(&signed_with(
        KEY_A,
        &header,
        &claims_for(ACCOUNT_ID, now() + 3600),
    ))
    .await;
}

#[tokio::test]
async fn a_token_of_another_issuer_or_audience_is_rejected() {
    for (claim, value) in [
        ("iss", "https://another.example"),
        ("aud", "https://a-village.example"),
    ] {
        let mut claims = claims_for(ACCOUNT_ID, now() + 3600);
        claims[claim] = json!(value);

        assert_rejected(&signed_with(KEY_A, &header_with(&kid_of(KEY_A)), &claims)).await;
    }
}

/// The old format (HS256 with `JWT_SECRET`, only `sub` and `exp`) is no
/// longer valid: a deliberate change of the contract.
#[tokio::test]
async fn a_token_of_the_old_format_is_rejected() {
    let token = jsonwebtoken::encode(
        &jsonwebtoken::Header::default(),
        &json!({ "sub": ACCOUNT_ID, "exp": now() + 3600 }),
        &jsonwebtoken::EncodingKey::from_secret(b"characterization-secret").expect("HMAC"),
    )
    .expect("HS256 signs");

    assert_rejected(&token).await;
}

// ---------- rotation ----------

/// `KEY_B` is in the directory but no longer the active key: the tokens it
/// signed stay valid until their `exp`.
#[tokio::test]
async fn a_token_of_a_key_still_in_the_directory_but_no_longer_active_is_accepted() {
    assert_accepted(&token_signed_with(KEY_B, ACCOUNT_ID, now() + 3600)).await;
}

#[tokio::test]
async fn an_expired_token_of_a_key_no_longer_active_is_rejected() {
    assert_rejected(&token_signed_with(KEY_B, ACCOUNT_ID, now() - 3600)).await;
}
