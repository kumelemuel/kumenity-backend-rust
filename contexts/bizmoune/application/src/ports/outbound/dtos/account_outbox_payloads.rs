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

/// Un evento del outbox que el almacén ya no puede reconstituir: su número y
/// la causa, sin el dato (ERR-4).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnreadableAccountOutboxEntry {
    pub id: u64,
    pub cause: String,
}

/// Lo que toma `claim_due`, cada parte en orden de escritura: los eventos que
/// se leen y los que no.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AccountOutboxClaim {
    pub entries: Vec<AccountOutboxEntry>,
    pub unreadable: Vec<UnreadableAccountOutboxEntry>,
}

impl AccountOutboxClaim {
    /// Cuántos eventos tomó, se lean o no.
    pub fn len(&self) -> usize {
        self.entries.len() + self.unreadable.len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}
