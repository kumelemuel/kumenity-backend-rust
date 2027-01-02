use bizmoune_domain::events::AccountEvent;
use kernel::{BoxFuture, Fault};

/// Puerto entrante (HEX-4) de las reacciones a los eventos de `Account`.
///
/// No lo invoca un cliente, sino el despachador del outbox
/// (`OutboxAccountEventDispatcher`, infraestructura). Por eso recibe el
/// evento de dominio: quien lo invoca ve `domain` (HEX-1). Un solo método,
/// `on`.
///
/// Corre fuera de la petición que guardó el evento, y al menos una vez (D48):
/// una reacción tiene que tolerar repetirse. Su falla es `Fault` (árbol B),
/// y el despachador reintenta el evento. No tiene árbol A.
pub trait AccountEventSubscriber: Send + Sync {
    fn on<'a>(&'a self, event: &'a AccountEvent) -> BoxFuture<'a, Result<(), Fault>>;
}
