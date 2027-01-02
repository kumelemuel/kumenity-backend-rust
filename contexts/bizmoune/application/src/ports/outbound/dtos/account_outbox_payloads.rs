//! Payloads de `AccountOutboxRepository`.

use bizmoune_domain::events::AccountEvent;

/// Un evento del outbox, con su número y los intentos fallidos de entrega
/// que lleva (D48). El número lo da el almacén, en orden de escritura.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AccountOutboxEntry {
    pub id: u64,
    pub event: AccountEvent,
    pub attempts: u32,
}
