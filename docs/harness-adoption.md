# Adopción del harness craft-backend

> **Dónde está cada cosa.** Aquí, lo vivo: cabecera, filas abiertas del inventario (§2), dudas abiertas (§4), reglas (§5.1), el índice de las rebanadas pendientes (§5.3) con sus dependencias (§5.4) y sus cambios de contrato (§5.5), cierre de los tests de arquitectura (§5.6), decisiones (§5.7, una línea por decisión), el proceso de los puntos de replanificación (§5.9) y las fricciones sin reportar (§6). En [`harness-adoption/archive.md`](harness-adoption/archive.md), lo cerrado: el resumen de la auditoría (§1), las filas resueltas o descartadas, §3, las dudas resueltas, §5.2, las rebanadas hechas, las filas hechas de §5.5, P1, P2 y P3, las sincronizaciones S1 a S5 (§5.10), la historia de §5.6, el texto completo de las decisiones (§5.7), las fricciones corregidas y el método. En [`harness-adoption/costs.md`](harness-adoption/costs.md), el registro de rebanadas con sus costos (§5.8). En `harness-adoption/slices/<Rn>.md`, el detalle de cada rebanada pendiente; en `harness-adoption/archive/`, el de las que se cierran desde R21 (las anteriores siguen en `archive.md`).
>
> **Qué lee cada sesión.** Una sesión de rebanada (`/craft-backend:adoption R<n>`) lee este documento entero y el archivo de su rebanada, `harness-adoption/slices/R<n>.md`; `archive.md` y `costs.md`, solo si los necesita. Al cerrar la rebanada, en el mismo PR, mueve ese archivo a `harness-adoption/archive/` (`git mv`) y borra su línea del índice de §5.3; si con eso otra rebanada queda sin dependencias pendientes, su estado pasa a *lista*.

Este archivo guarda el estado entre sesiones de la adopción de los principios craft-backend (HEX, ERR, TDD, VER, RS) en este repositorio.

| Dato | Valor |
|---|---|
| Fecha de la auditoría | 2026-11-19; auditorías completas de P1: 2026-11-23, de P2: 2026-11-26 y de P3: 2026-11-30 |
| Plugin | `craft-backend@ai-harness` 0.12.0 en la auditoría; `tools/architecture` de `v1.0.0-rc.5` desde S5 |
| Commit auditado | `d0b0eeb` (rama `ci/sync-development`); P1: `bab68c5` (`main`, después de R10b); P2: `0eaab25` (`main`, después de R19); P3: `bfea81a` (`main`, después de R26) |
| Revisor | `craft-backend:architecture-reviewer`, auditoría completa en solo lectura |
| Hallazgos | 140: 26 de severidad alta, 57 media, 57 baja (P3 sumó 5: RS-3.2, media; TDD-1.9, ERR-2.14, ERR-3.5 y VER-1.10, baja; el revisor de R28b, 1: TDD-1.10, baja). Desglose por auditoría y revisión en [`archive.md`](harness-adoption/archive.md#cabecera-y-prioridades-lo-resuelto). |

## Cómo mantener este archivo

- Al resolver un hallazgo, cambiar su **Estado** de `abierto` a `resuelto (<commit>)`. Si se descarta, poner `descartado` y el motivo. En el mismo PR, la fila pasa a `harness-adoption/archive.md`, a la tabla de su regla; lo mismo con una fricción corregida. El archivo de una rebanada hecha pasa de `slices/` a `archive/`. Una fila nueva de §5.8 va en `harness-adoption/costs.md`.
- Los IDs de hallazgo (`HEX-1.3`, `ERR-4.2`…) son estables: no se renumeran. Un hallazgo nuevo recibe el siguiente número libre de su regla.
- Después de cada slice de refactor, volver a auditar con architecture-reviewer y actualizar la cabecera (fecha, commit, conteos).
- Tests de caracterización en `apps/server/tests/` (PR #18; hasta R29b, `app/tests/`): son la red de seguridad del refactor y tienen que seguir pasando.
- Cada rebanada se hace con `/craft-backend:adoption R<n> [notas]`. Las reglas propias de este proyecto, que la skill no trae, están en §5.1 ("Ritual de rebanada").

## Prioridades inmediatas

1. **ERR-4.1:** `.env` ya no se versiona (0df9baa), pero `JWT_SECRET` sigue en el historial: **rotar el secreto** en cada entorno donde se haya usado.
2. **R30b:** *lista* (desde R30a): Problem Details en communities y en el 500 de `catch_panics` (`slices/R30b.md`). R30 se partió por tamaño: R30a (iam, el middleware, D21, D22 y `assert_error`) está hecha; hasta R30b, `communities_api.rs` usa el `assert_legacy_error` interino. La línea base sigue vacía.

## 1. Resumen

En [`archive.md`](harness-adoption/archive.md#1-resumen): es la foto de la auditoría inicial. Los conteos de hoy están en la cabecera.

## 2. Inventario

### HEX (hexagonal-architecture) y VER

Ninguno abierto: VER-1.10, el último, lo cerró S5 (681a5f0).

### ERR (error-handling)

| ID | Regla | archivo:línea | Violación | Sev. | Corrección | Estado |
|---|---|---|---|---|---|---|
| ERR-3.4 | ERR-3 Error declarado | contexts/iam/application/src/ports/outbound/account_repository.rs:15 (`save`); register_account/handler.rs:110 *(R28; P3: :107; P2: :92)* | `save -> Result<(), Fault>` no declara el duplicado: con una carrera entre `find_*` y `save`, un adaptador con índice único respondería un 500 en lugar del `Conflict`. *(P3, corregido)* Con el adaptador en memoria sí pasa, y sin error: dos altas simultáneas guardan dos cuentas con el mismo email o username, y el `hash` entre `find` y `save` agranda la ventana. Hallado en la revisión de R11. | baja | Al llegar la persistencia real, `AccountRepositoryError::Duplicate { resource }` declarado en el puerto, con su caso en la batería, traducido a la hoja `Conflict`. | abierto: sin rebanada (con el primer adaptador persistente). *(D20)* Severidad baja mientras no haya usuarios reales; se reevalúa antes del primer despliegue con usuarios |
| ERR-3.5 | ERR-3 Error declarado | contexts/communities/application/src/ports/outbound/community_repository.rs:11 (`save`); create_community/handler.rs:64-72 y :98 *(R27)* | Lo mismo que ERR-3.4 en communities: entre `find_by_slug` y `save` hay una carrera, y dos altas simultáneas guardan dos comunidades con el mismo slug. Hallado en P3. | baja | `CommunityRepositoryError::Duplicate`, con su caso en la batería, traducido a `Conflict`. | abierto: sin rebanada (con el primer adaptador persistente, como ERR-3.4). *(D20)* Severidad baja mientras no haya usuarios reales; se reevalúa antes del primer despliegue con usuarios |
| ERR-4.1 | ERR-4 Secretos | .env:1 | `JWT_SECRET` está versionado; `.gitignore:1-2` no excluye `.env`. | alta | Sacar `.env` del índice y rotar el secreto; `.env.example` sin valores. | en curso (0df9baa): fuera del índice; falta rotar el secreto |
| ERR-4.6 | ERR-4 Problem Details | iam/…/http/api_error_http_response.rs:6 y communities/…/http/api_error_http_response.rs:6 (hasta R25, `shared/src/infrastructure/http/api_error_response.rs:4`); contexts/iam/api/src/authenticate.rs:28, 45 *(R28; P3: app/src/middleware/auth.rs:29, 45)* | Las respuestas de error usan `{code,message}` y el 401 va con cuerpo vacío, no en RFC 9457. | media | `edge_http::Problem` con un helper por hoja. | abierto: R30b (D5 decidida) *(R27)* El de communities está en `contexts/communities/api/src/api_error_http_response.rs:6`. El 401 nuevo de `create` sin identidad (ERR-4.8) ya es `Problem::unauthorized()`; ninguna ruta de `app` llega a él *(R28)* El de iam está en `contexts/iam/api/src/api_error_http_response.rs:6`, y los dos 401 de `protect`, en `contexts/iam/api/src/authenticate.rs:28` y :45 *(R30a)* Hecho en iam (345e692): los cuatro endpoints y los 401 de `protect` (D22, `IAM_UNAUTHENTICATED`) responden Problem, y se borró el `ApiErrorHttpResponse` de iam. Queda R30b: `contexts/communities/api/src/api_error_http_response.rs` y el `fold` de `create_community.rs` |
| ERR-4.7 | ERR-4 Manejador global | *(R28)* contexts/{iam,communities}/api/src/unexpected.rs:19; contexts/iam/api/src/authenticate.rs:49 *(P3: app/src/middleware/auth.rs:49; antes app/src/server.rs:24-27)* | No hay manejador del árbol B, ni `FaultReporter`, ni `CatchPanicLayer`. Los `todo!`/`expect` cortan la conexión y las fallas técnicas no se registran. | media | `CatchPanicLayer` + `unexpected()` que reporta y devuelve un 500 genérico. | abierto: R5 (29890cb) existe el trait `FaultReporter`; desde R11 (7655856) `unexpected()` vive en `iam/…/infrastructure/http/unexpected.rs` y lo usan los `fold` de iam y el middleware (el mapper, hasta R19), con el `Fault` en stderr como interino; R17 (9614aaa) sacó el de communities a `communities/…/infrastructure/http/unexpected.rs`, que usan el `fold` de create y el mapper; faltan el adaptador, `edge/http` y `CatchPanicLayer` (R26, R30). *(S4)* Con `edge/http` de rc.4, `unexpected(&fault, reporter).with_code(codes::INTERNAL_ERROR)` reemplaza a los dos `unexpected.rs` (R30). *(R26)* Hechos el adaptador (`infrastructure/stderr`, b145b39), `edge/http` (b145b39, todavía sin dependientes) y `CatchPanicLayer` en `app/src/server.rs` (7b21d2b): un panic responde el 500 de D7 y su payload va al `FaultReporter`. Queda R30: los `unexpected.rs` de cada contexto siguen escribiendo en stderr con `eprintln!`. *(P3)* Solo imprimen el `Display` del detalle, y `StderrFaultReporterAdapter` recorre la cadena de `source()`: hasta R30, los panics y los `Fault` se registran con formatos distintos *(R27)* El de communities está en `contexts/communities/api/src/unexpected.rs:19` *(R28)* El de iam está en `contexts/iam/api/src/unexpected.rs:19`; `IamApi::protect` lo usa en `authenticate.rs:49` *(R28b)* Los dos `unexpected.rs` reciben el `FaultReporter` de `app` (`IamApi` y `CommunitiesApi` ganan `faults`, c93b0f1) y le reportan el `Fault` en lugar del `eprintln!` (5a865aa, a pedido del usuario): los panics y los `Fault` se registran por el mismo adaptador. Queda para R30 el reemplazo por `edge_http::unexpected` (el cuerpo Problem) *(R30a)* Hecho en iam (345e692): los `fold` y `protect` usan `edge_http::unexpected(&f, r).with_code(codes::INTERNAL_ERROR)` y se borró `contexts/iam/api/src/unexpected.rs`. Quedan para R30b `contexts/communities/api/src/unexpected.rs` y el `INTERNAL_ERROR_BODY` de `catch_panics` (`apps/server/src/server.rs:13`) |

### TDD (tdd)

| ID | Regla | archivo:línea | Violación | Sev. | Corrección | Estado |
|---|---|---|---|---|---|---|
| TDD-1.10 | TDD-1 Test que lo exija | apps/server/src/server.rs:35 *(hasta R29b: app/src/server.rs:35)* | Ningún test exige que `catch_panics` vaya por dentro de `TraceLayer`, como justifica el comentario de :32-33: `a_panic_through_server_build_returns_500_and_is_reported` (TDD-1.9) sigue en verde si se invierte el orden, y entonces la traza deja de registrar el 500 del pánico. Era la segunda mitad de TDD-1.9, que R28b cerró con el rojo pedido (sin `catch_panics`). Hallado por el revisor de R28b. | baja | Un test que capture los eventos de `tower_http::trace` (un `tracing::Subscriber` propio o `tracing-subscriber` en dev-dependencies) y afirme que se registra la respuesta 500 del pánico. | abierto: sin rebanada (puede ir con R30b, que toca el 500 de `catch_panics`) |
| TDD-2.12 | TDD-2 Batería portable | contexts/iam/application/src/testing/contracts/password_hashing_service.rs:78-92; el `expect` en :84-87 *(R28; P3: contexts/iam/src/application/…:80-94)* | `truncated_hash_is_a_fault` corta el hash en el último `$` y lo envuelve en un `HashedPassword` con `expect("contrato: …")`: depende del largo del hash de Argon2: truncado queda en unos 54 caracteres (51 con el Fixed), apenas por encima del mínimo de 50 de `HashedPassword`. Un adaptador con un hash más corto entra en pánico en el `expect` en lugar de probar el escenario. Nota del revisor de R23; inventariado en R24. | baja | Derivar el hash truncado del resultado del propio adaptador sin depender del largo: p. ej., quitarle caracteres al final mientras siga siendo un `HashedPassword` válido, o que la batería reciba el truncado del caller. | abierto: sin rebanada; con el primer adaptador nuevo de `PasswordHashingService` |

### RS (rust-stack)

Ninguno abierto: RS-1.2, el último, lo cerró R29 (9f26ff9, 2ae312b).

## 3. Reglas que se cumplen

En [`archive.md`](harness-adoption/archive.md#3-reglas-que-se-cumplen).

## 4. Dudas y hallazgos plausibles sin confirmar

No cuentan en el inventario. Si se confirman, pasan a él con el siguiente ID libre de su regla.

- **El señuelo y los parámetros de Argon2 (R2).** `verify` usa los parámetros del hash guardado. Si `Argon2::default()` cambia al actualizar el crate, el señuelo (generado al arrancar con los parámetros nuevos) y los hashes viejos dejan de costar lo mismo. Hoy no pasa; habría que revisarlo al subir `argon2` o al cambiar sus parámetros.
- **`Account` deriva `Debug` con `HashedPassword` dentro** (account.rs:14). Cualquier log futuro con `{:?}` filtra el hash. No viola nada hoy, quitando el `dbg!` de ERR-4.2. *(P2)* También imprime el código de verificación pendiente, dentro de `AccountStatus::Registered`.
- **Tests de caracterización en `apps/server/tests/` (hasta R29b, `app/tests/`).** Prueban reglas de negocio (longitudes, formatos) por el endpoint, y con adaptadores reales en vez de `Stub…UseCase`. Es la violación típica de TDD-2, pero están ahí a propósito como red de seguridad para el refactor. No los conté.
- **`verify_with_wrong_code_returns_400_invalid_verification` (R30a, D21).** El test registra una cuenta y verifica con 100000 y después con 999999; si el primero acierta el código aleatorio (1 en 900 000), afirma sobre el segundo, que con D21 ya no es un 400 sino el 409 de una cuenta ya verificada. Antes de D21 los dos daban el mismo 400. Hoy la probabilidad de falla es la de acertar el código; arreglarlo es cambiar un test de caracterización (§5.5), así que no se tocó.
- **`contexts/iam/Cargo.lock` y `.idea/` versionados.** No violan ningún principio; no se contaron.
- **Enumeración por `identify` y `verify` (P1).** `/auth/identify` (público) y `/auth/verify` responden 404 o 200 según exista la cuenta, e `identify` además expone el estado. Queda la enumeración que D6 cerró en el login.
- **Código de verificación sin límite de intentos (P1).** Son 6 dígitos y nada limita los intentos.
- **Nadie entrega el código de verificación (P1).** Ningún puerto lo envía al usuario, así que la verificación solo se completa en los tests.
- **`HashedPasswordError` como respuesta de cliente (400).** Solo se produce si el hasher devuelve algo raro, así que sería árbol B. Queda dentro de ERR-1.1 y no aparte.

## 5. Plan de rebanadas

Las rebanadas se citan como **R1…R31** (con las intermedias R10a, R10b, R12b, R13b, R16b, R20a, R20b, R22b, R26b, R26c, R26d, R29b, R30a y R30b) y las sincronizaciones, como **S1…S5**. Cada una es un PR que tiene que estar verde en CI. En ese mismo PR se actualiza el inventario (`resuelto (<commit>)`) y, al terminar, se vuelve a auditar con `craft-backend:architecture-reviewer`. El avance de cada rebanada se anota en §5.8.

Datos verificados que condicionan el plan:
- Un contexto legacy no puede depender de un crate `edge/*`. Todas las capas virtuales comparten el manifiesto, y `(Domain, Edge)` está prohibido. En `iam` aparecería una entrada nueva en `contexts/iam/Cargo.toml`. En `communities` seguiría viva la entrada de HEX-1.1.
- `hex_2_core_depends_only_on_std_and_the_kernel` cuenta también las `[dev-dependencies]`. Después de la separación, los tests de application no pueden usar tokio.
- Los tests de caracterización fijan `IAM_INVALID_ACCOUNT_ID(_FORMAT)` en `/communities/create`, los bodies `{code,message}` exactos y el 401 con cuerpo vacío. Además documentan como "CURRENT BEHAVIOR" el duplicado por mayúsculas (HEX-7.1).
- `AccountStatus::from_str` no se usa fuera de los tests: ningún adaptador persiste en texto. *(P2)* `AccountFactory::reconstitute` ya no existe (R19, 0a3c49a).
- Decidido por el usuario: `account_lifecycle.rs` admite **adaptación mecánica**.

### 5.1 Reglas transversales

- **Trinquete.** Cuando un PR mueve o renombra un archivo que figura en `baseline.txt`, en ese mismo PR la violación tiene que desaparecer. Si no, el archivo no se toca. Antes de abrir cada PR: `cargo test -p architecture`.
- **Red de seguridad.** `apps/server/tests/` (hasta R29b, `app/tests/`) no se modifica, salvo en los cambios de contrato listados en §5.5.
- **Ritual de rebanada (`/craft-backend:adoption R<n>`).** Lo que este proyecto agrega a la skill. Antes estaba en `.claude/commands/slice.md`:
  - commits en inglés, con Conventional Commits;
  - si el archivo de la rebanada (`slices/R<n>.md`) lo indica, se quitan los `#[allow(...)]` que apuntan a sus hallazgos;
  - cada rebanada termina en un PR contra `main`, aunque la invocación no lo pida, con la fila de §5.8 en `Tokens: pendiente` hasta que el usuario pase el `/cost`.
- **`account_lifecycle.rs` (decidido: adaptación mecánica).** Se permite cambiar imports, nombres, `.await`/`block_on` y reemplazar `code()` por un `matches!` sobre la variante equivalente. Ningún escenario ni aserto cambia de significado. El PR enumera cada adaptación.
- **Helpers de `apps/server/tests/common/` (hasta R29b, `app/tests/common/`; decidido en P1: adaptación mecánica, como lifecycle).** Se permite cambiar imports, nombres, la construcción de la app (como el `.expect("app builds")` de R9) y `.await`, sin que cambie ningún escenario ni aserto. El PR enumera cada adaptación. Los cambios de contrato de §5.5 (p. ej. `assert_error` en R30) siguen siendo cambios de contrato, no adaptaciones.
- **Fallas por operación en los dobles (desde R8).** Cada `Fake…Adapter` tiene `failing()` y `failing_on({Concepto}Operation)`, y cada llamada al puerto de un handler tiene su `fails_with_unexpected_when_<operación>_fails`. `communities` lo adopta en R16.
- **TDD.** El "rojo" de los tests de arquitectura es la entrada de la línea base. Al corregir la violación, el test falla con "Ya no violan: borrar", y el PR borra esa línea. Los tests que hoy afirman sobre `code()` se reemplazan por la versión que afirma sobre la variante: primero se escribe la nueva, en rojo, y después se borra la vieja (ERR-2.6).
- **Una dependencia, una entrada.** Desde S1, las claves de los tests de dependencias son `ruta/Cargo.toml#sección.paquete`, con `n` = número de capas virtuales que la ven. La rebanada que quita un paquete de un `Cargo.toml` borra sus entradas en el mismo PR, aunque el plan asignara el cierre a otra rebanada.
- **Movimientos sin cambios de contenido (desde R21a, regla del usuario).** Un archivo que se mueve o se renombra lo hace en un commit propio, con el contenido idéntico (`git show -M` da 100 % de similitud). *(R22b, aclaración del usuario)* El commit que mueve un archivo no cambia su contenido; solo se permiten los ajustes de rutas en otros archivos que hagan falta para compilar (las declaraciones de módulo y los imports que lo nombran). Reunir varios archivos en uno, o cambiar lo que dice, va en otro commit. *(R27, precisión del usuario)* Cuando el movimiento parte un crate (un contexto legacy que pasa a un crate por capa), en el commit que mueve, el contenido de los archivos movidos solo puede cambiar en líneas `use` que cruzan capas (`crate::domain::…` pasa a `{ctx}_domain::…`). Para eso, antes y en el lugar, los imports entre archivos de una misma capa pasan a rutas relativas (`super::…`), con la misma lista de tests por nombre antes y después. Se verifica así, y la salida va en el PR: `git diff -M --stat main` muestra cada archivo movido como renombre, y el diff de esos archivos, sin contar los renombres, contiene solo líneas `use`. Con el trinquete, la violación de un archivo de `baseline.txt` se corrige antes en el lugar, así que su entrada cae por el import o por el borrado del archivo, nunca por un cambio de ruta. *(R29, pedido del usuario)* Un commit que solo mueve se verifica con `python3 tools/scripts/check_moves.py <commit>` (renombres al 100 %; en los demás `.rs`, solo líneas `use` o `mod x;`; además, solo manifiestos), y su salida va en el PR. Un movimiento que parte un crate (la variante de R27, con `use` cambiados dentro de los archivos movidos) no pasa el script: se verifica como antes.
- **Firma que pasa a ser falible (desde S3, craft-backend 1.0.0-rc.3).** El commit de la firma falla fuerte con `.expect("pendiente: …")`, nunca descarta el `Fault`, y el `?` llega en el commit siguiente, con su test en rojo contra el commit padre. Reemplaza la secuencia de R10a, que descartaba el `Fault` de forma explícita. `rs_2_expect_names_the_invariant` admite `"pendiente:"`, y el revisor lo reporta si llega al final de la rebanada.
- **Baterías de contrato nuevas (desde S3).** Nacen con la forma final aunque el puerto siga síncrono: casos `pub async fn`, macro con `run` invocada con `run: block_on` y `#![expect(clippy::unused_async, reason = "puerto todavía síncrono: …")]` (receta "Puerto todavía síncrono" del README del stack).
- **La línea base solo crece en una sincronización con el harness.** Esa sincronización va en un PR propio, sin código de producción, y con el análisis de la línea base vieja frente a la nueva: entradas que se mantienen, las que cambian de clave, las que desaparecen y las nuevas, con ID del inventario y rebanada (ver §5.10). **Nunca en una rebanada.** Si una entrada desaparece sin un cambio de formato que lo explique, el PR se detiene: puede ser un cierre en falso.

### 5.2 Errores y estructura: recomendación

En [`archive.md`](harness-adoption/archive.md#52-errores-y-estructura-recomendación): la recomendación ya se aplicó en las fases 1 a 3.

### 5.3 Secuencia

Tamaños: XS (<50 líneas), S (<200), M (<500), L (>500 o muchos archivos).

Las fases 0 a 3, R20a, S4, R20b, R21a, R21b, R22, R22b, R23, R24, R25, R26, P3, R26b, R26c, R26d, R27, R28a, R28b, R29, S5, R29b y R30a están hechas: su detalle está en [`archive.md`](harness-adoption/archive.md#53-secuencia-rebanadas-hechas); el de R21a y R21b, en [`archive/R21.md`](harness-adoption/archive/R21.md); el de R22, en [`archive/R22.md`](harness-adoption/archive/R22.md), el de R22b, en [`archive/R22b.md`](harness-adoption/archive/R22b.md), el de R23, en [`archive/R23.md`](harness-adoption/archive/R23.md), el de R24, en [`archive/R24.md`](harness-adoption/archive/R24.md), el de R25, en [`archive/R25.md`](harness-adoption/archive/R25.md), el de R26, en [`archive/R26.md`](harness-adoption/archive/R26.md), el de R26b, en [`archive/R26b.md`](harness-adoption/archive/R26b.md), el de R26c, en [`archive/R26c.md`](harness-adoption/archive/R26c.md), el de R26d, en [`archive/R26d.md`](harness-adoption/archive/R26d.md), el de R27, en [`archive/R27.md`](harness-adoption/archive/R27.md), el de R28a, en [`archive/R28.md`](harness-adoption/archive/R28.md), el de R28b, en [`archive/R28b.md`](harness-adoption/archive/R28b.md), el de R29, en [`archive/R29.md`](harness-adoption/archive/R29.md), el de R29b, en [`archive/R29b.md`](harness-adoption/archive/R29b.md), y el de R30a, en [`archive/R30a.md`](harness-adoption/archive/R30a.md). S5 está en [`archive.md`](harness-adoption/archive.md#s5-v100-rc5); P3 está en [`archive.md`](harness-adoption/archive.md#59-puntos-de-replanificación-p1-p2-y-p3).

Una línea por rebanada pendiente, en el orden del plan. El detalle (alcance, IDs, línea base, rojos, riesgos, contrato, tamaño y notas) está en `harness-adoption/slices/<Rn>.md`. *Lista* quiere decir que sus dependencias (§5.4) ya están hechas.

| Rebanada | Estado | Depende de | Detalle |
|---|---|---|---|
| R30b. Problem Details en communities y en `catch_panics` (D5, D14) | lista | R30a (hecha) | [`R30b.md`](harness-adoption/slices/R30b.md) |
| R31. El username no distingue mayúsculas (D13 b) | pendiente | R30b | [`R31.md`](harness-adoption/slices/R31.md) |

> **P3 hecho (2026-11-30, sobre `bfea81a`).** Ver §5.9. Agregó R26b (D18 y D19) antes de R27. *(R26b)* D18 solo pasó de 500 líneas, así que D19 salió a R26c, como preveía el punto de corte. El usuario agregó R26d (helpers de prueba del dominio con la feature `testing`), antes de R27. *(R26d)* Hecha. *(R27)* Hecha. *(R28)* Partida a pedido del usuario en R28a (separación, `protect`, ERR-2.14; hecha) y R28b (RS-3.2, TDD-1.8 y TDD-1.9). *(R28b)* Hecha. *(R29)* Hecha. *(R29b)* Hecha. *(R30a)* R30 se partió por tamaño en R30a (iam, el middleware, `assert_error`, D21 y D22; hecha) y R30b (communities y `catch_panics`), a pedido del usuario si pasaba de 500 líneas.
>
> **`tools/architecture` es una copia fiel de la plantilla (desde S5, criterio del usuario).** Cada sincronización copia los tests del tag tal cual, también el modo legacy, aunque aquí no clasifique ningún contexto (S5: 0 capas legacy). Así vuelven los fixtures que prueban cada detector, y la siguiente sincronización compara contra la plantilla, no contra una versión podada. Lo único que se reformatea son los `use`, por el `rustfmt.toml` del proyecto. Una corrección local se conserva solo si el tag no trae algo equivalente, y cada una tiene su fila en §6 para llevarla a ai-harness. Tras S5 queda una: la condición de `hex_6` (§6, S5). Reemplaza la nota de R29, que pedía volver a borrar el modo legacy al copiar.

### 5.4 Dependencias y paralelismo

Las dependencias de cada rebanada pendiente están en el índice de §5.3. El diagrama completo, con las rebanadas hechas, y las notas de paralelismo están en [`archive.md`](harness-adoption/archive.md#54-dependencias-y-paralelismo-diagrama-completo). Siguen rigiendo:

- `[P1]`, `[P2]` y `[P3]` son los puntos de replanificación de §5.9 (los tres hechos). No se arranca la rebanada siguiente sin cerrar el punto.
- R21 se partió en R21a (#60) y R21b: las dos están hechas.
- R26b se partió en R26b (D18) y R26c (D19) por el punto de corte. R26d y R27 están hechas.
- R28 se partió en R28a y R28b, a pedido del usuario: las dos están hechas.
- S5 está hecha, después de R29 y antes de R30. La nota de §5.3 fija el criterio de las sincronizaciones siguientes: una copia fiel de la plantilla.
- R30 se partió en R30a (hecha) y R30b, por tamaño y por contexto, a pedido del usuario.

### 5.5 Cambios de contrato HTTP (todos explícitos)

Aquí, las filas pendientes. Las hechas están en [`archive.md`](harness-adoption/archive.md#55-cambios-de-contrato-http-filas-hechas); la última es la de R30a (Problem Details en iam y en los 401 del middleware, D21 y D22, con la lista completa de los tests de `apps/server/tests/` que cambian); antes, la de R29b (ninguno: `app/tests/` pasa a `apps/server/tests/` sin cambiar un byte); antes, la de R28b (ninguno: `app/tests/` no cambia; el 500 de un `Fault` conserva el cuerpo de D7, y el `Fault` va al `FaultReporter` en lugar de stderr); antes, la de R28a (ninguno: `protect` sigue envolviendo el fallback y `unknown_route_without_token_returns_401` no cambia); antes, la de R27 (ninguno: `app/tests/` no cambia; `create` sin identidad responde 401 en lugar de 500, una rama que ninguna ruta de `app` alcanza); antes, la de R26c (ninguno, D19: `identify` sigue respondiendo `registered` o `active`); antes, la de R26b (ninguno, D18: desaparecen brazos 500 inalcanzables, no respuestas); antes, la de R26 (un panic responde el 500 de D7 en lugar de cortar la conexión, sin cobertura previa en `app/tests/`); antes, la de R25 (ninguno: `ApiErrorResponse` sale del kernel como un `ApiErrorHttpResponse` por contexto, con el mismo cuerpo); antes, la de R24 (ninguno: los puertos de communities pasan a `BoxFuture` sin cambiar las respuestas), la de R23 (ninguno, lo mismo en iam), la de R22b (ninguno: `Field` cerrado cambia los tipos de las hojas, no las respuestas) y la de R22 (D17: `OwnerId` solo en la forma canónica, de 200 a 400 `IAM_INVALID_ACCOUNT_ID_FORMAT` para las formas sin guiones, con llaves y `urn:uuid:`).

| Rebanada | Cambio | Tests de caracterización que cambian |
|---|---|---|
| R30b | D5 en communities: los errores de `POST /communities/create` pasan a `application/problem+json` (`title` genérico por status, el mensaje de hoy en `detail`, el mismo `code`), y el 500 de un `Fault` o de un pánico, al Problem de D14 sin `detail`. Los status y los `code` no cambian | Vuelven de `assert_legacy_error` a `assert_error` (`communities_api.rs`): `create_rejects_duplicated_slug_with_409`, `create_rejects_invalid_slugs`, `create_rejects_invalid_names`, `create_with_non_uuid_subject_returns_400` y `create_with_nil_uuid_subject_returns_400`. Se borra `assert_legacy_error` de `common/mod.rs`. Ninguno más |
| R31 | D13 b: el username no distingue mayúsculas. El alta con un username que solo difiere en mayúsculas pasa de 201 a 409 `IAM_ACCOUNT_USERNAME_ALREADY_EXISTS`; authenticate e identify con el username en otras mayúsculas encuentran la cuenta (de 401 `IAM_LOGIN_FAILED` y de 404, a la respuesta de la cuenta); identify responde el username registrado | **Nuevos:** `register_rejects_same_username_with_different_casing_with_409`, `authenticate_finds_the_account_with_a_username_in_another_casing` e `identify_with_a_username_in_another_casing_returns_the_registered_username`. Ningún test de `apps/server/tests/` ni de `account_lifecycle.rs` fija hoy que el username distingue mayúsculas (buscado en P2), así que no cambia ninguno |

### 5.6 Cierre de cada test de arquitectura

Desde S1 la columna cuenta entradas con el formato nuevo (una por dependencia en los `Cargo.toml`). Entre paréntesis va el total de violaciones que admiten, sumando las `n`.

Aquí, solo los tests con entradas abiertas. Los tests en cero, la conciliación de P2 (las entradas, por número), las de R1, P1, S2, S3 y S4 y las sumas por rebanada anteriores están en [`archive.md`](harness-adoption/archive.md#56-cierre-de-cada-test-de-arquitectura-historia).

Ninguno: desde R28a (90be78c) la línea base está vacía. Los tres tests que quedaban (`hex_2_core_depends_only_on_std_and_the_kernel`, `hex_2_server_frameworks_only_at_the_edge` y `hex_6_transport_types_carry_the_transport_name`) quedaron en cero en R28a; su fila final está en [`archive.md`](harness-adoption/archive.md#56-cierre-de-cada-test-de-arquitectura-historia) («R28a»). S5 no sumó ninguna: rc.5 no cambia claves, y las dos entradas de `unexpected.rs` que preveía 1.0.0-rc.4.6 ya no existen desde R28b (5a865aa).

**Precondiciones de R28 y R29 (P2, revalidadas en P3).** Están en el archivo de cada rebanada (`archive/R28.md` y `archive/R29.md`, las dos cumplidas).

**Línea base en P3 (sobre `bfea81a`).** 18 entradas, 29 violaciones, sin cambios desde R26: R27 −5 y R28 −13 la dejan vacía. R26b, R26c y R26d no la cambiaron. *(R27)* R27 la dejó en 13 entradas y 20 violaciones (−5 y −9): las 13 son de iam y las cierra R28. *(R28a)* Vacía: R28a borró las 13 (−13 entradas, −20 violaciones), 7 en a14544a (`hex_6`) y 6 en 90be78c (el manifiesto de iam). La tabla de las 18, con su ID y su rebanada, está en [`archive.md`](harness-adoption/archive.md#56-cierre-de-cada-test-de-arquitectura-historia) («Línea base en P3»).

**Suma por rebanada desde S4:** R20b −1, R21 −9, R22 −4, R25 −3, R26 0, R26b 0, R26c 0, R27 −5, R28a −13 (hecho: la línea base queda vacía), S5 0, R29b 0 y R30a 0. El detalle de cada una está en [`archive.md`](harness-adoption/archive.md#56-cierre-de-cada-test-de-arquitectura-historia).

Los hallazgos que no son de código no tienen rebanada:
- ERR-4.1: rotar el secreto, una acción del usuario.
- TDD-1.5, TDD-1.6 y TDD-1.7: descartados por D8.

### 5.7 Decisiones del usuario

Todas decididas; el texto completo, con su planteo, está en [`archive.md`](harness-adoption/archive.md#57-decisiones-del-usuario-texto-completo). Una línea por decisión, con la rebanada que la aplica:

- **D1** (R13, P1): verificar dos veces sigue en 400 `IAM_ACCOUNT_INVALID_VERIFICATION`. *Reemplazada por D21 (R30a).*
- **D2** (R16, P1), opción a): `OwnerId` valida el formato UUID y rechaza el nil, con los códigos `IAM_INVALID_ACCOUNT_ID(_FORMAT)`.
- **D3** (R18, R1): se elimina `ListPublicCommunities`.
- **D4** (R21, R22, P1): se retira el andamiaje de eventos sin uso (`AccountEvent`, `record_event`/`pull_events`, `MembershipPolicy`, `MembershipPolicyChanged`); sin `take_events` ni `Clock`.
- **D5** (R30, P2): Problem Details (`application/problem+json`), con `code` como miembro de extensión y los valores de hoy, `title` genérico por status, el mensaje de hoy en `detail` y cuerpo en los 401 del middleware. D14 la ajusta en el 500.
- **D6** (R2, R1): el sign-in de una cuenta inexistente verifica contra un hash señuelo generado al arrancar.
- **D7** (R5 a R30, R1): cuerpo interino del 500, `{"code":"INTERNAL_ERROR","message":"We couldn't complete your request right now. Please try again."}`.
- **D8** (P1): TDD-1.5 a TDD-1.7, `descartado (histórico; TDD-1 rige desde R1)`.
- **D9** (R29b, hecha; P2): `app/` pasa a `apps/server`; el paquete se sigue llamando `app`.
- **D10** (R12b): verify, authenticate e identify buscan con el identificador normalizado; uno que no se puede construir responde como una cuenta inexistente.
- **D11** (R13b, S3), opción a): `VerifyAccountResponse` vacío; la respuesta sigue siendo 200 con cuerpo `null`.
- **D12** (R16b, S3), opción b): las baterías toman la forma async en R16b, antes de R23 y R24.
- **D13** (R31, P2), opción b): la unicidad del username no distingue mayúsculas, y se conserva la forma registrada.
- **D14** (R30, 2026-11-27): el 500 usa `unexpected(&fault, reporter).with_code(codes::INTERNAL_ERROR)` y va sin `detail`.
- **D15** (R22b, 2026-11-27): R22b confirmada, después de R20b y R22 y antes de R27.
- **D16** (R21b, 2026-11-30): `todo` en deny también en los tests; `dbg!` sí se admite en ellos (`allow-dbg-in-tests`).
- **D17** (R22, 2026-11-30): `OwnerId` acepta solo la forma canónica del UUID (8-4-4-4-12 con guiones, en minúsculas o mayúsculas), la que emite iam, y rechaza el nil; las formas sin guiones, con llaves y `urn:uuid:` pasan a 400 `IAM_INVALID_ACCOUNT_ID_FORMAT` (§5.5).
- **D18** (R26b, P3, 2026-11-30): ERR-2.13 se corrige antes de R27, en R26b. Cada caso de uso tiene su propio enum de campos y de recursos; desaparecen los brazos 500 por campos o recursos que el caso de uso no emite, con sus tests. No cambia el contrato HTTP.
- **D19** (R26c, hecha; P3, 2026-11-30): HEX-7.15, `AccountStatus` queda con los estados y transiciones que se usan (`Registered` y `Active`, y `confirm` construye `Active`); se borran `AccountStatusError` y la máquina de estados. Iba en R26b; *(R26b)* salió a R26c por el punto de corte de 500 líneas.
- **D21** (R30a, 2026-12-02; reemplaza a D1): verificar una cuenta ya verificada responde 409 `IAM_ACCOUNT_ALREADY_VERIFIED`; el código incorrecto o fuera de rango sigue en 400. `VerifyAccountError` distingue `AlreadyVerified` de `InvalidVerification`.
- **D22** (R30a, 2026-12-02): los 401 del middleware llevan un Problem con `code: IAM_UNAUTHENTICATED`, sin `detail`.
- **D20** (sin rebanada, R26b, 2026-11-30): ERR-3.4 y ERR-3.5 (la carrera entre la búsqueda y el `save` en los adaptadores en memoria) quedan en severidad baja porque todavía no hay usuarios reales. Se resuelven con la base de datos real y se reevalúan antes del primer despliegue con usuarios.

### 5.8 Registro de rebanadas

En [`harness-adoption/costs.md`](harness-adoption/costs.md).

### 5.9 Puntos de replanificación

Hay tres: **P1** después de R10 *(hecho, 2026-11-23)*, **P2** después de R19 *(hecho, 2026-11-26)* y **P3** después de R26 *(hecho, 2026-11-30, antes de R27)*. En cada uno, antes de abrir la rebanada siguiente:

1. Auditoría completa con `craft-backend:architecture-reviewer` y actualización de la cabecera del documento (fecha, commit, conteos).
2. `cargo test -p architecture`, y comparar las entradas que quedan en `baseline.txt` con la columna "Entradas hoy" de §5.6 menos lo ya cerrado. Si no coinciden, explicar la diferencia antes de seguir.
3. Revisar las decisiones abiertas de §5.7 que bloquean las rebanadas siguientes: D1 (R13) y D2 (R16, si todavía no se hizo) en P1; D4 (R21, R22) en P2, y D5 (R30) en P3. *(P2: D5, D9 y D13 ya se decidieron en P2.)*
4. Comparar tamaño y tokens reales de §5.8 con lo estimado, y partir las rebanadas que vienen si alguna quedó más grande de lo previsto.
5. Reescribir en este documento lo que cambie del plan (secuencia, IDs, línea base) en un PR de solo documentación, antes de seguir.

P1, P2 y P3 están en [`archive.md`](harness-adoption/archive.md#59-puntos-de-replanificación-p1-p2-y-p3).

### 5.10 Sincronizaciones con el harness

En [`archive.md`](harness-adoption/archive.md#510-sincronizaciones-con-el-harness): la tabla y el detalle de S1 a S5.

## 6. Fricciones con el harness

Lo que el harness no cubrió o cubrió mal durante la adopción. Cada fricción se reporta al harness. Al resolverse, se anota la versión que la cierra.

| Fecha | Rebanada | Fricción | Efecto en la adopción | Estado en el harness |
|---|---|---|---|---|
| 2026-12-01 | R26d | VER-1: ningún test de `tools/architecture` exige que la feature `testing` de un crate se active solo desde `[dev-dependencies]`, ni que cada `mod testing;` lleve `#[cfg(any(test, feature = "testing"))]`. Desde R26d el dominio de iam tiene métodos `pub` de prueba con `expect`; un `features = ["testing"]` en `[dependencies]` los llevaría a producción sin que nada falle. Lo propuso el revisor de R26d. | Hoy nadie activa la feature fuera de los tests (revisado con grep); lo vigila la revisión. Conviene antes de R28, cuando `iam-application` active la de `iam-domain`. *(R27)* El revisor de R27 lo volvió a pedir: R27 suma dos activadores (`communities-infrastructure` y `communities-api`, los dos en `[dev-dependencies]`, revisado a mano). | sin reportar |
| 2026-12-01 | R27 | Skill de adopción y README del stack («Migración incremental»): no dicen cómo partir un crate legacy en crates por capa con la regla de movimientos. Las rutas `crate::{capa}::…` cambian todas al mover, también las de una misma capa, y las macros `#[macro_export]` de las baterías nombran `$crate::application::testing::…`, que no admite una ruta relativa. Tampoco dicen que `[workspace] members = ["contexts/*"]` deja de servir a mitad de la migración, con un contexto partido y otro legacy. | R27 lo resolvió con dos commits previos en el lugar (imports de una misma capa con `super::…`; la macro con `$crate::testing::…` y un reexport temporal en el `lib.rs` viejo) y una verificación propia del movimiento (solo cambian líneas `use` que cruzan capas). R28 lo repite en iam (`slices/R28.md`). | sin reportar |
| 2026-12-01 | R27 | VER-1: ningún test de `tools/architecture` rechaza un extractor `Extension<AuthenticatedAccount>` fuera de `Option<…>` en un crate `*-api` (ERR-4.8: sin el middleware, responde 500 en lugar de 401). Se puede expresar con `syn`. Lo propuso el revisor de R27. | Hoy solo lo fija el test de endpoint de `create` (`responds_401_without_authenticated_account`); un handler nuevo, o los de iam en R28, pueden volver a `Extension<…>` sin que falle nada. Lo vigila la revisión. | sin reportar |
| 2026-12-01 | R29 | README del stack («Contextos legacy», «Se borra al terminar»): dice que al borrar lo marcado `legacy:`, `tests/legacy.rs` y `tests/fixtures/legacy/` «los tests siguen en verde», pero no dice que con eso se van los únicos tests con fixture de seis detectores: `err_4_driving_folds_are_exhaustive` (los `bad_*`), `hex_1_driving_adapters_see_only_use_cases`, `hex_3_domain_does_not_use_kernel_io_primitives`, `hex_4_use_case_contracts_do_not_expose_domain_types`, `hex_6_outbound_port_types_live_in_dtos` y `hex_8_capability_adapters_are_shared_infrastructure` (`hex_2_core_imports_*` y `hex_4_use_case_signatures_*` conservan los fixtures `core_imports` y `mixed`). Tampoco menciona el fixture `mixed`, cuyos contextos legacy (`iam`, `vault`) y `shop/api` solo servían a un test legacy, ni que `module_path` y la resolución de `super::` siguen haciendo falta en `outbound_type_violations` fuera de legacy. | Los detectores siguen actuando sobre el código real (el material de los 39 conjuntos es idéntico antes y después), pero sin un fixture que pruebe que detectan una violación: un cambio que los apague solo se vería si el proyecto la comete. R29 borró también lo legacy de `mixed` y dejó `module_path`/`absolute` como funciones libres. *(S5)* Con la copia fiel de rc.5 vuelven el modo legacy y sus fixtures, y los seis detectores tienen otra vez su test con fixture (`*_are_checked_in_legacy_contexts`, `hex_3_sees_the_legacy_kernel`), todos en verde. La fricción sigue para cualquier proyecto que borre el modo legacy como pide el README. | sin reportar |
| 2026-12-01 | R29 | Plantilla del stack: `members` incluye `tools/*`, así que cualquier directorio de herramientas sin `Cargo.toml` (`tools/scripts`) rompe el workspace (`failed to load manifest`). Y el script que verifica un commit de movimiento (propuesta 22) no viene con la skill. | R29 versionó `tools/scripts/check_moves.py` y cambió `members` a `tools/architecture`. *(S5)* rc.5 sigue con `tools/*` y sin el script: `check_moves.py` se queda en el repo, fuera de la copia fiel, como candidato a venir en la plantilla o en la skill de adopción (propuesta 25). | sin reportar |
| 2026-12-01 | R29 | Plantilla del stack: `[workspace.dependencies]` declara `tokio` con features (`macros`, `rt-multi-thread`, `net`), y Cargo no deja que un miembro le quite features a una dependencia heredada: un adaptador que solo necesita `rt` (el de Argon2, R28b) recibe todas. | R29 dejó `tokio = "1"` en el workspace y cada crate declara las suyas (`full`, para no reducir las efectivas; verificado con `cargo tree -e features`). Reducirlas a lo que usa cada crate queda abierto. | sin reportar |
| 2026-12-02 | S5 | VER-1: en `outbound_type_violations` (`hex_6_outbound_port_types_live_in_dtos`, `tests/naming.rs`), `is_application` excluye las rutas `crate::domain::…`. En legacy esa exclusión no hace nada, porque la raíz de application es `crate::application`. En un crate por capa la raíz es `crate`, así que un tipo de un módulo `domain` propio de application (`crate::domain::X`) en la firma de un puerto saliente, fuera de `dtos/`, pasa sin violación. Es un resto del modo legacy, de cuando el dominio era `crate::domain`. | R29 la quitó (dd9c214), y S5 conserva esa corrección como la única divergencia de lógica con la plantilla de rc.5. Ningún fixture prueba el caso: hoy ninguna application tiene un módulo `domain`, así que no cambia nada en este repo (material y línea base iguales con la condición y sin ella). | sin reportar |
| 2026-12-02 | R30a | Skill de adopción y `tdd`: el corte por contexto de una rebanada de transporte (aquí, Problem Details) choca con un helper de caracterización compartido (`assert_error` en `apps/server/tests/common/`). Cambiarlo en la primera mitad rompe los tests del otro contexto; no cambiarlo deja la primera mitad sin su rojo. La skill no dice cómo partir una rebanada que cambia un helper común de la red de seguridad. | R30a agregó un `assert_legacy_error` interino con el formato de hoy, usado por los cinco tests de communities hasta R30b; esos tests cambian dos veces (de helper, sin cambiar el aserto, y de vuelta), los dos listados en §5.5. | sin reportar |

### Propuestas para reportar

La descripción de cada fricción está en la tabla de arriba; aquí, lo que se le propone al harness. La numeración sigue la de P2: las nueve primeras y la de `unexpected()` sin `code` quedaron corregidas en craft-backend 1.0.0-rc.4, y de la 10 a la 19, en 1.0.0-rc.5 (verificadas en S5). Todas están en `harness-adoption/archive.md`, con el texto anterior de esta lista.

21. **La feature `testing` solo en pruebas (R26d).** Un test `tdd_2_testing_feature_only_in_dev_dependencies` que recorra los `Cargo.toml` y rechace `features = ["testing"]` fuera de `[dev-dependencies]`, y otro que exija `#[cfg(any(test, feature = "testing"))]` en cada `mod testing;`.
22. **Partir un crate legacy con la regla de movimientos (R27).** Que «Migración incremental» traiga la receta: antes de mover, los imports de una misma capa a `super::…` y las macros de batería a `$crate::testing::…` (la ruta del crate por capa), con un reexport temporal en el `lib.rs` legacy; en el commit que mueve, cada `mod.rs` de capa como `lib.rs` y solo cambios en líneas `use` que cruzan capas; y `members` con el contexto partido y el legacy a la vez. Mejor aún, un script que verifique ese commit (renombres y diff sin contar las sentencias `use`). *(R28a)* El script de R27 no se versionó y hubo que reescribirlo; R28a también escribió uno que pasa a `super::…` los imports de una misma capa. Que la skill los traiga evitaría rehacerlos en cada contexto. *(R29)* `tools/scripts/check_moves.py` verifica la variante estricta (renombres al 100 %); no la de R27. *(S5)* Sigue siendo propio del repo: rc.5 no lo trae.
23. **La identidad opcional en el borde (R27).** Un test `err_4_authenticated_account_is_optional` que recorra los handlers de los crates `*-api` y rechace un parámetro `Extension<AuthenticatedAccount>` que no esté dentro de `Option<…>`.
24. **Fixtures al borrar el modo legacy (R29).** Que la plantilla traiga un fixture no legacy para cada detector que hoy solo se prueba con `fixtures/legacy` (los seis de la fricción de R29), y que «Se borra al terminar» liste también las partes legacy de `fixtures/mixed`.
25. **`tools/*` y los scripts de la adopción (R29).** Que la plantilla liste `tools/architecture` en `members` en lugar de `tools/*`, o que traiga los scripts en un directorio que no sea miembro; y que la skill de adopción traiga `check_moves.py` (propuesta 22). *(S5)* Es candidato a venir en la plantilla o en la skill: lo usa cada movimiento desde R29 y no depende de nada propio de este repo.
26. **`tokio` sin features en el workspace (R29).** Que `[workspace.dependencies]` de la plantilla declare `tokio = "1"` y cada crate sus features (`apps/server`, `macros` y `rt-multi-thread`; un adaptador bloqueante, `rt`), con una nota en la guía sobre por qué: un miembro no puede quitar features heredadas.
27. **La exclusión de `crate::domain` en `hex_6` (S5).** Quitar `&& !absolute.starts_with(&["crate", "domain"])` de `is_application` en `outbound_type_violations`, como hace este repo desde R29. No hace nada en legacy y, en un crate por capa, esconde un módulo `domain` de application. Agregar un caso al fixture `mixed` o a uno por capa: un puerto saliente que nombra `crate::domain::X`, definido en application fuera de `dtos/`, tiene que dar violación.
28. **Partir una rebanada que cambia un helper común de la red de seguridad (R30a).** Que la skill de adopción diga cómo: un helper interino con el formato viejo para la mitad que todavía no se migra, listado en §5.5 de las dos mitades, o no partir por contexto cuando el contrato cambia en un helper compartido.
