//! Baterías de contrato de los puertos salientes (TDD-2).
//!
//! Una por puerto. Cada caso es una función que recibe la fábrica del
//! adaptador, y la macro de cada batería genera un `#[test]` por caso. Los
//! casos son `async fn` y la macro recibe el `run` del caller, como en el
//! template.

pub mod access_token_service;
pub mod account_outbox_repository;
pub mod account_repository;
pub mod password_hashing_service;
pub mod verification_code_delivery_gateway;
pub mod verification_code_hashing_service;
pub mod verification_code_sealing_service;
pub mod verification_code_service;
