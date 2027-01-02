//! Characterization of the public `/auth/*` HTTP contract as it is on `main`.
//!
//! Tests marked "CURRENT BEHAVIOR" pin something that looks unintended. They
//! are here so the refactor does not change it by accident; changing them is
//! a conscious behavior change, not a refactor.

mod common;

use bizmoune_application::testing::{FakeClockAdapter, SpyVerificationCodeDeliveryAdapter};
use common::*;
use http::{Request, StatusCode, header};
use serde_json::json;
use std::{
    sync::Arc,
    time::{Duration, SystemTime},
};

// ---------- /auth/register ----------

#[tokio::test]
async fn register_returns_201_with_uuid_username_and_email() {
    let app = app().await;

    let response = register(&app, "ana", "ana@example.com", PASSWORD).await;

    assert_eq!(
        response.status,
        StatusCode::CREATED,
        "{}",
        response.raw_body
    );
    let body = response.body.as_object().unwrap();
    assert_eq!(body.len(), 3, "unexpected fields: {:?}", body.keys());
    assert_eq!(body["username"], "ana");
    assert_eq!(body["email"], "ana@example.com");
    let uuid = body["uuid"].as_str().unwrap();
    assert_eq!(uuid.len(), 36, "uuid: {uuid}");
    assert_eq!(uuid.matches('-').count(), 4, "uuid: {uuid}");
}

/// D48, closing D32: the registration queues the code in the outbox and
/// delivers nothing within the request; the dispatcher delivers it.
#[tokio::test]
async fn register_queues_the_code_and_delivers_nothing_within_the_request() {
    let delivery = Arc::new(SpyVerificationCodeDeliveryAdapter::new());
    let oasis = oasis_resending(
        delivery.clone(),
        Arc::new(FakeClockAdapter::at(SystemTime::now())),
    )
    .await;

    let response = register(&oasis.router, "ana", "ana@example.com", PASSWORD).await;
    let delivered_within_the_request = delivery.deliveries();
    oasis.events.dispatch_due().await.expect("a healthy outbox");

    assert_eq!(
        response.status,
        StatusCode::CREATED,
        "{}",
        response.raw_body
    );
    assert!(delivered_within_the_request.is_empty());
    assert_eq!(
        delivery.deliveries(),
        vec![("ana@example.com".to_string(), RESENT_CODES[0])]
    );
}

#[tokio::test]
async fn register_normalizes_email_to_lowercase_and_trims_username() {
    let app = app().await;

    let response = register(&app, "  ana  ", "  Ana@Example.COM ", PASSWORD).await;

    assert_eq!(
        response.status,
        StatusCode::CREATED,
        "{}",
        response.raw_body
    );
    assert_eq!(response.body["username"], "ana");
    assert_eq!(response.body["email"], "ana@example.com");
}

#[tokio::test]
async fn register_generates_a_different_uuid_per_account() {
    let app = app().await;

    let first = register(&app, "ana", "ana@example.com", PASSWORD).await;
    let second = register(&app, "bob", "bob@example.com", PASSWORD).await;

    assert_ne!(first.body["uuid"], second.body["uuid"]);
}

#[tokio::test]
async fn register_rejects_duplicated_email_with_409() {
    let app = app().await;
    register(&app, "ana", "ana@example.com", PASSWORD).await;

    let response = register(&app, "other", "ana@example.com", PASSWORD).await;

    assert_error(
        &response,
        StatusCode::CONFLICT,
        "IDENTITY_ACCOUNT_EMAIL_ALREADY_EXISTS",
        "This email is already in use.",
    );
}

#[tokio::test]
async fn register_rejects_duplicated_username_with_409() {
    let app = app().await;
    register(&app, "ana", "ana@example.com", PASSWORD).await;

    let response = register(&app, "ana", "other@example.com", PASSWORD).await;

    assert_error(
        &response,
        StatusCode::CONFLICT,
        "IDENTITY_ACCOUNT_USERNAME_ALREADY_EXISTS",
        "This username is already in use.",
    );
}

#[tokio::test]
async fn register_checks_email_before_username_when_both_are_taken() {
    let app = app().await;
    register(&app, "ana", "ana@example.com", PASSWORD).await;

    let response = register(&app, "ana", "ana@example.com", PASSWORD).await;

    assert_eq!(
        response.body["code"],
        "IDENTITY_ACCOUNT_EMAIL_ALREADY_EXISTS"
    );
}

#[tokio::test]
async fn register_rejects_same_email_with_different_casing_with_409() {
    let app = app().await;
    register(&app, "ana", "ana@example.com", PASSWORD).await;

    let response = register(&app, "other", "ANA@example.com", PASSWORD).await;

    assert_error(
        &response,
        StatusCode::CONFLICT,
        "IDENTITY_ACCOUNT_EMAIL_ALREADY_EXISTS",
        "This email is already in use.",
    );
}

#[tokio::test]
async fn register_rejects_same_username_with_surrounding_spaces_with_409() {
    let app = app().await;
    register(&app, "ana", "ana@example.com", PASSWORD).await;

    let response = register(&app, " ana ", "other@example.com", PASSWORD).await;

    assert_error(
        &response,
        StatusCode::CONFLICT,
        "IDENTITY_ACCOUNT_USERNAME_ALREADY_EXISTS",
        "This username is already in use.",
    );
}

/// D13 b (R31): the username is unique by its key, not by its casing. Before
/// R31 the second registration was a 201. The response keeps the username as
/// it was written.
#[tokio::test]
async fn register_rejects_same_username_with_different_casing_with_409() {
    let app = app().await;
    let first = register(&app, "Ana", "ana@example.com", PASSWORD).await;

    let response = register(&app, "ana", "other@example.com", PASSWORD).await;

    assert_eq!(first.status, StatusCode::CREATED, "{}", first.raw_body);
    assert_eq!(first.body["username"], "Ana");
    assert_error(
        &response,
        StatusCode::CONFLICT,
        "IDENTITY_ACCOUNT_USERNAME_ALREADY_EXISTS",
        "This username is already in use.",
    );
}

/// Format before conflict: an invalid username is a 400 even if the email is
/// taken.
#[tokio::test]
async fn register_rejects_invalid_username_before_checking_taken_email() {
    let app = app().await;
    register(&app, "ana", "ana@example.com", PASSWORD).await;

    let response = register(&app, "ab", "ana@example.com", PASSWORD).await;

    assert_error(
        &response,
        StatusCode::BAD_REQUEST,
        "IDENTITY_INVALID_USERNAME",
        "Please enter a valid username.",
    );
}

#[tokio::test]
async fn register_rejects_password_shorter_than_8_chars() {
    let app = app().await;

    let response = register(&app, "ana", "ana@example.com", "1234567").await;

    assert_error(
        &response,
        StatusCode::BAD_REQUEST,
        "IDENTITY_PASSWORD_TOO_SHORT",
        "Password must be at least 8 characters long.",
    );
}

#[tokio::test]
async fn register_accepts_password_of_exactly_8_chars() {
    let app = app().await;

    let response = register(&app, "ana", "ana@example.com", "12345678").await;

    assert_eq!(
        response.status,
        StatusCode::CREATED,
        "{}",
        response.raw_body
    );
}

/// 4 characters, 8 bytes: the minimum counts characters.
#[tokio::test]
async fn register_rejects_password_of_4_multibyte_characters() {
    let app = app().await;

    let response = register(&app, "ana", "ana@example.com", "ññññ").await;

    assert_error(
        &response,
        StatusCode::BAD_REQUEST,
        "IDENTITY_PASSWORD_TOO_SHORT",
        "Password must be at least 8 characters long.",
    );
}

#[tokio::test]
async fn register_validates_password_before_username_and_email() {
    let app = app().await;

    let response = register(&app, "x", "not-an-email", "short").await;

    assert_eq!(response.body["code"], "IDENTITY_PASSWORD_TOO_SHORT");
}

#[tokio::test]
async fn register_rejects_invalid_usernames() {
    let app = app().await;

    for username in [
        "",
        "   ",
        "ab",
        "a b c",
        &"a".repeat(33),
        "Анна",
        "Ａｎａ",
        "ana!",
    ] {
        let response = register(&app, username, "ana@example.com", PASSWORD).await;

        assert_error(
            &response,
            StatusCode::BAD_REQUEST,
            "IDENTITY_INVALID_USERNAME",
            "Please enter a valid username.",
        );
    }
}

/// D33: only Latin letters (basic and Latin-1), digits, `.`, `_` and `-`.
/// Before D33 each of these was a 201.
#[tokio::test]
async fn register_rejects_username_outside_the_allowed_characters_with_400() {
    let app = app().await;

    // Another script, Cyrillic «А» mixed with Latin, fullwidth, a symbol.
    for username in ["Анна", "\u{410}na", "Ａｎａ", "ana+b"] {
        let response = register(&app, username, "ana@example.com", PASSWORD).await;

        assert_error(
            &response,
            StatusCode::BAD_REQUEST,
            "IDENTITY_INVALID_USERNAME",
            "Please enter a valid username.",
        );
    }
}

/// D33: the composed «é» (U+00E9) and «e» plus U+0301 are the same
/// username, both ways. Before D33 the second registration was a 201.
#[tokio::test]
async fn register_rejects_the_decomposed_form_of_a_taken_username_with_409() {
    for (taken, attempt) in [("Jos\u{e9}", "Jose\u{301}"), ("Jose\u{301}", "Jos\u{e9}")] {
        let app = app().await;
        register(&app, taken, "jose@example.com", PASSWORD).await;

        let response = register(&app, attempt, "other@example.com", PASSWORD).await;

        assert_error(
            &response,
            StatusCode::CONFLICT,
            "IDENTITY_ACCOUNT_USERNAME_ALREADY_EXISTS",
            "This username is already in use.",
        );
    }
}

/// D33: the key folds «ß» into «ss», both ways. Before D33 the second
/// registration was a 201.
#[tokio::test]
async fn register_rejects_strasse_when_the_eszett_form_is_taken_with_409() {
    for (taken, attempt) in [
        ("Straße", "STRASSE"),
        ("Straße", "Strasse"),
        ("Strasse", "Straße"),
    ] {
        let app = app().await;
        register(&app, taken, "strasse@example.com", PASSWORD).await;

        let response = register(&app, attempt, "other@example.com", PASSWORD).await;

        assert_error(
            &response,
            StatusCode::CONFLICT,
            "IDENTITY_ACCOUNT_USERNAME_ALREADY_EXISTS",
            "This username is already in use.",
        );
    }
}

#[tokio::test]
async fn register_accepts_username_length_bounds() {
    let app = app().await;

    let short = register(&app, "abc", "a@example.com", PASSWORD).await;
    let long = register(&app, &"b".repeat(32), "b@example.com", PASSWORD).await;

    assert_eq!(short.status, StatusCode::CREATED, "{}", short.raw_body);
    assert_eq!(long.status, StatusCode::CREATED, "{}", long.raw_body);
}

/// 2 characters, 3 bytes: the minimum counts characters.
#[tokio::test]
async fn register_rejects_username_of_2_multibyte_characters() {
    let app = app().await;

    let response = register(&app, "ñu", "ana@example.com", PASSWORD).await;

    assert_error(
        &response,
        StatusCode::BAD_REQUEST,
        "IDENTITY_INVALID_USERNAME",
        "Please enter a valid username.",
    );
}

/// 32 characters, 64 bytes: the limit counts characters.
#[tokio::test]
async fn register_accepts_username_of_32_accented_characters() {
    let app = app().await;

    let response = register(&app, &"é".repeat(32), "ana@example.com", PASSWORD).await;

    assert_eq!(
        response.status,
        StatusCode::CREATED,
        "{}",
        response.raw_body
    );
}

#[tokio::test]
async fn register_rejects_invalid_emails() {
    let app = app().await;

    for email in [
        "",
        "plain",
        "a@b",
        "@example.com",
        "ana@",
        "a@b@example.com",
    ] {
        let response = register(&app, "ana", email, PASSWORD).await;

        assert_error(
            &response,
            StatusCode::BAD_REQUEST,
            "IDENTITY_INVALID_EMAIL",
            "Please enter a valid email address.",
        );
    }
}

#[tokio::test]
async fn register_with_missing_field_returns_422() {
    let app = app().await;

    let response = send(
        &app,
        post_json(
            "/auth/register",
            json!({ "username": "ana", "password": PASSWORD }),
        ),
    )
    .await;

    assert_eq!(response.status, StatusCode::UNPROCESSABLE_ENTITY);
}

#[tokio::test]
async fn register_with_malformed_json_returns_400() {
    let app = app().await;
    let request = Request::post("/auth/register")
        .header(header::CONTENT_TYPE, "application/json")
        .body("{not json".into())
        .unwrap();

    let response = send(&app, request).await;

    assert_eq!(response.status, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn register_without_json_content_type_returns_415() {
    let app = app().await;
    let request = Request::post("/auth/register")
        .body(
            json!({ "username": "ana", "email": "ana@example.com", "password": PASSWORD })
                .to_string()
                .into(),
        )
        .unwrap();

    let response = send(&app, request).await;

    assert_eq!(response.status, StatusCode::UNSUPPORTED_MEDIA_TYPE);
}

// ---------- /auth/authenticate ----------

async fn authenticate(app: &axum::Router, username: &str, password: &str) -> TestResponse {
    send(
        app,
        post_json(
            "/auth/authenticate",
            json!({ "username": username, "password": password }),
        ),
    )
    .await
}

#[tokio::test]
async fn authenticate_unknown_username_returns_401_login_failed() {
    let app = app().await;

    let response = authenticate(&app, "ghost", PASSWORD).await;

    assert_error(
        &response,
        StatusCode::UNAUTHORIZED,
        "IDENTITY_LOGIN_FAILED",
        "The username or password is incorrect.",
    );
}

#[tokio::test]
async fn authenticate_with_wrong_password_returns_401_login_failed() {
    let app = app().await;
    register(&app, "ana", "ana@example.com", PASSWORD).await;

    let response = authenticate(&app, "ana", "wrong-password").await;

    assert_error(
        &response,
        StatusCode::UNAUTHORIZED,
        "IDENTITY_LOGIN_FAILED",
        "The username or password is incorrect.",
    );
}

#[tokio::test]
async fn authenticate_unverified_account_returns_401_cannot_authenticate() {
    let app = app().await;
    register(&app, "ana", "ana@example.com", PASSWORD).await;

    let response = authenticate(&app, "ana", PASSWORD).await;

    assert_error(
        &response,
        StatusCode::UNAUTHORIZED,
        "IDENTITY_CANNOT_AUTHENTICATE",
        "This account is not allowed to sign in at the moment.",
    );
}

/// D10: the username is looked up trimmed, as the registration stores it.
/// The account is unverified, so finding it with the right password answers
/// CANNOT_AUTHENTICATE instead of LOGIN_FAILED.
#[tokio::test]
async fn authenticate_finds_the_account_with_surrounding_spaces_in_the_username() {
    let app = app().await;
    register(&app, "ana", "ana@example.com", PASSWORD).await;

    let response = authenticate(&app, "  ana  ", PASSWORD).await;

    assert_error(
        &response,
        StatusCode::UNAUTHORIZED,
        "IDENTITY_CANNOT_AUTHENTICATE",
        "This account is not allowed to sign in at the moment.",
    );
}

/// D13 b (R31), with the whole flow: "Ana" registers and verifies, and signs
/// in as "ANA" with a token for her account. Before R31 this was a 401
/// IDENTITY_LOGIN_FAILED.
#[tokio::test]
async fn authenticate_finds_the_account_with_a_username_in_another_casing() {
    let app = app().await;
    let registered = register(&app, "Ana", "ana@example.com", PASSWORD).await;
    let verified = verify(&app, "ana@example.com", VERIFICATION_CODE).await;

    let authenticated = authenticate(&app, "ANA", PASSWORD).await;

    assert_eq!(verified.status, StatusCode::OK, "{}", verified.raw_body);
    assert_eq!(
        authenticated.status,
        StatusCode::OK,
        "{}",
        authenticated.raw_body
    );
    let token = authenticated.body["token"].as_str().expect("token");
    assert_eq!(subject_of(token), registered.body["uuid"]);
}

/// D33, with the whole flow: "José" registers composed, verifies, and signs
/// in with the decomposed form, with a token for that account; a wrong
/// password is a 401. Before D33 both were a 401 against the decoy (D6).
#[tokio::test]
async fn authenticate_finds_the_account_with_the_decomposed_form() {
    let app = app().await;
    let registered = register(&app, "Jos\u{e9}", "jose@example.com", PASSWORD).await;
    verify(&app, "jose@example.com", VERIFICATION_CODE).await;

    let authenticated = authenticate(&app, "Jose\u{301}", PASSWORD).await;
    let wrong = authenticate(&app, "Jose\u{301}", "wrong-password").await;

    assert_eq!(
        authenticated.status,
        StatusCode::OK,
        "{}",
        authenticated.raw_body
    );
    let token = authenticated.body["token"].as_str().expect("token");
    assert_eq!(subject_of(token), registered.body["uuid"]);
    assert_eq!(wrong.status, StatusCode::UNAUTHORIZED, "{}", wrong.raw_body);
}

/// D33: "STRASSE" finds "Straße". The account is unverified, so the right
/// password answers CANNOT_AUTHENTICATE instead of LOGIN_FAILED. Before D33
/// this was a LOGIN_FAILED against the decoy (D6).
#[tokio::test]
async fn authenticate_finds_the_account_with_double_s() {
    let app = app().await;
    register(&app, "Straße", "strasse@example.com", PASSWORD).await;

    let response = authenticate(&app, "STRASSE", PASSWORD).await;

    assert_error(
        &response,
        StatusCode::UNAUTHORIZED,
        "IDENTITY_CANNOT_AUTHENTICATE",
        "This account is not allowed to sign in at the moment.",
    );
}

/// Not a valid username (inner space): answered like an unknown username.
#[tokio::test]
async fn authenticate_with_malformed_username_returns_401_login_failed() {
    let app = app().await;

    let response = authenticate(&app, "a b", PASSWORD).await;

    assert_error(
        &response,
        StatusCode::UNAUTHORIZED,
        "IDENTITY_LOGIN_FAILED",
        "The username or password is incorrect.",
    );
}

/// Authentication looks the account up by username only.
#[tokio::test]
async fn authenticate_by_email_returns_401() {
    let app = app().await;
    register(&app, "ana", "ana@example.com", PASSWORD).await;

    let response = authenticate(&app, "ana@example.com", PASSWORD).await;

    assert_eq!(response.status, StatusCode::UNAUTHORIZED);
    assert_eq!(response.body["code"], "IDENTITY_LOGIN_FAILED");
}

// ---------- /auth/verify ----------

async fn verify(app: &axum::Router, email: &str, code: u32) -> TestResponse {
    send(
        app,
        post_json(
            "/auth/verify",
            json!({ "email": email, "validation_code": code }),
        ),
    )
    .await
}

#[tokio::test]
async fn verify_unknown_email_returns_404() {
    let app = app().await;

    let response = verify(&app, "ghost@example.com", 123_456).await;

    assert_error(
        &response,
        StatusCode::NOT_FOUND,
        "IDENTITY_ACCOUNT_NOT_FOUND",
        "No account was found with the provided information.",
    );
}

/// Not a valid email: answered like an unknown email, never as a 400.
#[tokio::test]
async fn verify_with_malformed_email_returns_404() {
    let app = app().await;

    let response = verify(&app, "not an email", 123_456).await;

    assert_error(
        &response,
        StatusCode::NOT_FOUND,
        "IDENTITY_ACCOUNT_NOT_FOUND",
        "No account was found with the provided information.",
    );
}

#[tokio::test]
async fn verify_with_code_out_of_6_digit_range_returns_400() {
    let app = app().await;
    register(&app, "ana", "ana@example.com", PASSWORD).await;

    for code in [0, 99_999, 1_000_000] {
        let response = verify(&app, "ana@example.com", code).await;

        assert_error(
            &response,
            StatusCode::BAD_REQUEST,
            "IDENTITY_INVALID_CODE_VALIDATION",
            "The verification code is invalid.",
        );
    }
}

/// D10: the email is looked up normalized. The real code is not exposed, so
/// an out-of-range code proves the account was found: the account is checked
/// before the code, and an unknown email would be a 404.
#[tokio::test]
async fn verify_finds_the_account_with_different_email_casing() {
    let app = app().await;
    register(&app, "ana", "ana@example.com", PASSWORD).await;

    let response = verify(&app, "ANA@Example.com", 0).await;

    assert_error(
        &response,
        StatusCode::BAD_REQUEST,
        "IDENTITY_INVALID_CODE_VALIDATION",
        "The verification code is invalid.",
    );
}

/// D10, as above, with surrounding spaces.
#[tokio::test]
async fn verify_finds_the_account_with_surrounding_spaces_in_the_email() {
    let app = app().await;
    register(&app, "ana", "ana@example.com", PASSWORD).await;

    let response = verify(&app, "  ana@example.com  ", 0).await;

    assert_error(
        &response,
        StatusCode::BAD_REQUEST,
        "IDENTITY_INVALID_CODE_VALIDATION",
        "The verification code is invalid.",
    );
}

/// A six-digit code other than the account's (`VERIFICATION_CODE`).
#[tokio::test]
async fn verify_with_wrong_code_returns_400_invalid_verification() {
    let app = app().await;
    register(&app, "ana", "ana@example.com", PASSWORD).await;

    let response = verify(&app, "ana@example.com", 100_000).await;

    assert_error(
        &response,
        StatusCode::BAD_REQUEST,
        "IDENTITY_WRONG_VERIFICATION_CODE",
        "Verification process is invalid.",
    );
}

/// The whole flow: the right code activates the account, and the account
/// signs in with a token for its id.
#[tokio::test]
async fn register_verify_and_authenticate_returns_a_token_for_the_account() {
    let app = app().await;
    let registered = register(&app, "ana", "ana@example.com", PASSWORD).await;

    let verified = verify(&app, "ana@example.com", VERIFICATION_CODE).await;
    let authenticated = authenticate(&app, "ana", PASSWORD).await;

    assert_eq!(verified.status, StatusCode::OK, "{}", verified.raw_body);
    assert_eq!(verified.raw_body, "null");
    assert_eq!(
        authenticated.status,
        StatusCode::OK,
        "{}",
        authenticated.raw_body
    );
    let body = authenticated.body.as_object().expect("JSON object");
    assert_eq!(body.len(), 1, "unexpected fields: {:?}", body.keys());
    let token = body["token"].as_str().expect("token");
    assert_eq!(subject_of(token), registered.body["uuid"]);
}

/// The whole flow with a resend (D23): the resent code activates the
/// account, the registration's code no longer does, and the account signs
/// in.
#[tokio::test]
async fn register_resend_and_verify_with_the_new_code_while_the_old_one_fails() {
    let app = app_resending(Arc::new(SpyVerificationCodeDeliveryAdapter::new())).await;
    let [old_code, new_code] = RESENT_CODES;
    let registered = register(&app, "ana", "ana@example.com", PASSWORD).await;

    let resent = resend(&app, "ana@example.com").await;
    let with_the_old_code = verify(&app, "ana@example.com", old_code).await;
    let with_the_new_code = verify(&app, "ana@example.com", new_code).await;
    let authenticated = authenticate(&app, "ana", PASSWORD).await;

    assert_eq!(resent.status, StatusCode::ACCEPTED, "{}", resent.raw_body);
    assert_error(
        &with_the_old_code,
        StatusCode::BAD_REQUEST,
        "IDENTITY_WRONG_VERIFICATION_CODE",
        "Verification process is invalid.",
    );
    assert_eq!(
        with_the_new_code.status,
        StatusCode::OK,
        "{}",
        with_the_new_code.raw_body
    );
    assert_eq!(
        authenticated.status,
        StatusCode::OK,
        "{}",
        authenticated.raw_body
    );
    let token = authenticated.body["token"].as_str().expect("token");
    assert_eq!(subject_of(token), registered.body["uuid"]);
}

/// A code other than `VERIFICATION_CODE`, for the failed attempts.
const WRONG_CODE: u32 = 100_000;

/// How long a code confirms (D24).
const CODE_LIFETIME: Duration = Duration::from_secs(30 * 60);

fn assert_invalid_verification(response: &TestResponse) {
    assert_error(
        response,
        StatusCode::BAD_REQUEST,
        "IDENTITY_WRONG_VERIFICATION_CODE",
        "Verification process is invalid.",
    );
}

fn assert_code_expired(response: &TestResponse) {
    assert_error(
        response,
        StatusCode::BAD_REQUEST,
        "IDENTITY_VERIFICATION_CODE_EXPIRED",
        "The verification code has expired. Please request a new one.",
    );
}

/// D25, D29: failed attempts 1 to 4 answer the 400 of a wrong code; the
/// fifth, the one that spends the code, answers that it expired.
#[tokio::test]
async fn verify_with_five_wrong_codes_returns_invalid_verification_four_times_then_code_expired() {
    let app = app().await;
    register(&app, "ana", "ana@example.com", PASSWORD).await;

    for attempt in 1..=4 {
        let response = verify(&app, "ana@example.com", WRONG_CODE).await;

        assert_eq!(
            response.status,
            StatusCode::BAD_REQUEST,
            "attempt {attempt}"
        );
        assert_invalid_verification(&response);
    }
    let fifth = verify(&app, "ana@example.com", WRONG_CODE).await;

    assert_code_expired(&fifth);
}

/// D29: once the code ran out of attempts, even the right one answers that
/// it expired, and the account cannot sign in.
#[tokio::test]
async fn verify_with_the_right_code_after_five_wrong_ones_returns_code_expired() {
    let app = app().await;
    register(&app, "ana", "ana@example.com", PASSWORD).await;
    for _ in 0..5 {
        verify(&app, "ana@example.com", WRONG_CODE).await;
    }

    let response = verify(&app, "ana@example.com", VERIFICATION_CODE).await;
    let authenticated = authenticate(&app, "ana", PASSWORD).await;

    assert_code_expired(&response);
    assert_eq!(authenticated.status, StatusCode::UNAUTHORIZED);
}

/// D24: at exactly 30 minutes, the right code still verifies.
#[tokio::test]
async fn verify_with_the_right_code_at_thirty_minutes_returns_200() {
    let clock = Arc::new(FakeClockAdapter::at(SystemTime::now()));
    let app = app_at(clock.clone()).await;
    register(&app, "ana", "ana@example.com", PASSWORD).await;
    clock.advance(CODE_LIFETIME);

    let response = verify(&app, "ana@example.com", VERIFICATION_CODE).await;

    assert_eq!(response.status, StatusCode::OK, "{}", response.raw_body);
}

/// D24, D29: past 30 minutes, the right code answers that it expired.
#[tokio::test]
async fn verify_with_the_right_code_past_thirty_minutes_returns_code_expired() {
    let clock = Arc::new(FakeClockAdapter::at(SystemTime::now()));
    let app = app_at(clock.clone()).await;
    register(&app, "ana", "ana@example.com", PASSWORD).await;
    clock.advance(CODE_LIFETIME + Duration::from_secs(1));

    let response = verify(&app, "ana@example.com", VERIFICATION_CODE).await;

    assert_code_expired(&response);
}

/// D23, D25: a resend after the code ran out brings a new code with its
/// five attempts, and it verifies.
#[tokio::test]
async fn resend_after_the_code_ran_out_verifies_with_the_new_code() {
    let app = app_resending(Arc::new(SpyVerificationCodeDeliveryAdapter::new())).await;
    let [old_code, new_code] = RESENT_CODES;
    register(&app, "ana", "ana@example.com", PASSWORD).await;
    for _ in 0..5 {
        verify(&app, "ana@example.com", WRONG_CODE).await;
    }
    assert_code_expired(&verify(&app, "ana@example.com", old_code).await);

    let resent = resend(&app, "ana@example.com").await;
    let verified = verify(&app, "ana@example.com", new_code).await;

    assert_eq!(resent.status, StatusCode::ACCEPTED, "{}", resent.raw_body);
    assert_eq!(verified.status, StatusCode::OK, "{}", verified.raw_body);
}

/// D21: an account that is already verified answers 409.
#[tokio::test]
async fn verify_twice_returns_409_already_verified() {
    let app = app().await;
    register(&app, "ana", "ana@example.com", PASSWORD).await;
    let first = verify(&app, "ana@example.com", VERIFICATION_CODE).await;

    let second = verify(&app, "ana@example.com", VERIFICATION_CODE).await;

    assert_eq!(first.status, StatusCode::OK, "{}", first.raw_body);
    assert_error(
        &second,
        StatusCode::CONFLICT,
        "IDENTITY_ACCOUNT_ALREADY_VERIFIED",
        "This account is already verified.",
    );
}

#[tokio::test]
async fn verify_with_negative_or_string_code_returns_422() {
    let app = app().await;

    for code in [json!(-1), json!("123456")] {
        let response = send(
            &app,
            post_json(
                "/auth/verify",
                json!({ "email": "ana@example.com", "validation_code": code }),
            ),
        )
        .await;

        assert_eq!(response.status, StatusCode::UNPROCESSABLE_ENTITY, "{code}");
    }
}

// ---------- /auth/identify ----------

async fn identify(app: &axum::Router, identify: &str) -> TestResponse {
    send(
        app,
        post_json("/auth/identify", json!({ "identify": identify })),
    )
    .await
}

#[tokio::test]
async fn identify_by_username_returns_username_and_status() {
    let app = app().await;
    register(&app, "ana", "ana@example.com", PASSWORD).await;

    let response = identify(&app, "ana").await;

    assert_eq!(response.status, StatusCode::OK, "{}", response.raw_body);
    assert_eq!(
        response.body,
        json!({ "username": "ana", "status": "registered" })
    );
}

#[tokio::test]
async fn identify_by_email_returns_username_and_status() {
    let app = app().await;
    register(&app, "ana", "ana@example.com", PASSWORD).await;

    let response = identify(&app, "ana@example.com").await;

    assert_eq!(response.status, StatusCode::OK, "{}", response.raw_body);
    assert_eq!(
        response.body,
        json!({ "username": "ana", "status": "registered" })
    );
}

#[tokio::test]
async fn identify_unknown_returns_404() {
    let app = app().await;

    let response = identify(&app, "ghost").await;

    assert_error(
        &response,
        StatusCode::NOT_FOUND,
        "IDENTITY_ACCOUNT_NOT_FOUND",
        "No account was found with the provided information.",
    );
}

/// Neither an email nor a username: answered like an unknown account.
#[tokio::test]
async fn identify_with_malformed_identifier_returns_404() {
    let app = app().await;

    let response = identify(&app, "a b").await;

    assert_error(
        &response,
        StatusCode::NOT_FOUND,
        "IDENTITY_ACCOUNT_NOT_FOUND",
        "No account was found with the provided information.",
    );
}

/// D10 (R12b): the identifier is looked up normalized, as the registration
/// stores it. Before R12b this was a 404.
#[tokio::test]
async fn identify_with_different_email_casing_returns_200() {
    let app = app().await;
    register(&app, "ana", "ana@example.com", PASSWORD).await;

    let response = identify(&app, "ANA@example.com").await;

    assert_eq!(response.status, StatusCode::OK, "{}", response.raw_body);
    assert_eq!(
        response.body,
        json!({ "username": "ana", "status": "registered" })
    );
}

/// D10, with surrounding spaces in the email and in the username.
#[tokio::test]
async fn identify_with_surrounding_spaces_returns_200() {
    let app = app().await;
    register(&app, "ana", "ana@example.com", PASSWORD).await;

    for identifier in ["  ana@example.com  ", "  ana  "] {
        let response = identify(&app, identifier).await;

        assert_eq!(
            response.status,
            StatusCode::OK,
            "{identifier:?}: {}",
            response.raw_body
        );
        assert_eq!(
            response.body,
            json!({ "username": "ana", "status": "registered" })
        );
    }
}

/// D13 b (R31): found by the key of the username, and answered with the
/// username as it was registered, not as it was sent. Before R31 this was a
/// 404.
#[tokio::test]
async fn identify_with_a_username_in_another_casing_returns_the_registered_username() {
    let app = app().await;
    register(&app, "Ana", "ana@example.com", PASSWORD).await;

    let response = identify(&app, "aNA").await;

    assert_eq!(response.status, StatusCode::OK, "{}", response.raw_body);
    assert_eq!(
        response.body,
        json!({ "username": "Ana", "status": "registered" })
    );
}

/// D33: found with the decomposed form, and answered with the username as
/// it was registered. Before D33 this was a 404.
#[tokio::test]
async fn identify_with_the_decomposed_form_returns_the_registered_username() {
    let app = app().await;
    register(&app, "Jos\u{e9}", "jose@example.com", PASSWORD).await;

    let response = identify(&app, "Jose\u{301}").await;

    assert_eq!(response.status, StatusCode::OK, "{}", response.raw_body);
    assert_eq!(
        response.body,
        json!({ "username": "Jos\u{e9}", "status": "registered" })
    );
}

/// D33: "STRASSE" finds "Straße", answered as it was registered. Before D33
/// this was a 404.
#[tokio::test]
async fn identify_with_double_s_returns_the_eszett_username() {
    let app = app().await;
    register(&app, "Straße", "strasse@example.com", PASSWORD).await;

    let response = identify(&app, "STRASSE").await;

    assert_eq!(response.status, StatusCode::OK, "{}", response.raw_body);
    assert_eq!(
        response.body,
        json!({ "username": "Straße", "status": "registered" })
    );
}

#[tokio::test]
async fn auth_routes_do_not_require_a_token() {
    let app = app().await;

    let response = identify(&app, "ghost").await;

    assert_ne!(response.status, StatusCode::UNAUTHORIZED);
}

// ---------- routing ----------

/// CURRENT BEHAVIOR: the auth middleware of the protected router also wraps
/// the fallback, so an unknown route answers 401 to anonymous callers.
#[tokio::test]
async fn unknown_route_without_token_returns_401() {
    let app = app().await;

    let response = send(&app, post_json("/auth/sign-up", json!({}))).await;

    assert_unauthenticated(&response);
}

#[tokio::test]
async fn unknown_route_with_valid_token_returns_404() {
    let app = app().await;
    let auth = format!("Bearer {}", valid_token_for(ACCOUNT_ID));

    let response = send(&app, post_json_with_auth("/auth/sign-up", &auth, json!({}))).await;

    assert_eq!(response.status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn auth_routes_only_accept_post() {
    let app = app().await;

    for path in [
        "/auth/register",
        "/auth/authenticate",
        "/auth/verify",
        "/auth/identify",
    ] {
        let response = send(&app, Request::get(path).body("".into()).unwrap()).await;

        assert_eq!(response.status, StatusCode::METHOD_NOT_ALLOWED, "{path}");
    }
}

#[tokio::test]
async fn each_app_instance_has_its_own_in_memory_state() {
    let first = app().await;
    register(&first, "ana", "ana@example.com", PASSWORD).await;

    let second = app().await;
    let response = register(&second, "ana", "ana@example.com", PASSWORD).await;

    assert_eq!(response.status, StatusCode::CREATED);
}

// ---------- /auth/verification-code/resend ----------

/// The `code` and message of the 429 (D31), with its `Retry-After`.
fn assert_rate_limited(response: &TestResponse, retry_after: &str) {
    assert_eq!(
        response.status,
        StatusCode::TOO_MANY_REQUESTS,
        "body: {}",
        response.raw_body
    );
    assert_eq!(response.retry_after.as_deref(), Some(retry_after));
    assert_eq!(
        response.content_type.as_deref(),
        Some("application/problem+json")
    );
    assert_eq!(
        response.body,
        json!({
            "type": "/problems/too-many-requests",
            "title": "Too many requests",
            "status": 429,
            "detail": "Too many requests. Please try again later.",
            "code": "IDENTITY_RATE_LIMITED",
        })
    );
}

/// D23, D48: 202 without a body. The new code is queued in the outbox, not
/// delivered within the request: it goes to the account's email when the
/// dispatcher runs.
#[tokio::test]
async fn resend_for_an_unverified_account_returns_202_and_queues_a_new_code() {
    let delivery = Arc::new(SpyVerificationCodeDeliveryAdapter::new());
    let oasis = oasis_resending(
        delivery.clone(),
        Arc::new(FakeClockAdapter::at(SystemTime::now())),
    )
    .await;
    register(&oasis.router, "ana", "Ana@Example.com", PASSWORD).await;

    let response = resend(&oasis.router, "  ana@example.COM ").await;
    let delivered_within_the_requests = delivery.deliveries();
    oasis.events.dispatch_due().await.expect("a healthy outbox");

    assert_eq!(
        response.status,
        StatusCode::ACCEPTED,
        "{}",
        response.raw_body
    );
    assert_eq!(response.raw_body, "");
    assert!(delivered_within_the_requests.is_empty());
    assert_eq!(
        delivery.deliveries(),
        vec![
            ("ana@example.com".to_string(), RESENT_CODES[0]),
            ("ana@example.com".to_string(), RESENT_CODES[1]),
        ]
    );
}

/// D27: as in verify, an unknown or malformed email is a 404.
#[tokio::test]
async fn resend_for_an_unknown_or_malformed_email_returns_404() {
    let app = app().await;

    for email in ["nobody@example.com", "not an email"] {
        let response = resend(&app, email).await;

        assert_error(
            &response,
            StatusCode::NOT_FOUND,
            "IDENTITY_ACCOUNT_NOT_FOUND",
            "No account was found with the provided information.",
        );
    }
}

#[tokio::test]
async fn resend_for_a_verified_account_returns_409_already_verified() {
    let app = app().await;
    register(&app, "ana", "ana@example.com", PASSWORD).await;
    verify(&app, "ana@example.com", VERIFICATION_CODE).await;

    let response = resend(&app, "ana@example.com").await;

    assert_error(
        &response,
        StatusCode::CONFLICT,
        "IDENTITY_ACCOUNT_ALREADY_VERIFIED",
        "This account is already verified.",
    );
}

/// D48, replacing the 500 of 2b: resend queues the code, so a mail server
/// that is down changes no answer. The dispatcher tries again, later each
/// time, and the code arrives once the server is back.
#[tokio::test]
async fn resend_returns_202_while_the_smtp_is_down_and_the_code_arrives_when_it_is_back() {
    let delivery = Arc::new(SpyVerificationCodeDeliveryAdapter::failing());
    let clock = Arc::new(FakeClockAdapter::at(SystemTime::now()));
    let oasis = oasis_resending(delivery.clone(), clock.clone()).await;
    let registered = register(&oasis.router, "ana", "ana@example.com", PASSWORD).await;

    let response = resend(&oasis.router, "ana@example.com").await;
    let while_down = oasis.events.dispatch_due().await.expect("a healthy outbox");
    delivery.set_failing(false);
    let before_the_retry = oasis.events.dispatch_due().await.expect("a healthy outbox");
    clock.advance(Duration::from_secs(1));
    let after_the_retry = oasis.events.dispatch_due().await.expect("a healthy outbox");

    assert_eq!(registered.status, StatusCode::CREATED);
    assert_eq!(
        response.status,
        StatusCode::ACCEPTED,
        "{}",
        response.raw_body
    );
    assert_eq!((while_down.claimed, while_down.failed), (2, 2));
    assert_eq!(before_the_retry.claimed, 0);
    assert_eq!(after_the_retry.delivered, 2);
    // Two failed attempts while down, then the same two codes once back.
    let [code_of_register, code_of_resend] =
        RESENT_CODES.map(|code| ("ana@example.com".to_string(), code));
    assert_eq!(
        delivery.deliveries(),
        vec![
            code_of_register.clone(),
            code_of_resend.clone(),
            code_of_register,
            code_of_resend,
        ]
    );
}

/// D24, D48: a code that expired while the SMTP was down is not delivered
/// when it comes back: it no longer confirms. The event is done and never
/// taken again.
#[tokio::test]
async fn a_code_that_expired_while_the_smtp_was_down_is_not_delivered() {
    let delivery = Arc::new(SpyVerificationCodeDeliveryAdapter::failing());
    let clock = Arc::new(FakeClockAdapter::at(SystemTime::now()));
    let oasis = oasis_resending(delivery.clone(), clock.clone()).await;
    register(&oasis.router, "ana", "ana@example.com", PASSWORD).await;

    oasis.events.dispatch_due().await.expect("a healthy outbox");
    delivery.set_failing(false);
    clock.advance(Duration::from_secs(31 * 60));
    let once_back = oasis.events.dispatch_due().await.expect("a healthy outbox");
    clock.advance(Duration::from_secs(3600));
    let later = oasis.events.dispatch_due().await.expect("a healthy outbox");

    assert_eq!((once_back.claimed, once_back.failed), (1, 0));
    assert_eq!(later.claimed, 0);
    // Only the failed attempt, while the code was alive.
    assert_eq!(
        delivery.deliveries(),
        vec![("ana@example.com".to_string(), RESENT_CODES[0])]
    );
}

/// D31: 1 per minute per account, even from another IP.
#[tokio::test]
async fn a_second_resend_within_a_minute_returns_429_with_retry_after() {
    let app = app().await;
    register(&app, "ana", "ana@example.com", PASSWORD).await;
    let first = resend(&app, "ana@example.com").await;

    let second = resend_from(&app, "ana@example.com", client("198.51.100.2")).await;

    assert_eq!(first.status, StatusCode::ACCEPTED, "{}", first.raw_body);
    assert_rate_limited(&second, "60");
}

/// D31: 10 per hour per IP, across accounts. Another IP is not limited.
#[tokio::test]
async fn the_eleventh_resend_from_an_ip_within_an_hour_returns_429() {
    let app = app().await;
    let ip = client("192.0.2.7");
    for n in 0..11 {
        register(
            &app,
            &format!("user{n}"),
            &format!("user{n}@example.com"),
            PASSWORD,
        )
        .await;
    }
    for n in 0..10 {
        let response = resend_from(&app, &format!("user{n}@example.com"), ip).await;
        assert_eq!(
            response.status,
            StatusCode::ACCEPTED,
            "{n}: {}",
            response.raw_body
        );
    }

    let eleventh = resend_from(&app, "user10@example.com", ip).await;
    let from_another_ip = resend_from(&app, "user10@example.com", client("192.0.2.8")).await;

    assert_rate_limited(&eleventh, "3600");
    assert_eq!(from_another_ip.status, StatusCode::ACCEPTED);
}

// ---------- rate limits of identify, register, authenticate and verify (D30, D31) ----------

/// `POST path` with `body` from the connection of `ip`.
async fn post_from(
    app: &axum::Router,
    path: &str,
    body: serde_json::Value,
    ip: &str,
) -> TestResponse {
    send(app, post_json_from(path, body, client(ip))).await
}

/// D31: 5 per hour per IP. Another IP is not limited.
#[tokio::test]
async fn the_sixth_register_from_an_ip_within_an_hour_returns_429() {
    let app = app_with_d31_limits().await;
    let account = |n: u32| json!({ "username": format!("user{n}"), "email": format!("user{n}@example.com"), "password": PASSWORD });
    for n in 0..5 {
        let response = post_from(&app, "/auth/register", account(n), "192.0.2.7").await;
        assert_eq!(
            response.status,
            StatusCode::CREATED,
            "{n}: {}",
            response.raw_body
        );
    }

    let sixth = post_from(&app, "/auth/register", account(5), "192.0.2.7").await;
    let from_another_ip = post_from(&app, "/auth/register", account(5), "192.0.2.8").await;

    assert_rate_limited(&sixth, "3600");
    assert_eq!(from_another_ip.status, StatusCode::CREATED);
}

/// D27, D31: 20 per minute per IP. Another IP is not limited.
#[tokio::test]
async fn the_twenty_first_identify_from_an_ip_within_a_minute_returns_429() {
    let app = app_with_d31_limits().await;
    let body = || json!({ "identify": "nobody" });
    for n in 0..20 {
        let response = post_from(&app, "/auth/identify", body(), "192.0.2.7").await;
        assert_eq!(
            response.status,
            StatusCode::NOT_FOUND,
            "{n}: {}",
            response.raw_body
        );
    }

    let twenty_first = post_from(&app, "/auth/identify", body(), "192.0.2.7").await;
    let from_another_ip = post_from(&app, "/auth/identify", body(), "192.0.2.8").await;

    assert_rate_limited(&twenty_first, "60");
    assert_eq!(from_another_ip.status, StatusCode::NOT_FOUND);
}

/// D31: 10 per minute per IP, whatever the username. Another IP is not
/// limited.
#[tokio::test]
async fn the_eleventh_authenticate_from_an_ip_within_a_minute_returns_429() {
    let app = app_with_d31_limits().await;
    let body = |n: u32| json!({ "username": format!("user{n}"), "password": PASSWORD });
    for n in 0..10 {
        let response = post_from(&app, "/auth/authenticate", body(n), "192.0.2.7").await;
        assert_eq!(
            response.status,
            StatusCode::UNAUTHORIZED,
            "{n}: {}",
            response.raw_body
        );
    }

    let eleventh = post_from(&app, "/auth/authenticate", body(10), "192.0.2.7").await;
    let from_another_ip = post_from(&app, "/auth/authenticate", body(10), "192.0.2.8").await;

    assert_rate_limited(&eleventh, "60");
    assert_eq!(from_another_ip.status, StatusCode::UNAUTHORIZED);
}

/// D31: 5 per minute per username from each IP (#101). The username counts
/// by its canonical key (D13 b): another casing or surrounding spaces is the
/// same username and shares the limit. Another username is not limited.
#[tokio::test]
async fn the_sixth_authenticate_for_a_username_in_any_casing_from_an_ip_returns_429() {
    let app = app_with_d31_limits().await;
    register(&app, "Ana", "ana@example.com", PASSWORD).await;
    let attempt = |username: &str| json!({ "username": username, "password": "wrong-password" });
    for username in ["ana", "ANA", "Ana", "aNa", "anA"] {
        let response = post_from(&app, "/auth/authenticate", attempt(username), "192.0.2.7").await;
        assert_eq!(
            response.status,
            StatusCode::UNAUTHORIZED,
            "{username}: {}",
            response.raw_body
        );
    }

    let sixth = post_from(&app, "/auth/authenticate", attempt("  ANA "), "192.0.2.7").await;
    let another_username = post_from(&app, "/auth/authenticate", attempt("bob"), "192.0.2.7").await;

    assert_rate_limited(&sixth, "60");
    assert_eq!(another_username.status, StatusCode::UNAUTHORIZED);
}

/// D33 (noted in #101): the composed and decomposed forms of "Ána" are the
/// same username, so they share its limit from an IP.
#[tokio::test]
async fn the_sixth_authenticate_for_the_composed_and_decomposed_forms_of_a_username_returns_429() {
    let app = app_with_d31_limits().await;
    register(&app, "\u{c1}na", "ana@example.com", PASSWORD).await;
    let attempt = |username: &str| json!({ "username": username, "password": "wrong-password" });
    for username in [
        "\u{c1}na",
        "A\u{301}na",
        "\u{e1}na",
        "a\u{301}na",
        "\u{c1}NA",
    ] {
        let response = post_from(&app, "/auth/authenticate", attempt(username), "192.0.2.7").await;
        assert_eq!(
            response.status,
            StatusCode::UNAUTHORIZED,
            "{username:?}: {}",
            response.raw_body
        );
    }

    let sixth = post_from(
        &app,
        "/auth/authenticate",
        attempt("A\u{301}NA"),
        "192.0.2.7",
    )
    .await;

    assert_rate_limited(&sixth, "60");
}

/// The same username from two IPs has two counters (#101): spending the 5
/// attempts from one IP does not lock the account out from the other one.
#[tokio::test]
async fn spending_the_limit_of_a_username_from_one_ip_does_not_lock_out_another_ip() {
    let app = app_with_d31_limits().await;
    register(&app, "ana", "ana@example.com", PASSWORD).await;
    let wrong = json!({ "username": "ana", "password": "wrong-password" });
    for _ in 0..5 {
        post_from(&app, "/auth/authenticate", wrong.clone(), "192.0.2.7").await;
    }
    assert_rate_limited(
        &post_from(&app, "/auth/authenticate", wrong.clone(), "192.0.2.7").await,
        "60",
    );

    let from_another_ip = post_from(&app, "/auth/authenticate", wrong, "192.0.2.8").await;

    assert_eq!(
        from_another_ip.status,
        StatusCode::UNAUTHORIZED,
        "{}",
        from_another_ip.raw_body
    );
}

/// D30, D31: 20 per minute per IP. Another IP is not limited.
#[tokio::test]
async fn the_twenty_first_verify_from_an_ip_within_a_minute_returns_429() {
    let app = app_with_d31_limits().await;
    let body = || json!({ "email": "nobody@example.com", "validation_code": VERIFICATION_CODE });
    for n in 0..20 {
        let response = post_from(&app, "/auth/verify", body(), "192.0.2.7").await;
        assert_eq!(
            response.status,
            StatusCode::NOT_FOUND,
            "{n}: {}",
            response.raw_body
        );
    }

    let twenty_first = post_from(&app, "/auth/verify", body(), "192.0.2.7").await;
    let from_another_ip = post_from(&app, "/auth/verify", body(), "192.0.2.8").await;

    assert_rate_limited(&twenty_first, "60");
    assert_eq!(from_another_ip.status, StatusCode::NOT_FOUND);
}

/// Each route has its own counter by IP: spending the 20 identifies of a
/// minute does not limit register, authenticate or verify from that IP.
#[tokio::test]
async fn the_limit_of_one_route_does_not_limit_the_others_from_the_same_ip() {
    let app = app_with_d31_limits().await;
    let ip = "192.0.2.7";
    for _ in 0..20 {
        post_from(&app, "/auth/identify", json!({ "identify": "nobody" }), ip).await;
    }
    let limited = post_from(&app, "/auth/identify", json!({ "identify": "nobody" }), ip).await;
    assert_rate_limited(&limited, "60");

    let registered = post_from(
        &app,
        "/auth/register",
        json!({ "username": "ana", "email": "ana@example.com", "password": PASSWORD }),
        ip,
    )
    .await;
    let authenticated = post_from(
        &app,
        "/auth/authenticate",
        json!({ "username": "ana", "password": "wrong-password" }),
        ip,
    )
    .await;
    let verified = post_from(
        &app,
        "/auth/verify",
        json!({ "email": "ana@example.com", "validation_code": VERIFICATION_CODE }),
        ip,
    )
    .await;

    assert_eq!(
        registered.status,
        StatusCode::CREATED,
        "{}",
        registered.raw_body
    );
    assert_eq!(
        authenticated.status,
        StatusCode::UNAUTHORIZED,
        "{}",
        authenticated.raw_body
    );
    assert_eq!(verified.status, StatusCode::OK, "{}", verified.raw_body);
}
