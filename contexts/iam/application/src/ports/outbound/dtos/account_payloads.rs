//! Payloads de `AccountRepository`.

/// Respuesta del almacén a un alta (PER-3). Que el email o el username ya
/// existan es éxito del puerto: el almacén respondió sobre su estado (ERR-3).
/// Qué hacer con eso lo decide el caso de uso (ERR-1).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccountInsertion {
    Inserted,
    /// Otra cuenta ya tiene el email: no se guardó nada.
    EmailTaken,
    /// Otra cuenta ya tiene el username, comparado por `Username::key()`: no
    /// se guardó nada.
    UsernameTaken,
}
