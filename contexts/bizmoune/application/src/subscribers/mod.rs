//! Reacciones a los eventos de `Account` (HEX-4, D48): cada una implementa
//! `AccountEventSubscriber` y orquesta como un handler. Las invoca el
//! despachador del outbox, fuera de la petición que guardó el evento.

pub mod deliver_verification_code;
