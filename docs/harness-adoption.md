# Adopción del harness craft-backend: resumen final

La adopción de los principios craft-backend (HEX, ERR, TDD, VER y RS) **terminó el 2026-12-02 con P4**. Este documento ya no lleva el seguimiento de la adopción. Guarda lo que sigue vigente: el estado final, las reglas, cómo sincronizar con el harness y el trabajo pendiente. Todo lo demás está en el archivo:

- [`harness-adoption/archive.md`](harness-adoption/archive.md): lo cerrado. Incluye el inventario completo por regla, las decisiones D1 a D22, los puntos de replanificación P1 a P4, las sincronizaciones S1 a S7 y las fricciones. Al final está el texto completo de este documento antes de P4 («Documento vivo al cierre de la adopción»).
- [`harness-adoption/archive/`](harness-adoption/archive/): el detalle de cada rebanada desde R21. Las anteriores están en `archive.md`, §5.3.
- [`harness-adoption/costs.md`](harness-adoption/costs.md): el registro de costos, con una fila por rebanada, sincronización y replanificación.
- [`harness-adoption/ai-harness-proposals.md`](harness-adoption/ai-harness-proposals.md): las 13 propuestas de P4 para ai-harness, todas resueltas en 1.0.0 (S6), con su PR.

## Estado final

| Dato | Valor |
|---|---|
| Cierre | P4, 2026-12-02, sobre `90b87f0` (`main`, después de R31) |
| Harness | `tools/architecture` de ai-harness `v1.6.1`, como copia fiel de la plantilla sin el modo legacy (S7, 2026-12-10). Antes, `v1.0.1` (S6) |
| Auditoría final | `craft-backend:architecture-reviewer` sobre todo el repo: ningún hallazgo alto nuevo; 5 nuevos de severidad baja (HEX-7.16 a HEX-7.18, ERR-1.9 y VER-1.11) |
| Línea base | **Vacía** desde R28a (90be78c) |
| Exenciones de material | 3, del usuario (`tools/architecture/material-exempt.txt`): 2 de la adopción y 1 de S7. Las cuatro temporales de S7 se borraron, a pedido de sus tests, con los puntos 10 y 14 de «se hace» |
| Tests | 491 en verde (`cargo test --workspace --locked`), 163 de ellos de arquitectura |
| Inventario | 145 hallazgos: 133 resueltos, 3 descartados y 9 en la lista «se hace». Ninguno abierto |

## Reglas vigentes

- **La línea base tiene que quedar vacía.** `tools/architecture/baseline.txt` no tiene entradas, y ninguna rama agrega una. Una violación nueva se corrige en el mismo PR que la introduce.
- **La línea base solo crece en una sincronización con el harness.** Va en un PR propio, sin código de producción, con el análisis de cuatro grupos de la línea base vieja frente a la nueva: entradas que se mantienen, las que cambian de clave, las que desaparecen y las nuevas. Cada entrada nueva lleva un ID del inventario y el trabajo que la cierra. Si una entrada desaparece sin un cambio de formato que lo explique, el PR se detiene, porque puede ser un cierre en falso. Nunca crece en un PR de código.
- **Una exención la agrega una persona.** Solo el usuario escribe en `material-exempt.txt`, a mano (el hook `pre-edit` bloquea al agente). El agente sí puede borrar una exención cuando el test lo pide: eso endurece la verificación.

## Cómo sincronizar con un release nuevo del harness

Con `/craft-backend:adoption sincronizar <tag>` (§4 de la skill), en una sesión abierta con `CRAFT_BACKEND_BASELINE_INIT=1 claude` y con el plugin instalado en la versión del `<tag>`. Lo propio de este proyecto:

1. Rama desde `main` y PR propio, sin código de producción.
2. **Copia fiel.** Los tests de `tools/architecture` del tag se copian tal cual y después se borra el modo legacy entero, como dice el README del stack («Contextos legacy», «Se borra al terminar»): aquí no hay ningún contexto legacy, y desde 1.0.0 cada detector tiene su caso en `tests/fixtures/layered/`. Borrarlo no es una divergencia: la plantilla lo hace separable. `cargo test -p architecture --no-default-features` muestra antes el resultado, y `grep -rn legacy tools/architecture` solo deja las menciones a la sección del README. Solo se reformatean los `use`, con el `rustfmt.toml` del proyecto. Se conservan:
   - la línea propia de `baseline.txt` (los IDs están en este documento);
   - las exenciones de `material-exempt.txt` (de los dos archivos se copia la cabecera nueva).

   No hay divergencias de lógica con la plantilla (desde S6). Para verificar un movimiento se usa `check_moves.py` de la skill de adopción (`scripts/check_moves.py`), no una copia del repo.
3. Llenar la línea base con lo que imprimen los tests (`ARCH_BASELINE_PRINT=1 cargo test -p architecture --no-fail-fast -- --nocapture`) y compararla con la vieja (`compare_baseline.py`). El resultado de los cuatro grupos va en el PR. Si queda alguna entrada, cada una lleva su ID y pasa a la lista «se hace».
4. Revisar fuera de `tools/architecture` lo que cambió en la plantilla del stack (`Cargo.toml`, `clippy.toml`, `kernel/`, `edge/`, `infrastructure/`), y anotar qué se adopta.
5. Antes de abrir el PR: `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace --locked` y `ARCH_REQUIRE_MATERIAL=1 cargo test -p architecture`.
6. Agregar una fila en [`costs.md`](harness-adoption/costs.md), con `Tokens: pendiente` hasta que el usuario pase el `/cost`. Agregar otra en la tabla de §5.10 de [`archive.md`](harness-adoption/archive.md#510-sincronizaciones-con-el-harness). Si hay propuestas nuevas para ai-harness, van a `ai-harness-proposals.md` y se marcan como resueltas, con su PR, cuando un tag las corrija.

## Cierre del inventario

Ninguna fila queda abierta. Cada una termina en uno de tres estados: **se hace** (pasa a la lista de trabajo posterior a la adopción, con su tamaño), **aceptado** (no se corrige, y se dice por qué) o **descartado**. Tamaños: XS (<50 líneas), S (<200), M (<500), L (>500). Las filas con ID tienen su texto completo en [`archive.md`](harness-adoption/archive.md): las de antes de P4, en el «Documento vivo al cierre», y las de P4, en §5.9 («P4»).

**Resuelto en P4:** ERR-4.1. `.env` salió del índice en 0df9baa, y el usuario confirmó en P4 que rotó `JWT_SECRET` en cada entorno donde se usó.

### Se hace: trabajo posterior a la adopción

En el orden sugerido. Las de «antes del primer despliegue con usuarios» no hacen falta mientras no los haya (D20), pero bloquean ese despliegue.

| # | Trabajo | IDs | Tamaño | Cuándo |
|---|---|---|---|---|
| 1 | Contar caracteres, no bytes, en `Username` (3..=32), `PasswordPolicy` (mínimo 8) y `CommunityName` (5..=64). Hoy se rechazan nombres válidos con tildes o eñes, y una contraseña de 4 caracteres multibyte pasa el mínimo de 8. Un test de dominio multibyte por cada uno. | HEX-7.16, HEX-7.17, HEX-7.18 | S | **hecho** (3a24b34, 4cd5893, 16be65f) |
| 2 | Corregir el motivo de la exención de `err_1_application_errors_do_not_implement_std_error`: «los 5 puertos salientes… (ERR-3.4, ERR-3.5)». Lo hace el usuario, a mano. | VER-1.11 | XS | ya |
| 3 | Un test que exija que `catch_panics` vaya por dentro de `TraceLayer`: que capture los eventos de `tower_http::trace` y afirme que se registra el 500 del pánico. | TDD-1.10 | S | ya |
| 4 | Derivar el hash truncado de `truncated_hash_is_a_fault` sin depender del largo del hash de Argon2. | TDD-2.12 | XS | ya, o con el primer adaptador nuevo de `PasswordHashingService` |
| 5 | Renombrar la hoja `InvalidVerification` (p. ej. `WrongVerificationCode`): desde D21 solo significa «código incorrecto». No cambia el `code` HTTP. | (R30a) | XS | *(2027-01-01)* **Reemplazado por R1** (ADR 0006, «Renombres» en `docs/roadmap.md`). **Hecho** en #111: `WrongVerificationCode`, con `LoginFailed` → `SignInFailed` y `CannotAuthenticate` → `AuthenticationNotAllowed` |
| 6 | Renombrar el paquete `app` a `server`, como en la plantilla. Se conservó en R29b para mover la red de seguridad sin tocarla. Esa restricción terminó con la adopción. | (D9, R29b) | XS | ~~ya~~ *(2027-01-01)* **Sin efecto: lo reemplaza R2** (ADR 0006, «Renombres» en `docs/roadmap.md`). El paquete pasa a `oasis`, en `apps/oasis`, no a `server`: no se renombra a `server` |
| 7 | Reducir las features de `tokio` a las que usa cada crate (hoy `full`). Verificar con `cargo tree -e features`. *(S6)* La plantilla de 1.0.0 lo hace en `edge/http` (`[dev-dependencies]`: `macros` y `rt`). En `edge/http`, **hecho** (b058287, copia de la plantilla v1.0.1). Quedan `bizmoune-infrastructure` (antes `iam-infrastructure`, R3), `amenope-api` (antes `communities-api`, R4) y `apps/oasis` (antes `apps/server`, R2). | (fricción de R29) | S | ya, en los crates que quedan |
| 8 | `Debug` a mano en `HashedPassword` y en el código de verificación pendiente, que no los imprima: `Account` deriva `Debug` con los dos adentro. | (§4) | XS | **hecho** (#93): `HashedPassword` y `CodeValidation` imprimen `<oculto>` |
| 9 | `Problem::into_response` sin el `unwrap_or(500)`: el archivo viene de la plantilla, así que va primero a ai-harness (propuesta 4). *(S6)* La plantilla lo corrige desde 1.0.0 (ai-harness #49): `Problem` guarda el `StatusCode` y lo serializa como `u16`. Se adopta copiando ese cambio de `edge/http/src/problem.rs` (y el comentario de `with_code` de 1.0.1) en un PR de código. Es un refactor: el contrato HTTP no cambia y la red de seguridad lo fija. | ERR-1.9 | XS | **hecho** (ac1793f) |
| 10 | Declarar el duplicado en `save` (`AccountRepositoryError::Duplicate` y `CommunityRepositoryError::Duplicate`), con su caso en la batería, traducido a `Conflict`. Su cierre borra la exención del punto 2. *(S7)* La plantilla lo resuelve de otra forma desde 1.3.0: `insert` responde `{Inserted, SlugTaken}` (PER-3) y `save` solo actualiza, sin crear. Se adopta esa forma, como en `CommunityRepository` de la plantilla, con los casos de duplicado y de altas concurrentes en la batería. Su cierre borra también la exención de `per_3_insert_batteries_…`. | ERR-3.4, ERR-3.5 | S cada uno | **hecho** (11d242d, 21606bd): `insert` con `CommunityInsertion` y `AccountInsertion`; `save` solo actualiza y no cambia las claves únicas. Se borró la exención de `per_3_insert_batteries_…`. La de `err_1_…` sigue: las respuestas de `insert` no son errores declarados |
| 11 | Cerrar la enumeración por `/auth/identify` y `/auth/verify`: hoy responden 404 o 200 según exista la cuenta. Pide una decisión de producto. | (§4, P1) | S | antes del primer despliegue con usuarios. *(2026-12-22)* **Aceptado por diseño, D27**: se mitiga con límite de frecuencia (trabajo 4 de `docs/roadmap.md`, con D30 y D31). **Hecho** con el trabajo 4 (#101): límite por IP en `identify`, `register`, `authenticate` y `verify`, y por identificador en `authenticate`, con 429 `IAM_RATE_LIMITED` |
| 12 | Limitar los intentos del código de verificación (6 dígitos, sin límite). | (§4, P1) | M | antes del primer despliegue con usuarios. *(2026-12-22)* **D24, D25 y D26**: concurrencia optimista en `save` (trabajo 1) y código con HMAC, vencimiento de 30 minutos y 5 intentos (trabajo 3, con D29). **Hecho** con el trabajo 1 (#97) y el 3 (#100): el código se guarda con HMAC-SHA256 (`VERIFICATION_CODE_KEY`), vence a los 30 minutos y se agota al quinto intento fallido, que se guarda antes de responder |
| 13 | Entregar el código de verificación: un puerto de notificación y su adaptador. Hoy la verificación solo se completa en los tests. | (§4, P1) | M | antes del primer despliegue con usuarios. *(2026-12-22)* **D23**: puerto, adaptador SMTP con `lettre`, Mailpit y reenvío con límite (trabajo 2, con D32). *(2026-12-22)* **2a hecho** (#98): puerto, adaptador SMTP y Mailpit. **Hecho** con 2b (#99): reenvío (`POST /auth/verification-code/resend`) con sus límites de frecuencia, y se retiró `LOG_VERIFICATION_CODES` |
| 14 | *(S7)* El primer adaptador persistente: decisión con `craft-backend:persistence-decision` (ADR en `docs/adr/`), un crate `contexts/{ctx}/infrastructure-{tecnología}` con sus migraciones y `restore`, la batería contra una base de prueba (`attributes: [ignore]`, `TEST_DATABASE_URL`, job de CI con el servicio de la base) y la selección del adaptador por variable obligatoria en `apps/server`. La receta es el ejemplo `communities/infrastructure-postgres` de la plantilla v1.5.0 a v1.6.1. Su cierre borra las exenciones de `per_1`, `per_4` y `per_2` de migraciones. | (S7) | L | **hecho**: `iam-infrastructure-postgres` y `communities-infrastructure-postgres` (ADR 0001 y 0002), selección por `IAM_STORE` y `COMMUNITIES_STORE`, job `rust-containers` en el CI y PostgreSQL en `docker-compose.yml`, con una base y un usuario por contexto |

### Aceptado

- **La costura pública de `build_app_with` y `BizmouneAdapters` (antes `IamAdapters`, R3; HEX-2, revisor de R30c).** El composition root recibe sus adaptadores por diseño. Lo que no llega a producción son los dobles, que vienen por la feature `testing` de `bizmoune-application`, activada solo en `[dev-dependencies]`.
- **Los homoglifos en el username (R31).** La clave en minúsculas no junta una «а» cirílica con una «a» latina, así que «Аna» y «Ana» pueden ser dos cuentas. No se corrige ahora: restringir el alfabeto contradice el punto 1 (nombres con tildes y eñes), y la normalización de confusables (UTS #39) pide una dependencia fuera de std. Sin usuarios reales no hay a quién suplantar. Se reevalúa con D20, antes del primer despliegue con usuarios. *(2026-12-22)* **Reemplazado por D33** (`docs/roadmap.md`, trabajo 6): los usernames solo admiten un conjunto explícito de caracteres latinos, definido por rangos de Unicode (letras básicas, letras con tildes y eñes, dígitos y `.`, `_` y `-`), y la clave se calcula solo con std (composición de Latin-1 con una tabla, `to_lowercase` y «ß» → «ss»), equivalente a NFKC_Casefold dentro del conjunto, sin skeleton de UTS #39.
- **El señuelo y los parámetros de Argon2 (R2).** Hoy el señuelo y los hashes guardados cuestan lo mismo. Hay que volver a revisarlo al subir `argon2` o al cambiar sus parámetros.
- **El limitador de frecuencia vive en `edge-http`, con su adaptador en memoria (RS-1, HEX-1, HEX-5, HEX-7; 2026-12-23, decidido por el usuario en el trabajo 2b, #99).** `rust.md` (RS-1) no admite adaptadores de producción en `edge/http`, pero hoy no hay otro lugar válido para un trait del borde con adaptador compartido: `infrastructure/*` solo ve el kernel, el kernel tiene la lista cerrada de capacidades (HEX-8) y el composition root no implementa. El usuario pidió los límites en la capa `api`, no en los handlers, y el trabajo 4 los reutiliza en cuatro endpoints más. Por eso quedan en `edge-http` el trait `RateLimiter` (sin sufijo de rol: no es un puerto de `application`), `InMemoryRateLimiterAdapter` y su batería `rate_limiter_contract!`, que también corre `FakeRateLimiterAdapter`, con `failing()`. Va dentro de la misma desviación la clave del límite por cuenta del reenvío: `bizmoune-api` (antes `iam-api`, R3) normaliza el email con `trim().to_lowercase()`, igual que `Email::new` (D10), porque el `api` no ve el dominio. Si `Email::new` cambia su normalización, esa clave deja de coincidir con la cuenta, y ningún test lo detecta. *(2026-12-23, trabajo 4, #101)* El trabajo 4 aplica la misma desviación en `identify`, `register`, `authenticate` y `verify`, con `RateLimiting::refuse` de `bizmoune-api`. La clave del límite por identificador de `authenticate` no repite esa deriva: la regla vive en el dominio (`Username::lookup_key`, la clave canónica del username, o el texto recortado y en minúsculas si no es un username válido, como lo pidió el usuario), y `bizmoune-api` la recibe por `AuthenticateAccountCommand::lookup_key`, porque no ve el dominio. Es un método público del comando, aparte de sus datos, cuyo único consumidor es el limitador del borde. El revisor de arquitectura lo señaló (HEX-4): ningún test de `tools/architecture` mira los métodos de un `Command`. **Aprobado por el usuario el 2026-12-23**, en #101. La propuesta de VER-1 está en §6 de `docs/harness-adoption/archive.md`. La parte de la clave que viene del texto del cliente (ese identificador y el email del reenvío) es un digest de 64 bits, para que su largo no ocupe memoria en el limitador. Ningún test de `tools/architecture` ve la desviación: las reglas de HEX-5 y TDD-2 solo reconocen puertos en `application/ports/outbound` y capacidades. La línea base sigue vacía. **Propuesta a ai-harness (pendiente):** un lugar para los puertos del borde con adaptador driven compartido, y que un `impl` de producción de un trait de `edge/*` cuente para HEX-5 y TDD-2. Inventariada en §6 de `docs/harness-adoption/archive.md` (#101). Se reevalúa con esa respuesta, o antes si el almacén compartido de D31 hace falta (más de una instancia).
- **`RegisterAccountHandler` invoca el `FaultReporter` (ERR-4, D32; 2026-12-22, decidido por el usuario en el trabajo 2a).** ERR-4 deja el `FaultReporter` al manejador global, y nombra «un handler que invoca el `FaultReporter`» como violación típica. Pero si la entrega del código falla, la cuenta ya está guardada: devolver el `Fault` sería un 500 para un alta que sí ocurrió, y el «éxito degradado» del harness (registrar el fallo en el estado) pedía una marca nueva en `Account`, con su migración, y dejaba la caída de SMTP sin reportar. El handler reporta ese único `Fault` y responde con éxito. Ningún test de `tools/architecture` lo detecta, así que la línea base sigue vacía. Se reevalúa si aparece otro colaborador de mejor esfuerzo: entonces conviene un puerto propio o una propuesta a ai-harness. La propuesta de VER-1 del revisor de #98 (un test que impida invocar el `FaultReporter` desde `application`) está inventariada en §6 de `docs/harness-adoption/archive.md` (#101). **Disparador (2b, #99): los eventos de dominio y el outbox.** Con ellos, el alta registra el evento, la entrega pasa a un suscriptor que la reintenta desde el outbox, y el handler deja de reportar: la desviación se cierra. El reenvío no la necesita: ahí la entrega es el propósito del caso de uso, y su fallo es un `Fault` devuelto (500). *(2027-01-01)* **Cerrada con D48 (#122):** el alta y el reenvío dejan el código en el outbox de `bizmoune`, `DeliverVerificationCodeSubscriber` lo entrega y `OutboxAccountEventDispatcher` reintenta y reporta el `Fault`. Ningún handler llama al `FaultReporter`. El reenvío también pasa por el outbox y responde 202 aunque falle el SMTP (cambio de contrato deliberado que reemplaza la decisión de 2b). La exención `hex_4_event_subscribers_are_named_and_placed` quedó sin uso y se borró cuando el test lo pidió.
- **`verify` guarda el intento fallido y responde una hoja (ERR-2, D25, D29; 2026-12-23, decidido por el usuario en el trabajo 3, #100).** ERR-2 reserva las hojas del árbol A para un caso de uso que aborta sin dejar estado, y `VerifyAccountHandler` guarda la cuenta antes de responder `InvalidVerification` (intentos 1 a 4) o `CodeExpired` (el quinto). El intento fallido no es un efecto colateral: es el cambio de estado que exige D25, porque sin guardarlo no hay límite de intentos. Y D21 y D29 fijan que la respuesta sea un 400: pasarlo al `Response` obligaría a `api` a traducir un éxito a un error. El guardado lleva el reintento ante `Stale` de D26, así que un intento no se pierde ni se cuenta dos veces. Lo señaló el revisor de arquitectura de #100. Ningún test de `tools/architecture` lo detecta, así que la línea base sigue vacía. **Propuesta a ai-harness (pendiente, §6 de [`archive.md`](harness-adoption/archive.md#6-fricciones-corregidas)):** que ERR-2 nombre los contadores de seguridad como una categoría de error que registra estado. Se reevalúa con esa respuesta, o si otro caso de uso necesita guardar antes de responder una hoja.
- **Outbox transaccional: el repositorio guarda los eventos con el agregado (HEX-7, D48; 2027-01-01, decidido por el usuario en el punto 5, #122).** HEX-7 nombra «persistir los eventos con el agregado» como violación, y la plantilla publica los eventos después de guardar, sin outbox. Pero una entrega que tiene que llegar aunque el correo (y, más adelante, una village) esté caído pide guardar el evento en la misma transacción que el agregado: si se publica después del commit, una caída entre los dos pasos pierde el evento. `AccountRepository::insert` y `save` escriben la cuenta y sus `pending_events()` en `account_outbox`, en una transacción (en memoria, bajo el mismo `Mutex`), sin una unidad de trabajo aparte. `AccountOutboxRepository` es un puerto saliente más, con su batería; `AccountEventSubscriber`, un puerto de entrada con solo `on`; y el despachador (`OutboxAccountEventDispatcher`) vive en la infraestructura del contexto y lo arranca `oasis::serve`. El código viaja sellado con AES-256-GCM y su propia clave (`IDENTITY_OUTBOX_KEY`), se borra al procesar el evento y no se entrega vencido. Ningún test de `tools/architecture` lo detecta, así que la línea base sigue vacía. **Propuesta a ai-harness (pendiente, §6 de [`archive.md`](harness-adoption/archive.md#6-fricciones-corregidas)):** que HEX-7 admita el outbox transaccional como alternativa a publicar después de guardar, con su forma en la plantilla (dónde vive el despachador, el puerto del outbox y su batería). Se reevalúa con esa respuesta.
- **Los tests de caracterización en `apps/oasis/tests/` (antes `apps/server/tests/`, R2).** Prueban reglas de negocio por el endpoint y con adaptadores reales, que es la forma típica de violar TDD-2. Se quedan a propósito: son la red de seguridad del contrato HTTP.

### Descartado

- **TDD-1.5, TDD-1.6 y TDD-1.7** (D8): son históricos, porque TDD-1 rige desde R1.
- **El test opcional del código incorrecto que deja la cuenta sin verificar (R30c).** Ya lo cubren `wrong_code_keeps_account_registered_and_unable_to_sign_in` (`contexts/bizmoune/infrastructure/tests/account_lifecycle.rs`, antes en `contexts/iam`) y el test del handler (`fails_with_invalid_verification_when_code_does_not_match`). Repetirlo por HTTP no agrega nada.
- **`HashedPasswordError` como 400.** Ya no llega al borde: solo lo construye el dominio, y el adaptador de Argon2 lo trata como un invariante (`expect`).
- **`.idea/` versionado.** No viola ningún principio. *(Corrección del 2026-12-22.)* Esta línea también descartaba `contexts/iam/Cargo.lock` porque «ya no existía desde R28a», pero seguía versionado. Se borró en #93.

## Resumen de la adopción

Del 2026-11-19 (auditoría inicial sobre `d0b0eeb`, `craft-backend` 0.12.0) al 2026-12-02 (P4 sobre `90b87f0`, `tools/architecture` de `v1.0.0-rc.5`).

### Costo total y por fase

Solo suman las filas con costo registrado en [`costs.md`](harness-adoption/costs.md). Las fases son las del plan original. `costs.md` las subtotaliza de otra forma: allí, la 5 (puertos async) va dentro de la 4, y la 6 y la 7 se numeran 5 y 6.

| Fase | Rebanadas o PRs | Costo | No medido |
|---|---|---|---|
| Base (fase 0) | R1, R2 | $2.67 | R1 (#24, #25) |
| 1: limpieza en el lugar | R3 a R6 | $6.71 | — |
| 2: puertos salientes | R7, R8, R9, R10a, R10b | $21.76 | — |
| 3: contratos por caso de uso | R11 a R19 (con R12b, R13b, R16b y R18) | $47.70 | — |
| 4: dominio | R20a, R20b, R21a, R21b, R22, R22b | $24.39 | — |
| 5: puertos async | R23, R24 | $7.76 | — |
| 6: kernel y borde | R25, R26, R26b, R26c, R26d, R30a, R30b, R30c, R31 | $26.52 | — |
| 7: crates por capa | R27, R28a, R28b, R29, R29b | $27.93 | — |
| Sincronizaciones | S1 $3.81, S2, S3 $1.09, S4 $3.60, S5 $2.82 | $11.32 | S2 (#33); la primera sesión de S3 (S3 está medida en parte) |
| Replanificaciones | P1 $4.32 (con #40), P2 $10.61, P3 $7.40, P4 $5.69 | $28.02 | — |
| Fuera del plan | #32 $0.85 | $0.85 | #18 a #23 (antes del plan), #57 y #59 (partición del documento) |
| **Total medido** | | **$205.63** | |

### Costo promedio por tamaño de rebanada

Tamaño real: las líneas agregadas más las borradas del PR, sin `docs/` ni `Cargo.lock`, según GitHub. Los renombres al 100 % no cuentan, pero sí los fixtures y los tests. Como comparación, va también el tamaño estimado en el plan (los mixtos, como S/M, cuentan en el mayor). Promedios sobre las filas medidas.

| Tamaño | Rebanadas (real) | Medidas | Promedio (real) | Rango (real) | Rebanadas (estimado) | Promedio (estimado) |
|---|---|---|---|---|---|---|
| XS (<50) | 3: R1, R4, R29b | 2 | $1.40 | $0.80–$2.01 | 6 | $1.72 |
| S (<200) | 9 | 9 | $1.89 | $1.31–$2.67 | 14 | $3.09 |
| M (<500) | 15 | 15 | $3.52 | $1.80–$6.45 | 21 | $4.24 |
| L (>500) | 18 | 18 | $5.15 | $2.79–$6.89 | 4 | $6.13 |

El plan subestimó el tamaño: 18 rebanadas pasaron de 500 líneas, y solo 4 se habían estimado L. Aun así, el costo crece menos que el tamaño. Una L costó en promedio 2,7 veces una S.

### Rebanadas y PRs

- **45 rebanadas:** de R1 a R31, más las intermedias (R10a, R10b, R12b, R13b, R16b, R20a, R20b, R21a, R21b, R22b, R26b, R26c, R26d, R28a, R28b, R29b, R30a, R30b y R30c). Fueron 46 PRs, porque R1 necesitó #25 para llegar a `main`.
- **5 sincronizaciones** (S1 a S5) y **4 replanificaciones** (P1 a P4; P1 con dos PRs, #40 y #41).
- **65 PRs** en total, de #18 a #82 (P4). Los que no son de rebanada, sincronización ni replanificación son 6 antes del plan (#18 a #23: caracterización, trinquete, CI y seguridad) y 3 de proceso (#32, #57 y #59).

### Tests

- **De 212 al inicio a 491 hoy**, todos en verde. Hay 163 de arquitectura.
- **Cobertura de líneas: 96,60 %**, con 4325 líneas instrumentadas y 147 sin cubrir. Las regiones están en 96,39 % y las funciones en 95,81 %. Se midió con `cargo llvm-cov --workspace --locked` (cargo-llvm-cov 0.9.1) sobre `90b87f0`. No hay medición al inicio con la que comparar.

### Trayectoria de la línea base

| Momento | Entradas | Cambio |
|---|---|---|
| Inicio (PR #20) | 55 | |
| R3 y R4 | 36 | −17 y −2 |
| S1 (`v1.0.0-rc.1`) | 47 | **+11**: solo cambio de formato (una entrada por dependencia de `Cargo.toml`) |
| S2 (`v1.0.0-rc.2`) | 47 | **+0** |
| R18, R7 a R13 | 31 | −16 |
| S3 (`v1.0.0-rc.3`) | 42 | **+11**: reglas nuevas |
| R13b a R20a | 29 | −13 |
| S4 (`v1.0.0-rc.4`) | 35 | **+6**: `hex_2_core_imports_…` |
| R20b a R28a | **0** | −35; vacía desde R28a (90be78c) |
| S5 (`v1.0.0-rc.5`) | 0 | **+0** |
| Final (P4) | **0** | |

Las sincronizaciones sumaron 28 entradas y las rebanadas borraron 83 (55 + 28). El detalle de cada paso está en `archive.md`, §5.6 y §5.10.

### Hallazgos del inventario por estado final

145 hallazgos con ID: 26 de severidad alta, 57 media y 62 baja. Son los 140 de la auditoría inicial, P1, P2, P3 y las revisiones de rebanada, más los 5 de P4.

| Estado final | Hallazgos | IDs |
|---|---|---|
| Resuelto | 133 | todos los demás (ERR-4.1, en P4) |
| Descartado | 3 | TDD-1.5, TDD-1.6, TDD-1.7 |
| Aceptado | 0 | — |
| Se hace | 9 | HEX-7.16, HEX-7.17, HEX-7.18, VER-1.11, TDD-1.10, TDD-2.12, ERR-1.9, ERR-3.4, ERR-3.5 |

Fuera del inventario, las dudas y notas sin ID quedaron así: 7 «se hace» (puntos 5 a 8 y 11 a 13 de la lista), 4 aceptadas y 3 descartadas. Las 9 fricciones sin reportar de §6 pasaron a [`ai-harness-proposals.md`](harness-adoption/ai-harness-proposals.md), con las divergencias de la copia fiel, una propuesta nueva de P4 y dos para ai-harness mismo: 13 puntos en total.
