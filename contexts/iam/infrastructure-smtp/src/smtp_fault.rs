//! Fallas de SMTP como `Fault`, sin el mensaje del servidor ni del cliente
//! (ERR-4).
//!
//! El mensaje de un error de `lettre` puede llevar lo que respondió el
//! servidor, y el servidor puede repetir lo que se le mandó (un destinatario,
//! un fragmento del mensaje con el código). Del error queda solo su clase y
//! el código de respuesta SMTP, si lo hay: nunca su texto.

use kernel::Fault;
use lettre::transport::smtp::Error;

/// Un error del transporte SMTP, por su clase y su código de respuesta.
///
/// Cada error de lettre tiene una sola clase (su `Kind`), así que el orden
/// de la escalera no cambia el resultado. lettre clasifica un handshake de
/// TLS fallido como error de conexión, así que `error de TLS` queda para el
/// armado del conector. Las clases que los tests no provocan, y por qué,
/// están en `tests/smtp_dialogue.rs`.
pub(crate) fn fault(error: &Error) -> Fault {
    let kind = if error.is_timeout() {
        "sin respuesta a tiempo"
    } else if error.is_tls() {
        "error de TLS"
    } else if error.is_transient() {
        "rechazo transitorio del servidor"
    } else if error.is_permanent() {
        "rechazo permanente del servidor"
    } else if error.is_response() {
        "respuesta inválida del servidor"
    } else if error.is_client() {
        "error del cliente"
    } else {
        "error de conexión"
    };
    match error.status() {
        Some(code) => Fault::new(format!("smtp: {kind} ({code})")),
        None => Fault::new(format!("smtp: {kind}")),
    }
}

/// Un error al armar el mensaje o el transporte: `what` dice cuál, sin el
/// valor que lo provocó.
pub(crate) fn invalid(what: &'static str) -> Fault {
    Fault::new(format!("smtp: {what}"))
}
