# Adopción del harness craft-backend

> **Dónde está cada cosa.** Aquí, lo vivo: cabecera, filas abiertas del inventario (§2), dudas abiertas (§4), reglas (§5.1), el índice de las rebanadas pendientes (§5.3) con sus dependencias (§5.4) y sus cambios de contrato (§5.5), cierre de los tests de arquitectura (§5.6), decisiones (§5.7, una línea por decisión), el proceso de los puntos de replanificación (§5.9) y las fricciones sin reportar (§6). En [`harness-adoption/archive.md`](harness-adoption/archive.md), lo cerrado: el resumen de la auditoría (§1), las filas resueltas o descartadas, §3, las dudas resueltas, §5.2, las rebanadas hechas, las filas hechas de §5.5, P1, P2 y P3, las sincronizaciones S1 a S4 (§5.10), la historia de §5.6, el texto completo de las decisiones (§5.7), las fricciones corregidas y el método. En [`harness-adoption/costs.md`](harness-adoption/costs.md), el registro de rebanadas con sus costos (§5.8). En `harness-adoption/slices/<Rn>.md`, el detalle de cada rebanada pendiente; en `harness-adoption/archive/`, el de las que se cierran desde R21 (las anteriores siguen en `archive.md`).
>
> **Qué lee cada sesión.** Una sesión de rebanada (`/craft-backend:adoption R<n>`) lee este documento entero y el archivo de su rebanada, `harness-adoption/slices/R<n>.md`; `archive.md` y `costs.md`, solo si los necesita. Al cerrar la rebanada, en el mismo PR, mueve ese archivo a `harness-adoption/archive/` (`git mv`) y borra su línea del índice de §5.3; si con eso otra rebanada queda sin dependencias pendientes, su estado pasa a *lista*.

Este archivo guarda el estado entre sesiones de la adopción de los principios craft-backend (HEX, ERR, TDD, VER, RS) en este repositorio.

| Dato | Valor |
|---|---|
| Fecha de la auditoría | 2026-11-19; auditorías completas de P1: 2026-11-23, de P2: 2026-11-26 y de P3: 2026-11-30 |
| Plugin | `craft-backend@ai-harness` 0.12.0 en la auditoría; `tools/architecture` de `v1.0.0-rc.4` desde S4 |
| Commit auditado | `d0b0eeb` (rama `ci/sync-development`); P1: `bab68c5` (`main`, después de R10b); P2: `0eaab25` (`main`, después de R19); P3: `bfea81a` (`main`, después de R26) |
| Revisor | `craft-backend:architecture-reviewer`, auditoría completa en solo lectura |
| Hallazgos | 139: 26 de severidad alta, 57 media, 56 baja (P3 sumó 5: RS-3.2, media; TDD-1.9, ERR-2.14, ERR-3.5 y VER-1.10, baja). Desglose por auditoría y revisión en [`archive.md`](harness-adoption/archive.md#cabecera-y-prioridades-lo-resuelto). |

## Cómo mantener este archivo

- Al resolver un hallazgo, cambiar su **Estado** de `abierto` a `resuelto (<commit>)`. Si se descarta, poner `descartado` y el motivo. En el mismo PR, la fila pasa a `harness-adoption/archive.md`, a la tabla de su regla; lo mismo con una fricción corregida. El archivo de una rebanada hecha pasa de `slices/` a `archive/`. Una fila nueva de §5.8 va en `harness-adoption/costs.md`.
- Los IDs de hallazgo (`HEX-1.3`, `ERR-4.2`…) son estables: no se renumeran. Un hallazgo nuevo recibe el siguiente número libre de su regla.
- Después de cada slice de refactor, volver a auditar con architecture-reviewer y actualizar la cabecera (fecha, commit, conteos).
- Tests de caracterización en `app/tests/` (PR #18): son la red de seguridad del refactor y tienen que seguir pasando.
- Cada rebanada se hace con `/craft-backend:adoption R<n> [notas]`. Las reglas propias de este proyecto, que la skill no trae, están en §5.1 ("Ritual de rebanada").

## Prioridades inmediatas

1. **ERR-4.1:** `.env` ya no se versiona (0df9baa), pero `JWT_SECRET` sigue en el historial: **rotar el secreto** en cada entorno donde se haya usado.
2. **RS-1 / HEX-1 / HEX-2:** separar `iam` en crates por capa y crear `IamApi::protect` (R28). `communities` ya está separado (R27, `archive/R27.md`), con la misma regla de movimientos (§5.1). Las precondiciones están en «Precondiciones (P3)» de `slices/R28.md`.

## 1. Resumen

En [`archive.md`](harness-adoption/archive.md#1-resumen): es la foto de la auditoría inicial. Los conteos de hoy están en la cabecera.

## 2. Inventario

### HEX (hexagonal-architecture) y VER

| ID | Regla | archivo:línea | Violación | Sev. | Corrección | Estado |
|---|---|---|---|---|---|---|
| HEX-1.6 | HEX-1 Autenticación | app/src/middleware/auth.rs:17 *(P3)* | El middleware vive en el composition root, no en el `api` de `iam`. Inyecta `VerifiedIdentity` (de `shared::domain`; *P3:* import en :14, inserción en :39-41) en vez de un tipo del borde. Desde R10b consume `VerifyAccessTokenUseCase`, pero importa `iam::infrastructure::http::errors::error_mapper` (línea 12), un detalle del `api` de iam. | alta | `IamApi::protect(routes)` en `iam-api`, que inserta `edge_http::AuthenticatedAccount`. | abierto: desde R11 (7655856) el middleware importa `iam::infrastructure::http::unexpected` en lugar del mapper; sigue siendo un detalle del HTTP de iam (R28). *(P3)* El import de `unexpected` está en :12 *(R27)* Inserta `edge_http::AuthenticatedAccount` en lugar de `VerifiedIdentity` (6cfa315; import en :6, inserción en :40-42); queda el import de `unexpected` de iam (:13) y que viva en `app` (R28) |
| HEX-1.9 | HEX-1 Dependencias | contexts/iam/src/infrastructure/mod.rs:1 *(R27: communities resuelto)* | El adaptador driving (`http`) es un submódulo de `infrastructure`: `api` e `infrastructure` no están separados y pueden importarse entre sí. | alta | Crate `{ctx}-api` separado (RS-1). | abierto: R28 (iam). *(R27)* communities, resuelto (b90fcee): `communities-api` y `communities-infrastructure` son crates separados |
| HEX-2.1 | HEX-2 Núcleo sin framework | contexts/iam/Cargo.toml:11-15 *(P3; antes :11-17)* | `domain` y `application` comparten crate con `uuid`, `argon2`, `rand`, `jsonwebtoken`, `serde`, `chrono` y `axum`, así que todos están disponibles en el núcleo. | alta | Crates `iam-domain` e `iam-application` con solo el kernel. | abierto: R28. *(P2)* Antes salen `uuid` (R20a, hecho en d461bbc) y `chrono` (R21); quedan `argon2`, `axum`, `jsonwebtoken`, `rand` y `serde`, que la separación deja fuera de domain y application. *(R20b)* `rand` ya no se usa en el dominio (8976a8e): solo en `infrastructure/security` (Argon2 y `RandVerificationCodeAdapter`). *(R21a)* `chrono` salió (a93bb86) |
| HEX-6.1 | HEX-6 Transporte | iam/…/requests/sign_up.rs:6, sign_in.rs:6, verify.rs:6, identify.rs:5; responses/signed_up.rs:5, signed_in.rs:5, identified.rs:5 *(R27: communities resuelto)* | Los DTOs HTTP no son `{Caso}HttpRequest`/`{Caso}HttpResponse`, y `CreateRequest` colisiona con el vocabulario de puerto saliente. | baja | `RegisterAccountHttpRequest`, `CreateCommunityHttpResponse` y demás. | abierto: R28 (iam). *(R27)* communities, resuelto (7aded88): `CreateCommunityHttpRequest` y `CreateCommunityHttpResponse` |
| VER-1.10 | VER-1 Tests de arquitectura | tools/architecture/tests/output.rs:158 | `err_4_core_does_not_write_to_output` solo revisa el núcleo: los `eprintln!` de los `unexpected.rs` (capa api) pasan, así que nada impide registrar el árbol B fuera del `FaultReporter` en un `{ctx}-api`. Hallado en P3. | baja | Proponerlo al harness (§6, propuesta 19): la regla de salida también para la capa api, con exención para los adaptadores de capacidades. | abierto: sin rebanada (depende del harness; R30 borra los dos `eprintln!` de todos modos) |

### ERR (error-handling)

| ID | Regla | archivo:línea | Violación | Sev. | Corrección | Estado |
|---|---|---|---|---|---|---|
| ERR-3.4 | ERR-3 Error declarado | contexts/iam/src/application/ports/outbound/account_repository.rs (`save`); register_account/handler.rs:107, carrera contra :81-99 *(P3; P2: :92)* | `save -> Result<(), Fault>` no declara el duplicado: con una carrera entre `find_*` y `save`, un adaptador con índice único respondería un 500 en lugar del `Conflict`. *(P3, corregido)* Con el adaptador en memoria sí pasa, y sin error: dos altas simultáneas guardan dos cuentas con el mismo email o username, y el `hash` entre `find` y `save` agranda la ventana. Hallado en la revisión de R11. | baja | Al llegar la persistencia real, `AccountRepositoryError::Duplicate { resource }` declarado en el puerto, con su caso en la batería, traducido a la hoja `Conflict`. | abierto: sin rebanada (con el primer adaptador persistente). *(D20)* Severidad baja mientras no haya usuarios reales; se reevalúa antes del primer despliegue con usuarios |
| ERR-3.5 | ERR-3 Error declarado | contexts/communities/application/src/ports/outbound/community_repository.rs:11 (`save`); create_community/handler.rs:64-72 y :98 *(R27)* | Lo mismo que ERR-3.4 en communities: entre `find_by_slug` y `save` hay una carrera, y dos altas simultáneas guardan dos comunidades con el mismo slug. Hallado en P3. | baja | `CommunityRepositoryError::Duplicate`, con su caso en la batería, traducido a `Conflict`. | abierto: sin rebanada (con el primer adaptador persistente, como ERR-3.4). *(D20)* Severidad baja mientras no haya usuarios reales; se reevalúa antes del primer despliegue con usuarios |
| ERR-4.1 | ERR-4 Secretos | .env:1 | `JWT_SECRET` está versionado; `.gitignore:1-2` no excluye `.env`. | alta | Sacar `.env` del índice y rotar el secreto; `.env.example` sin valores. | en curso (0df9baa): fuera del índice; falta rotar el secreto |
| ERR-4.6 | ERR-4 Problem Details | iam/…/http/api_error_http_response.rs:6 y communities/…/http/api_error_http_response.rs:6 (hasta R25, `shared/src/infrastructure/http/api_error_response.rs:4`); app/src/middleware/auth.rs:29, 45 *(P3; antes 42)* | Las respuestas de error usan `{code,message}` y el 401 va con cuerpo vacío, no en RFC 9457. | media | `edge_http::Problem` con un helper por hoja. | abierto: R30 (D5 decidida) *(R27)* El de communities está en `contexts/communities/api/src/api_error_http_response.rs:6`. El 401 nuevo de `create` sin identidad (ERR-4.8) ya es `Problem::unauthorized()`; ninguna ruta de `app` llega a él |
| ERR-4.7 | ERR-4 Manejador global | *(P3)* contexts/{iam,communities}/src/infrastructure/http/unexpected.rs:19; app/src/middleware/auth.rs:49 (antes app/src/server.rs:24-27) | No hay manejador del árbol B, ni `FaultReporter`, ni `CatchPanicLayer`. Los `todo!`/`expect` cortan la conexión y las fallas técnicas no se registran. | media | `CatchPanicLayer` + `unexpected()` que reporta y devuelve un 500 genérico. | abierto: R5 (29890cb) existe el trait `FaultReporter`; desde R11 (7655856) `unexpected()` vive en `iam/…/infrastructure/http/unexpected.rs` y lo usan los `fold` de iam y el middleware (el mapper, hasta R19), con el `Fault` en stderr como interino; R17 (9614aaa) sacó el de communities a `communities/…/infrastructure/http/unexpected.rs`, que usan el `fold` de create y el mapper; faltan el adaptador, `edge/http` y `CatchPanicLayer` (R26, R30). *(S4)* Con `edge/http` de rc.4, `unexpected(&fault, reporter).with_code(codes::INTERNAL_ERROR)` reemplaza a los dos `unexpected.rs` (R30). *(R26)* Hechos el adaptador (`infrastructure/stderr`, b145b39), `edge/http` (b145b39, todavía sin dependientes) y `CatchPanicLayer` en `app/src/server.rs` (7b21d2b): un panic responde el 500 de D7 y su payload va al `FaultReporter`. Queda R30: los `unexpected.rs` de cada contexto siguen escribiendo en stderr con `eprintln!`. *(P3)* Solo imprimen el `Display` del detalle, y `StderrFaultReporterAdapter` recorre la cadena de `source()`: hasta R30, los panics y los `Fault` se registran con formatos distintos *(R27)* El de communities está en `contexts/communities/api/src/unexpected.rs:19` |
| ERR-2.14 | ERR-2 Contrato cerrado | app/src/middleware/auth.rs:44 | `VerifyAccessTokenError::Unauthenticated` no tiene un test de borde con un doble que produzca la variante: el único test del middleware (:82) cubre el `Fault`, y el 401 solo lo fijan los tests de caracterización, con JWT real. Hallado en P3. | baja | `protect_rejects_an_unauthenticated_token_with_401` con `StubVerifyAccessTokenUseCase`, junto a los rojos de `IamApi::protect`. | abierto: R28 |

### TDD (tdd)

| ID | Regla | archivo:línea | Violación | Sev. | Corrección | Estado |
|---|---|---|---|---|---|---|
| TDD-1.8 | TDD-1 Test que lo exija | app/src/containers/iam.rs:52 (Argon2 se construye adentro) y :62 (señuelo) *(P3)* | La propagación del `Fault` del hash del señuelo al arrancar (R9) no tiene test: `IamContainer::initialize` construye Argon2 por dentro y no admite un doble que falle. Hallado en R9 y registrado en P1. | baja | Test de arranque con un hasher que falla, cuando `IamApi` reciba sus adaptadores. | abierto: R28 |
| TDD-1.9 | TDD-1 Test que lo exija | app/src/server.rs:39 | Ningún test exige que `Server::build` aplique `catch_panics`, ni que lo haga por dentro de `TraceLayer`: los dos tests (server.rs:121, :138) llaman a `catch_panics` sobre un router suelto. Si se borra la línea 39, todo sigue en verde y un panic vuelve a cortar la conexión, sin reporte. R26 lo aceptó (`archive/R26.md`) sin abrir una fila. Hallado en P3. | baja | Test que pase por `Server::build` con una ruta que entra en pánico y un `FaultReporter` espía, y afirme el 500 y el reporte. Necesita que `app` reciba el reporter y los casos de uso desde afuera, la misma costura que TDD-1.8. | abierto: R28 |
| TDD-2.12 | TDD-2 Batería portable | contexts/iam/src/application/testing/contracts/password_hashing_service.rs:80-94; el `expect` en :87-88 *(P3)* | `truncated_hash_is_a_fault` corta el hash en el último `$` y lo envuelve en un `HashedPassword` con `expect("contrato: …")`: depende del largo del hash de Argon2: truncado queda en unos 54 caracteres (51 con el Fixed), apenas por encima del mínimo de 50 de `HashedPassword`. Un adaptador con un hash más corto entra en pánico en el `expect` en lugar de probar el escenario. Nota del revisor de R23; inventariado en R24. | baja | Derivar el hash truncado del resultado del propio adaptador sin depender del largo: p. ej., quitarle caracteres al final mientras siga siendo un `HashedPassword` válido, o que la batería reciba el truncado del caller. | abierto: sin rebanada; con el primer adaptador nuevo de `PasswordHashingService` |

### RS (rust-stack)

| ID | Regla | archivo:línea | Violación | Sev. | Corrección | Estado |
|---|---|---|---|---|---|---|
| RS-1.1 | RS-1 Crate por capa | Cargo.toml:2-8 *(P3)* | Un crate por contexto (`contexts/*`), con las capas como módulos; no hay `kernel/` *(P3: `edge/http` existe desde R26, b145b39)*. | alta | `contexts/{ctx}/{domain,application,infrastructure,api}` (migración incremental). | abierto: R27 y R28 *(R27)* `communities` separado en `communities-{domain,application,infrastructure,api}` (b90fcee); queda `iam` (R28) |
| RS-1.2 | RS-1 Kernel | shared/Cargo.toml:2 | El kernel se llama `shared` y tiene capas propias. *(P3)* Ya solo le queda `shared/src/domain/model/` (`VerifiedIdentity`), que borra R27. | media | `kernel/` (solo std) + `edge/http`. | abierto: R29 *(R27)* `shared/src/domain/` ya no existe (cd407cf); `shared` queda con solo std |
| RS-3.2 | RS-3 Puertos async | contexts/iam/src/infrastructure/security/argon2_password_hashing.rs:36 | Argon2 calcula `hash` y `verify` de forma síncrona dentro del future y bloquea un worker de tokio decenas de ms en cada alta y cada login. RS-3.1 está resuelto (`archive.md`), y `slices/R28.md` citaba «RS-3.1, el resto» sobre un ID cerrado, así que lo pendiente no tenía fila. Hallado en P3. | media | `spawn_blocking` en `iam-infrastructure`, que puede declarar `tokio`, con la batería bajo un runtime real. | abierto: R28 |

## 3. Reglas que se cumplen

En [`archive.md`](harness-adoption/archive.md#3-reglas-que-se-cumplen).

## 4. Dudas y hallazgos plausibles sin confirmar

No cuentan en el inventario. Si se confirman, pasan a él con el siguiente ID libre de su regla.

- **El señuelo y los parámetros de Argon2 (R2).** `verify` usa los parámetros del hash guardado. Si `Argon2::default()` cambia al actualizar el crate, el señuelo (generado al arrancar con los parámetros nuevos) y los hashes viejos dejan de costar lo mismo. Hoy no pasa; habría que revisarlo al subir `argon2` o al cambiar sus parámetros.
- **`Account` deriva `Debug` con `HashedPassword` dentro** (account.rs:14). Cualquier log futuro con `{:?}` filtra el hash. No viola nada hoy, quitando el `dbg!` de ERR-4.2. *(P2)* También imprime el código de verificación pendiente, dentro de `AccountStatus::Registered`.
- **Tests de caracterización en `app/tests/`.** Prueban reglas de negocio (longitudes, formatos) por el endpoint, y con adaptadores reales en vez de `Stub…UseCase`. Es la violación típica de TDD-2, pero están ahí a propósito como red de seguridad para el refactor. No los conté.
- **Verificar dos veces** devuelve `InvalidVerification` (400). Podría ser `Conflict`, pero depende de la semántica del producto (ERR-2).
- **Tratar `shared/` como el kernel.** Según rust-stack, los tests de arquitectura ignorarían `shared` como crate *legacy*. Se auditó contra HEX-8 porque hoy cumple ese papel. Si se decide que no es el kernel, HEX-8.1 a HEX-8.9 pasan a ser hallazgos de HEX-1/HEX-2 (un crate compartido entre contextos).
- **`contexts/iam/Cargo.lock` y `.idea/` versionados.** No violan ningún principio; no se contaron.
- **Enumeración por `identify` y `verify` (P1).** `/auth/identify` (público) y `/auth/verify` responden 404 o 200 según exista la cuenta, e `identify` además expone el estado. Queda la enumeración que D6 cerró en el login.
- **Código de verificación sin límite de intentos (P1).** Son 6 dígitos y nada limita los intentos.
- **Nadie entrega el código de verificación (P1).** Ningún puerto lo envía al usuario, así que la verificación solo se completa en los tests.
- **`HashedPasswordError` como respuesta de cliente (400).** Solo se produce si el hasher devuelve algo raro, así que sería árbol B. Queda dentro de ERR-1.1 y no aparte.

## 5. Plan de rebanadas

Las rebanadas se citan como **R1…R31** (con las intermedias R10a, R10b, R12b, R13b, R16b, R20a, R20b, R22b, R26b, R26c, R26d y R29b) y las sincronizaciones, como **S1…S5**. Cada una es un PR que tiene que estar verde en CI. En ese mismo PR se actualiza el inventario (`resuelto (<commit>)`) y, al terminar, se vuelve a auditar con `craft-backend:architecture-reviewer`. El avance de cada rebanada se anota en §5.8.

Datos verificados que condicionan el plan:
- Un contexto legacy no puede depender de un crate `edge/*`. Todas las capas virtuales comparten el manifiesto, y `(Domain, Edge)` está prohibido. En `iam` aparecería una entrada nueva en `contexts/iam/Cargo.toml`. En `communities` seguiría viva la entrada de HEX-1.1.
- `hex_2_core_depends_only_on_std_and_the_kernel` cuenta también las `[dev-dependencies]`. Después de la separación, los tests de application no pueden usar tokio.
- Los tests de caracterización fijan `IAM_INVALID_ACCOUNT_ID(_FORMAT)` en `/communities/create`, los bodies `{code,message}` exactos y el 401 con cuerpo vacío. Además documentan como "CURRENT BEHAVIOR" el duplicado por mayúsculas (HEX-7.1).
- `AccountStatus::from_str` no se usa fuera de los tests: ningún adaptador persiste en texto. *(P2)* `AccountFactory::reconstitute` ya no existe (R19, 0a3c49a).
- Decidido por el usuario: `account_lifecycle.rs` admite **adaptación mecánica**.

### 5.1 Reglas transversales

- **Trinquete.** Cuando un PR mueve o renombra un archivo que figura en `baseline.txt`, en ese mismo PR la violación tiene que desaparecer. Si no, el archivo no se toca. Antes de abrir cada PR: `cargo test -p architecture`.
- **Red de seguridad.** `app/tests/` no se modifica, salvo en los cambios de contrato listados en §5.5.
- **Ritual de rebanada (`/craft-backend:adoption R<n>`).** Lo que este proyecto agrega a la skill. Antes estaba en `.claude/commands/slice.md`:
  - commits en inglés, con Conventional Commits;
  - si el archivo de la rebanada (`slices/R<n>.md`) lo indica, se quitan los `#[allow(...)]` que apuntan a sus hallazgos;
  - cada rebanada termina en un PR contra `main`, aunque la invocación no lo pida, con la fila de §5.8 en `Tokens: pendiente` hasta que el usuario pase el `/cost`.
- **`account_lifecycle.rs` (decidido: adaptación mecánica).** Se permite cambiar imports, nombres, `.await`/`block_on` y reemplazar `code()` por un `matches!` sobre la variante equivalente. Ningún escenario ni aserto cambia de significado. El PR enumera cada adaptación.
- **Helpers de `app/tests/common/` (decidido en P1: adaptación mecánica, como lifecycle).** Se permite cambiar imports, nombres, la construcción de la app (como el `.expect("app builds")` de R9) y `.await`, sin que cambie ningún escenario ni aserto. El PR enumera cada adaptación. Los cambios de contrato de §5.5 (p. ej. `assert_error` en R30) siguen siendo cambios de contrato, no adaptaciones.
- **Fallas por operación en los dobles (desde R8).** Cada `Fake…Adapter` tiene `failing()` y `failing_on({Concepto}Operation)`, y cada llamada al puerto de un handler tiene su `fails_with_unexpected_when_<operación>_fails`. `communities` lo adopta en R16.
- **TDD.** El "rojo" de los tests de arquitectura es la entrada de la línea base. Al corregir la violación, el test falla con "Ya no violan: borrar", y el PR borra esa línea. Los tests que hoy afirman sobre `code()` se reemplazan por la versión que afirma sobre la variante: primero se escribe la nueva, en rojo, y después se borra la vieja (ERR-2.6).
- **Una dependencia, una entrada.** Desde S1, las claves de los tests de dependencias son `ruta/Cargo.toml#sección.paquete`, con `n` = número de capas virtuales que la ven. La rebanada que quita un paquete de un `Cargo.toml` borra sus entradas en el mismo PR, aunque el plan asignara el cierre a otra rebanada.
- **Movimientos sin cambios de contenido (desde R21a, regla del usuario).** Un archivo que se mueve o se renombra lo hace en un commit propio, con el contenido idéntico (`git show -M` da 100 % de similitud). *(R22b, aclaración del usuario)* El commit que mueve un archivo no cambia su contenido; solo se permiten los ajustes de rutas en otros archivos que hagan falta para compilar (las declaraciones de módulo y los imports que lo nombran). Reunir varios archivos en uno, o cambiar lo que dice, va en otro commit. *(R27, precisión del usuario)* Cuando el movimiento parte un crate (un contexto legacy que pasa a un crate por capa), en el commit que mueve, el contenido de los archivos movidos solo puede cambiar en líneas `use` que cruzan capas (`crate::domain::…` pasa a `{ctx}_domain::…`). Para eso, antes y en el lugar, los imports entre archivos de una misma capa pasan a rutas relativas (`super::…`), con la misma lista de tests por nombre antes y después. Se verifica así, y la salida va en el PR: `git diff -M --stat main` muestra cada archivo movido como renombre, y el diff de esos archivos, sin contar los renombres, contiene solo líneas `use`. Con el trinquete, la violación de un archivo de `baseline.txt` se corrige antes en el lugar, así que su entrada cae por el import o por el borrado del archivo, nunca por un cambio de ruta.
- **Firma que pasa a ser falible (desde S3, craft-backend 1.0.0-rc.3).** El commit de la firma falla fuerte con `.expect("pendiente: …")`, nunca descarta el `Fault`, y el `?` llega en el commit siguiente, con su test en rojo contra el commit padre. Reemplaza la secuencia de R10a, que descartaba el `Fault` de forma explícita. `rs_2_expect_names_the_invariant` admite `"pendiente:"`, y el revisor lo reporta si llega al final de la rebanada.
- **Baterías de contrato nuevas (desde S3).** Nacen con la forma final aunque el puerto siga síncrono: casos `pub async fn`, macro con `run` invocada con `run: block_on` y `#![expect(clippy::unused_async, reason = "puerto todavía síncrono: …")]` (receta "Puerto todavía síncrono" del README del stack).
- **La línea base solo crece en una sincronización con el harness.** Esa sincronización va en un PR propio, sin código de producción, y con el análisis de la línea base vieja frente a la nueva: entradas que se mantienen, las que cambian de clave, las que desaparecen y las nuevas, con ID del inventario y rebanada (ver §5.10). **Nunca en una rebanada.** Si una entrada desaparece sin un cambio de formato que lo explique, el PR se detiene: puede ser un cierre en falso.

### 5.2 Errores y estructura: recomendación

En [`archive.md`](harness-adoption/archive.md#52-errores-y-estructura-recomendación): la recomendación ya se aplicó en las fases 1 a 3.

### 5.3 Secuencia

Tamaños: XS (<50 líneas), S (<200), M (<500), L (>500 o muchos archivos).

Las fases 0 a 3, R20a, S4, R20b, R21a, R21b, R22, R22b, R23, R24, R25, R26, P3, R26b, R26c, R26d y R27 están hechas: su detalle está en [`archive.md`](harness-adoption/archive.md#53-secuencia-rebanadas-hechas); el de R21a y R21b, en [`archive/R21.md`](harness-adoption/archive/R21.md); el de R22, en [`archive/R22.md`](harness-adoption/archive/R22.md), el de R22b, en [`archive/R22b.md`](harness-adoption/archive/R22b.md), el de R23, en [`archive/R23.md`](harness-adoption/archive/R23.md), el de R24, en [`archive/R24.md`](harness-adoption/archive/R24.md), el de R25, en [`archive/R25.md`](harness-adoption/archive/R25.md), el de R26, en [`archive/R26.md`](harness-adoption/archive/R26.md), el de R26b, en [`archive/R26b.md`](harness-adoption/archive/R26b.md), el de R26c, en [`archive/R26c.md`](harness-adoption/archive/R26c.md), el de R26d, en [`archive/R26d.md`](harness-adoption/archive/R26d.md), y el de R27, en [`archive/R27.md`](harness-adoption/archive/R27.md). P3 está en [`archive.md`](harness-adoption/archive.md#59-puntos-de-replanificación-p1-p2-y-p3).

Una línea por rebanada pendiente, en el orden del plan. El detalle (alcance, IDs, línea base, rojos, riesgos, contrato, tamaño y notas) está en `harness-adoption/slices/<Rn>.md`. *Lista* quiere decir que sus dependencias (§5.4) ya están hechas.

| Rebanada | Estado | Depende de | Detalle |
|---|---|---|---|
| R28. Separar `iam` y crear `IamApi::protect` | lista | R27, R26d, R26b, R26c, R20b, R21a, R21b, R22b, R23, R25 y R26 (hechas) | [`R28.md`](harness-adoption/slices/R28.md) |
| R29. `shared` pasa a ser `kernel/` | pendiente | R28 (`shared/` ya sin entradas, desde R25) | [`R29.md`](harness-adoption/slices/R29.md) |
| R29b. `app/` pasa a `apps/server` (D9) | pendiente | R29 | [`R29b.md`](harness-adoption/slices/R29b.md) |
| S5. Sincronización con ai-harness `v1.0.0-rc.5` | pendiente | R28 (ver la nota de abajo) | §5.10 y la nota de abajo |
| R30. Problem Details (D5) | pendiente | S5, R28 (y R26, hecha); paralela a R29 | [`R30.md`](harness-adoption/slices/R30.md) |
| R31. El username no distingue mayúsculas (D13 b) | pendiente | R30 | [`R31.md`](harness-adoption/slices/R31.md) |

> **P3 hecho (2026-11-30, sobre `bfea81a`).** Ver §5.9. Agregó R26b (D18 y D19) antes de R27. *(R26b)* D18 solo pasó de 500 líneas, así que D19 salió a R26c, como preveía el punto de corte. El usuario agregó R26d (helpers de prueba del dominio con la feature `testing`), antes de R27. *(R26d)* Hecha. *(R27)* Hecha.
>
> **S5: sincronización con ai-harness `v1.0.0-rc.5` (agregada en R26b, a pedido del usuario).** Va después de R28 y antes de R30. Sigue la regla de §5.1 («La línea base solo crece en una sincronización con el harness»): PR propio, sin código de producción, con el análisis de la línea base vieja frente a la nueva en cuatro grupos (se mantienen, cambian de clave, desaparecen y nuevas, con ID del inventario y rebanada). **No se sincroniza mientras R27 o R28 estén en curso**, aunque el release traiga alguna regla de las propuestas 15, 18 o 19 (§6): así la línea base que mueven esas dos rebanadas no cambia a mitad de la separación. Reemplaza la condición de P3 («S5 antes de la rebanada siguiente»). R29 no la espera; R30 sí.

### 5.4 Dependencias y paralelismo

Las dependencias de cada rebanada pendiente están en el índice de §5.3. El diagrama completo, con las rebanadas hechas, y las notas de paralelismo están en [`archive.md`](harness-adoption/archive.md#54-dependencias-y-paralelismo-diagrama-completo). Siguen rigiendo:

- `[P1]`, `[P2]` y `[P3]` son los puntos de replanificación de §5.9 (los tres hechos). No se arranca la rebanada siguiente sin cerrar el punto.
- R21 se partió en R21a (#60) y R21b: las dos están hechas.
- R26b se partió en R26b (D18) y R26c (D19) por el punto de corte. R26d y R27 están hechas; R28 ya no espera a nada.
- S5 va después de R28 y antes de R30, nunca con R27 o R28 en curso (nota de §5.3).

### 5.5 Cambios de contrato HTTP (todos explícitos)

Aquí, las filas pendientes. Las hechas están en [`archive.md`](harness-adoption/archive.md#55-cambios-de-contrato-http-filas-hechas); la última es la de R27 (ninguno: `app/tests/` no cambia; `create` sin identidad responde 401 en lugar de 500, una rama que ninguna ruta de `app` alcanza); antes, la de R26c (ninguno, D19: `identify` sigue respondiendo `registered` o `active`); antes, la de R26b (ninguno, D18: desaparecen brazos 500 inalcanzables, no respuestas); antes, la de R26 (un panic responde el 500 de D7 en lugar de cortar la conexión, sin cobertura previa en `app/tests/`); antes, la de R25 (ninguno: `ApiErrorResponse` sale del kernel como un `ApiErrorHttpResponse` por contexto, con el mismo cuerpo); antes, la de R24 (ninguno: los puertos de communities pasan a `BoxFuture` sin cambiar las respuestas), la de R23 (ninguno, lo mismo en iam), la de R22b (ninguno: `Field` cerrado cambia los tipos de las hojas, no las respuestas) y la de R22 (D17: `OwnerId` solo en la forma canónica, de 200 a 400 `IAM_INVALID_ACCOUNT_ID_FORMAT` para las formas sin guiones, con llaves y `urn:uuid:`).

| Rebanada | Cambio | Tests de caracterización que cambian |
|---|---|---|
| R28 | Solo si cambia el fallback: ruta desconocida sin token, de 401 a 404 | `unknown_route_without_token_returns_401` |
| R29b | Ninguno: `app/` pasa a `apps/server` (D9) | ninguno: los tests se mueven sin cambiar (adaptación mecánica, si hace falta, de los imports) |
| R30 | D5: Problem Details en todos los errores y en los 401 (`application/problem+json`, `title` genérico por status, el mensaje de hoy en `detail`, `code` como miembro de extensión con los mismos valores; los 401 del middleware, con cuerpo). Los status y los `code` no cambian. *(S4)* Con `unexpected(&f, r).with_code(codes::INTERNAL_ERROR)` de rc.4, el 500 queda sin el mensaje de D7 en `detail` (D14: decidido) | `assert_error` (`app/tests/common/mod.rs`) y los dos `raw_body == ""` (`communities_api.rs:47`, `auth_api.rs:643`) |
| R31 | D13 b: el username no distingue mayúsculas. El alta con un username que solo difiere en mayúsculas pasa de 201 a 409 `IAM_ACCOUNT_USERNAME_ALREADY_EXISTS`; authenticate e identify con el username en otras mayúsculas encuentran la cuenta (de 401 `IAM_LOGIN_FAILED` y de 404, a la respuesta de la cuenta); identify responde el username registrado | **Nuevos:** `register_rejects_same_username_with_different_casing_with_409`, `authenticate_finds_the_account_with_a_username_in_another_casing` e `identify_with_a_username_in_another_casing_returns_the_registered_username`. Ningún test de `app/tests/` ni de `account_lifecycle.rs` fija hoy que el username distingue mayúsculas (buscado en P2), así que no cambia ninguno |

### 5.6 Cierre de cada test de arquitectura

Desde S1 la columna cuenta entradas con el formato nuevo (una por dependencia en los `Cargo.toml`). Entre paréntesis va el total de violaciones que admiten, sumando las `n`.

Aquí, solo los tests con entradas abiertas. Los tests en cero, la conciliación de P2 (las entradas, por número), las de R1, P1, S2, S3 y S4 y las sumas por rebanada anteriores están en [`archive.md`](harness-adoption/archive.md#56-cierre-de-cada-test-de-arquitectura-historia).

| Test | Entradas hoy (después de R27) | Justo antes de S1 | Queda en cero en |
|---|---|---|---|
| `hex_2_core_depends_only_on_std_and_the_kernel` | 5 (10) | 3 | R28 *(P2)*: R20a −1 (`uuid` de iam; d461bbc), R21a −2 (`chrono`; a93bb86), R22 −2 (`uuid`, c73cebe, y `http`, 5dff186, de communities), R25 −1 (`serde` de `shared`; 58203ce), R27 −2 (`axum`, `serde`; hecho en b90fcee), R28 −5 (`argon2`, `axum`, `jsonwebtoken`, `rand`, `serde`). Antes de P2: R21 −2, R25 −1, R27 −4, R28 −6 |
| `hex_2_server_frameworks_only_at_the_edge` | 1 (3) | 2 | R28 (R27 −1, hecho en b90fcee; R28) |
| `hex_6_transport_types_carry_the_transport_name` | 7 | 9 | R28 (R27 −2, hecho en 7aded88; R28) |

**Precondiciones de R28 y R29 (P2, revalidadas en P3).** Están en el archivo de cada rebanada (`slices/R28.md` y `slices/R29.md`, «Precondiciones (P2)» y «Precondiciones (P3)»).

**Línea base en P3 (sobre `bfea81a`).** 18 entradas, 29 violaciones, sin cambios desde R26: R27 −5 y R28 −13 la dejan vacía. R26b, R26c y R26d no la cambiaron. *(R27)* R27 la dejó en 13 entradas y 20 violaciones (−5 y −9): las 13 son de iam y las cierra R28. La tabla de las 18, con su ID y su rebanada, está en [`archive.md`](harness-adoption/archive.md#56-cierre-de-cada-test-de-arquitectura-historia) («Línea base en P3»).

**Suma por rebanada desde S4:** R20b −1, R21 −9, R22 −4, R25 −3, R26 0, R26b 0, R26c 0, R27 −5 y R28 −13. S5 puede sumar entradas (§5.1). El detalle de cada una está en [`archive.md`](harness-adoption/archive.md#56-cierre-de-cada-test-de-arquitectura-historia).

Los hallazgos que no son de código no tienen rebanada:
- ERR-4.1: rotar el secreto, una acción del usuario.
- TDD-1.5, TDD-1.6 y TDD-1.7: descartados por D8.

### 5.7 Decisiones del usuario

Todas decididas; el texto completo, con su planteo, está en [`archive.md`](harness-adoption/archive.md#57-decisiones-del-usuario-texto-completo). Una línea por decisión, con la rebanada que la aplica:

- **D1** (R13, P1): verificar dos veces sigue en 400 `IAM_ACCOUNT_INVALID_VERIFICATION`; el 409 se revisa con R30.
- **D2** (R16, P1), opción a): `OwnerId` valida el formato UUID y rechaza el nil, con los códigos `IAM_INVALID_ACCOUNT_ID(_FORMAT)`.
- **D3** (R18, R1): se elimina `ListPublicCommunities`.
- **D4** (R21, R22, P1): se retira el andamiaje de eventos sin uso (`AccountEvent`, `record_event`/`pull_events`, `MembershipPolicy`, `MembershipPolicyChanged`); sin `take_events` ni `Clock`.
- **D5** (R30, P2): Problem Details (`application/problem+json`), con `code` como miembro de extensión y los valores de hoy, `title` genérico por status, el mensaje de hoy en `detail` y cuerpo en los 401 del middleware. D14 la ajusta en el 500.
- **D6** (R2, R1): el sign-in de una cuenta inexistente verifica contra un hash señuelo generado al arrancar.
- **D7** (R5 a R30, R1): cuerpo interino del 500, `{"code":"INTERNAL_ERROR","message":"We couldn't complete your request right now. Please try again."}`.
- **D8** (P1): TDD-1.5 a TDD-1.7, `descartado (histórico; TDD-1 rige desde R1)`.
- **D9** (R29b, P2): `app/` pasa a `apps/server`.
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

En [`archive.md`](harness-adoption/archive.md#510-sincronizaciones-con-el-harness): la tabla y el detalle de S1 a S4.

## 6. Fricciones con el harness

Lo que el harness no cubrió o cubrió mal durante la adopción. Cada fricción se reporta al harness. Al resolverse, se anota la versión que la cierra.

| Fecha | Rebanada | Fricción | Efecto en la adopción | Estado en el harness |
|---|---|---|---|---|
| 2026-11-26 | R20a | La cabecera de `material-exempt.txt` y la skill de adopción dicen que el agente nunca escribe el archivo y que el hook `pre-edit` lo bloquea, pero el hook dejó borrar una exención. No queda claro si borrar es del agente (lo pide el test con "borrar de material-exempt.txt") o también solo del usuario. *(2026-11-27)* La asimetría es el punto: agregar una exención requiere una persona, y quitarla no. | El plan preveía detenerse; el usuario pidió que el agente la borrara, y el `Edit` pasó. | sin reportar |
| 2026-11-26 | S4 | Comando del plugin: `/craft-backend:adoption` pide leer entero `docs/harness-adoption.md`, y el documento (325 KB) pasa el límite de lectura de la herramienta. | Hubo que leerlo por partes, con riesgo de saltear una sección. Este PR lo parte en un documento vivo, `archive.md` y `costs.md`. *(R20b)* La partición (#57) no alcanzó: el documento vivo (104 KB, unos 50k tokens) sigue pasando el tope de una lectura (25k tokens). La primera lectura se cortó en la línea 186 de 622, y el resto entró con una segunda lectura forzada (`allow_large`). Se leyó entero, pero en dos partes. *(2026-11-27)* Un PR de solo documentación pasó el detalle de cada rebanada a `slices/<Rn>.md` (§5.3 queda como índice) y más historia a `archive.md`. Ahora cada sesión lee el vivo y el archivo de su rebanada. **La skill de adopción debería traer esta estructura de serie**, en lugar de que cada proyecto la descubra cuando el documento ya no entra. | sin reportar |
| 2026-11-26 | S4 | Comando del plugin: dice que el PR se abre solo si el usuario lo pidió, y el ritual del proyecto (§5.1) pide un PR contra `main` en cada rebanada, aunque la invocación no lo pida. | Rige §5.1, pero la contradicción se resuelve a mano en cada invocación. La fricción de 2026-11-23 (el PR solo si se pide) figura corregida en rc.2, y en S4 la instrucción sigue. | sin reportar |
| 2026-11-26 | S4 | Comando del plugin: el paso de sincronización no corre `ARCH_REQUIRE_MATERIAL=1`: queda fuera de los pasos de `sincronizar`, aunque una plantilla nueva puede dejar vacío un conjunto o hacer innecesaria una exención. | S4 lo corrió a mano. Sin eso, una exención de más o un conjunto vacío nuevo se habrían visto recién en CI. | sin reportar |
| 2026-11-26 | S4 | Comando del plugin: la comparación de la plantilla con lo copiado solo cubre `tools/architecture`. Lo que el proyecto copió de otras partes de la plantilla (`infrastructure/uuid`, `kernel/src/model.rs`, `edge/http`) no se compara. | S4 lo comparó a mano (§5.3 del archivo, S4): `infrastructure/uuid` sin cambios, `model.rs` admite `Entity` e `Identifier`, `edge/http` trae `UnexpectedProblem`. Sin eso, R21, R26 y R30 habrían seguido con la plantilla de rc.3. | sin reportar |
| 2026-11-27 | R20b | VER-1: ningún test de `tools/architecture` exige que cada puerto de `ports/outbound` tenga su batería en `testing/contracts/`, que cada doble la invoque, ni que el doble de un puerto falible tenga `failing()` (TDD-2). Lo propuso el revisor de R20b. | Hoy se cumple, revisado a mano en cada rebanada. | sin reportar |
| 2026-11-30 | R21b | Plantilla del stack: `[workspace.lints.clippy]` de la plantilla solo prohíbe `unwrap_used`, como este proyecto antes de VER-1.7. No trae `todo` ni `dbg_macro` en deny, aunque RS-2 y ERR-4 los excluyen de producción. Además, clippy no tiene `allow-todo-in-tests`, así que no hay forma de permitir `todo!` solo en los tests desde `clippy.toml`, como `unwrap`. | R21b agregó los dos lints y `allow-dbg-in-tests`; para `todo` decidió el usuario (D16). | sin reportar |
| 2026-11-30 | R23 | Plantilla del stack: no tiene un ejemplo con dos casos de uso que compartan hojas. En `v1.0.0-rc.4`, el único caso de uso con `Validation` y `Conflict` es `CreateCommunity`; el de iam (`VerifyAccessToken`) no usa ninguna de las dos. Así que no muestra si `Field` es del contexto o de cada contrato, ni qué hace el `fold` de un caso de uso con los campos que no emite. `resource: &'static str` en `Conflict` tampoco tiene un segundo productor que obligue a cerrarlo. | R22b resolvió iam con un `Field` del contexto y brazos 500 para los campos que cada caso de uso no emite. R23 lo inventarió como ERR-2.13, junto con `resource`, y lo deja para P3. *(R26b)* Resuelto con un enum de campos y uno de recursos por caso de uso (D18), y hojas genéricas sobre ellos. La skill `error-handling` sigue diciendo que el campo es «un enum cerrado del contexto (`Field`)», lo contrario de D18: la propuesta 17 debería cambiar también ese texto. | sin reportar |
| 2026-11-30 | R23 | VER-1: ningún test de `tools/architecture` exige la forma de RS-3 (puertos que devuelven `BoxFuture`, con un único lifetime para `self`, los argumentos prestados y el future). Lo propuso el revisor de R23. | Hoy lo garantizan la revisión y el compilador, que también aceptaría lifetimes distintos. | sin reportar |
| 2026-11-30 | R26 | Plantilla del stack: copiar `edge/http` antes de que lo use un crate (R26 lo copia; los contextos lo adoptan en R30) deja `edge-http` en `[workspace.dependencies]` sin usos, y cargo avisa `unused workspace dependency`. Además, el `rustfmt.toml` del proyecto (`imports_granularity = "Crate"`) reformatea los imports de `problem.rs`, así que la copia no queda idéntica a la plantilla. La skill no dice qué hacer en ninguno de los dos casos. | `edge-http` se agrega a `[workspace.dependencies]` recién con su primer dependiente; el reformateo se anotó en el commit de la copia. | sin reportar |
| 2026-11-30 | P3 | VER-1: `err_4_core_does_not_write_to_output` solo revisa el núcleo, así que un `eprintln!` en la capa api (los `unexpected.rs` interinos) pasa, aunque ERR-4 pide que el árbol B se registre solo por el `FaultReporter`. Lo propuso el revisor de P3 (VER-1.10). | Hoy lo detecta la revisión; R30 borra los dos `eprintln!`. Si el harness agrega la regla antes de R30, la sincronización suma 2 entradas a la línea base (las dos de `unexpected.rs`), que R30 cierra. | sin reportar |
| 2026-12-01 | R26d | VER-1: ningún test de `tools/architecture` exige que la feature `testing` de un crate se active solo desde `[dev-dependencies]`, ni que cada `mod testing;` lleve `#[cfg(any(test, feature = "testing"))]`. Desde R26d el dominio de iam tiene métodos `pub` de prueba con `expect`; un `features = ["testing"]` en `[dependencies]` los llevaría a producción sin que nada falle. Lo propuso el revisor de R26d. | Hoy nadie activa la feature fuera de los tests (revisado con grep); lo vigila la revisión. Conviene antes de R28, cuando `iam-application` active la de `iam-domain`. *(R27)* El revisor de R27 lo volvió a pedir: R27 suma dos activadores (`communities-infrastructure` y `communities-api`, los dos en `[dev-dependencies]`, revisado a mano). | sin reportar |
| 2026-12-01 | R27 | Skill de adopción y README del stack («Migración incremental»): no dicen cómo partir un crate legacy en crates por capa con la regla de movimientos. Las rutas `crate::{capa}::…` cambian todas al mover, también las de una misma capa, y las macros `#[macro_export]` de las baterías nombran `$crate::application::testing::…`, que no admite una ruta relativa. Tampoco dicen que `[workspace] members = ["contexts/*"]` deja de servir a mitad de la migración, con un contexto partido y otro legacy. | R27 lo resolvió con dos commits previos en el lugar (imports de una misma capa con `super::…`; la macro con `$crate::testing::…` y un reexport temporal en el `lib.rs` viejo) y una verificación propia del movimiento (solo cambian líneas `use` que cruzan capas). R28 lo repite en iam (`slices/R28.md`). | sin reportar |
| 2026-12-01 | R27 | VER-1: ningún test de `tools/architecture` rechaza un extractor `Extension<AuthenticatedAccount>` fuera de `Option<…>` en un crate `*-api` (ERR-4.8: sin el middleware, responde 500 en lugar de 401). Se puede expresar con `syn`. Lo propuso el revisor de R27. | Hoy solo lo fija el test de endpoint de `create` (`responds_401_without_authenticated_account`); un handler nuevo, o los de iam en R28, pueden volver a `Extension<…>` sin que falle nada. Lo vigila la revisión. | sin reportar |
| 2026-11-30 | P3 | Plantilla del stack: en `v1.0.0-rc.4` ningún adaptador hace trabajo bloqueante (iam solo trae JWT), y ni la plantilla ni la guía muestran `spawn_blocking`, ni cómo corre la batería de un adaptador así (`run: block_on` no tiene runtime de tokio). | R28 lo resuelve sin referencia (RS-3.2): `tokio` en `iam-infrastructure` y la batería de Argon2 bajo un runtime real. | sin reportar |

### Propuestas para reportar

La descripción de cada fricción está en la tabla de arriba; aquí, lo que se le propone al harness. La numeración sigue la de P2: las nueve primeras y la de `unexpected()` sin `code` quedaron corregidas en craft-backend 1.0.0-rc.4 y están en `harness-adoption/archive.md`, con el texto anterior de esta lista.

10. **Borrar una exención de material (R20a).** Que la skill diga si el borrado que pide el test es del agente o del usuario, y que el hook lo aplique igual: si es del agente, que la skill lo diga; si no, que el hook lo bloquee como bloquea el agregado.
11. **El documento de seguimiento pasa el límite de lectura (S4, R20b).** Que la skill traiga de serie la estructura que este proyecto adoptó: un documento vivo con §5.3 como índice, un archivo por rebanada en `slices/<Rn>.md`, que la sesión lee junto al vivo y mueve a `archive/` al cerrar, y un archivo de lo cerrado. Como mínimo, que el comando diga qué secciones leer siempre (cabecera, §5.1, la rebanada, §5.6, §5.7) y cuáles solo si la rebanada las toca.
12. **"PR solo si el usuario lo pidió" contra el ritual del proyecto (S4).** Que la instrucción ceda ante las convenciones del proyecto, si las hay.
13. **`ARCH_REQUIRE_MATERIAL` fuera del paso de sincronización (S4).** Sumarlo a los pasos de `sincronizar`, después del llenado de la línea base.
14. **La comparación fuera de `tools/architecture` (S4).** Comparar también los crates de la plantilla que el proyecto copió (`kernel`, `edge/http`, `infrastructure/*`) y listar sus cambios entre versiones.
15. **Baterías y dobles sin test (R20b).** Un test de `tools/architecture` que exija que cada puerto de `ports/outbound` tenga su batería en `testing/contracts/`, que cada doble la invoque y que el doble de un puerto falible tenga `failing()`.
16. **Lints de `todo` y `dbg_macro` en la plantilla (R21b).** Que el `Cargo.toml` de la plantilla traiga `todo = "deny"` y `dbg_macro = "deny"`, y su `clippy.toml`, `allow-dbg-in-tests = true`; y que la guía diga que `todo!` queda en deny también en los tests, porque clippy no trae `allow-todo-in-tests`.
17. **Dos casos de uso que comparten hojas (R23).** Que la plantilla traiga un contexto con dos casos de uso que produzcan `Validation` y `Conflict`/`NotFound`, y que muestre la forma: un `Field` por contrato (o el subconjunto que emite cada caso de uso) y `resource` como enum cerrado. Sin ese ejemplo, el `fold` de cada caso de uso termina con brazos 500 para variantes que su caso de uso no produce (ERR-2.13).
18. **Forma de los puertos async (R23).** Un test `rs_3_ports_return_box_future_with_a_single_lifetime` que recorra los métodos de `application/ports/{inbound,outbound}` y exija `BoxFuture` y, si hay argumentos prestados, un único lifetime en `&'a self`, en cada `&'a T` y en `BoxFuture<'a, …>`, con las capacidades del kernel (`IdGenerator`, `Clock`, `FaultReporter`) exentas.
19. **La regla de salida también en la capa api (P3).** Que `err_4_core_does_not_write_to_output` cubra la capa api, con exención para los adaptadores de capacidades (`infrastructure/stderr`), para que el árbol B se registre solo por el `FaultReporter`.
20. **Un adaptador bloqueante en la plantilla (P3).** Un ejemplo con `spawn_blocking` (p. ej. un hasher) y la forma de correr su batería bajo un runtime real.
21. **La feature `testing` solo en pruebas (R26d).** Un test `tdd_2_testing_feature_only_in_dev_dependencies` que recorra los `Cargo.toml` y rechace `features = ["testing"]` fuera de `[dev-dependencies]`, y otro que exija `#[cfg(any(test, feature = "testing"))]` en cada `mod testing;`.
22. **Partir un crate legacy con la regla de movimientos (R27).** Que «Migración incremental» traiga la receta: antes de mover, los imports de una misma capa a `super::…` y las macros de batería a `$crate::testing::…` (la ruta del crate por capa), con un reexport temporal en el `lib.rs` legacy; en el commit que mueve, cada `mod.rs` de capa como `lib.rs` y solo cambios en líneas `use` que cruzan capas; y `members` con el contexto partido y el legacy a la vez. Mejor aún, un script que verifique ese commit (renombres y diff sin contar las sentencias `use`).
23. **La identidad opcional en el borde (R27).** Un test `err_4_authenticated_account_is_optional` que recorra los handlers de los crates `*-api` y rechace un parámetro `Extension<AuthenticatedAccount>` que no esté dentro de `Option<…>`.
