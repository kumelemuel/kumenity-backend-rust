use super::dtos::account_outbox_payloads::AccountOutboxEntry;
use kernel::{BoxFuture, Fault};
use std::time::SystemTime;

/// El outbox de `Account` (D48): los eventos que `AccountRepository` guardó
/// junto con su cuenta, en la misma transacción, esperando su entrega. Lo
/// lee el despachador, que los entrega al menos una vez.
///
/// No declara errores (ERR-3): cualquier falla técnica es `Fault`.
pub trait AccountOutboxRepository: Send + Sync {
    /// Hasta `limit` eventos sin procesar cuyo turno llegó en `now` (uno
    /// recién guardado ya lo tiene), en orden de escritura. A cada uno le
    /// corre el turno a `lease_until`, en la misma operación: otro
    /// despachador, o este mismo antes de ese momento, no lo vuelve a tomar.
    fn claim_due<'a>(
        &'a self,
        now: SystemTime,
        lease_until: SystemTime,
        limit: usize,
    ) -> BoxFuture<'a, Result<Vec<AccountOutboxEntry>, Fault>>;

    /// El evento `id` se entregó: no se toma nunca más, y lo que tenga de
    /// secreto (el código sellado) se borra. Uno ya procesado queda como está
    /// y responde `Ok`: otro despachador pudo adelantarse. Un id desconocido
    /// es `Fault`.
    fn mark_processed<'a>(&'a self, id: u64) -> BoxFuture<'a, Result<(), Fault>>;

    /// La entrega del evento `id` falló: lleva `attempts` intentos fallidos y
    /// su turno pasa a `retry_at`. Uno ya procesado queda como está y
    /// responde `Ok`: no vuelve a la cola. Un id desconocido es `Fault`.
    fn schedule_retry<'a>(
        &'a self,
        id: u64,
        attempts: u32,
        retry_at: SystemTime,
    ) -> BoxFuture<'a, Result<(), Fault>>;
}
