use std::time::SystemTime;

/// Reloj: capacidad técnica transversal (HEX-8).
///
/// El núcleo no lee la hora del sistema ni usa una librería de fechas: recibe
/// el instante de un `Clock`. El adaptador (`SystemClockAdapter`) vive en
/// infraestructura compartida (`infrastructure/system`). Los dobles de test
/// (`FixedClockAdapter`, hora fija; `FakeClockAdapter`, que avanza cuando el
/// test lo dice) van junto a los tests que los usan, como
/// `FixedIdGeneratorAdapter`. Hoy lo usa el limitador en memoria de
/// `edge-http` (D31).
pub trait Clock: Send + Sync {
    fn now(&self) -> SystemTime;
}
