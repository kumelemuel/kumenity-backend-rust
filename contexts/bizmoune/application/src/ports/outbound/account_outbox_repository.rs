use super::dtos::account_outbox_payloads::AccountOutboxClaim;
use kernel::{BoxFuture, Fault};
use std::time::SystemTime;

/// El outbox de `Account` (D48): los eventos que `AccountRepository` guardó
/// junto con su cuenta, en la misma transacción, esperando su entrega. Lo
/// lee el despachador, que los entrega al menos una vez.
///
/// Un evento está pendiente hasta que se procesa (`mark_processed`) o se
/// aparta (`set_aside`); en los dos casos no se vuelve a tomar y lo que tenga
/// de secreto se borra.
///
/// No declara errores (ERR-3): cualquier falla técnica es `Fault`.
pub trait AccountOutboxRepository: Send + Sync {
    /// Hasta `limit` eventos pendientes cuyo turno llegó en `now` (uno
    /// recién guardado ya lo tiene), en orden de escritura. A cada uno le
    /// corre el turno a `lease_until`, en la misma operación: otro
    /// despachador, o este mismo antes de ese momento, no lo vuelve a tomar.
    ///
    /// Un evento que el almacén ya no puede reconstituir (un dato corrupto)
    /// no hace fallar a los demás: vuelve en `unreadable`, con su id y la
    /// causa, sin el dato, y su turno también corre. Cuenta en el `limit`.
    /// Un evento de un tipo que esta versión no conoce no se toma: es de una
    /// versión más nueva.
    fn claim_due<'a>(
        &'a self,
        now: SystemTime,
        lease_until: SystemTime,
        limit: usize,
    ) -> BoxFuture<'a, Result<AccountOutboxClaim, Fault>>;

    /// El evento `id` se entregó en `at`: no se toma nunca más, y lo que
    /// tenga de secreto (el código sellado) se borra. Uno ya procesado o
    /// apartado queda como está y responde `Ok`: otro despachador pudo
    /// adelantarse. Un id desconocido es `Fault`.
    fn mark_processed<'a>(&'a self, id: u64, at: SystemTime) -> BoxFuture<'a, Result<(), Fault>>;

    /// La entrega del evento `id` falló: lleva `attempts` intentos fallidos y
    /// su turno pasa a `retry_at`. Uno ya procesado o apartado queda como
    /// está y responde `Ok`: no vuelve a la cola. Un id desconocido es
    /// `Fault`.
    fn schedule_retry<'a>(
        &'a self,
        id: u64,
        attempts: u32,
        retry_at: SystemTime,
    ) -> BoxFuture<'a, Result<(), Fault>>;

    /// El evento `id` no se puede procesar (no se lee): se aparta en `at`
    /// con su `cause`, que ya viene sin datos, para que lo vea una persona.
    /// No se toma nunca más, lo que tenga de secreto se borra y la purga no
    /// lo borra. Uno ya procesado o apartado queda como está y responde
    /// `Ok`. Un id desconocido es `Fault`.
    fn set_aside<'a>(
        &'a self,
        id: u64,
        cause: &'a str,
        at: SystemTime,
    ) -> BoxFuture<'a, Result<(), Fault>>;

    /// Borra los eventos procesados antes de `before` y responde cuántos
    /// borró. Los pendientes y los apartados quedan.
    fn purge_processed<'a>(&'a self, before: SystemTime) -> BoxFuture<'a, Result<u64, Fault>>;
}
