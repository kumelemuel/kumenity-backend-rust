# Roadmap de kumenity-backend

Estado de la infraestructura y del trabajo posterior a la adopción del harness.
**Cada PR de funcionalidad o de infraestructura actualiza este documento** en
el mismo PR: mueve lo que cierra a «Hecho», con su número de PR, y ajusta
«Pendiente» y «Decisiones abiertas».

Última revisión: 2026-12-22, con #93 (sobre #92).

Fuentes: `docs/harness-adoption.md` (la lista «se hace»), `docs/adr/`, los PRs
mergeados y el repo.

## Hecho

| Tema | Qué quedó | PR |
|---|---|---|
| Dockerización | `GET /health` (200, sin autenticación). `Dockerfile` multi-stage sobre `distroless/cc-debian13:nonroot`, con `HEALTHCHECK` que corre el binario mismo (`app healthcheck`). `docker-compose.yml` y `.dockerignore`. Un job `docker` en el CI construye la imagen sin publicarla y espera a que quede `healthy`. | #86 |
| Sincronización con ai-harness | `tools/architecture` es una copia fiel de **v1.6.1** (S7), que es el último tag de ai-harness. La línea base sigue vacía. Antes se sincronizó con v1.0.1 (S6, #84). | #87 |
| ADRs de persistencia | ADR 0001 (`iam`) y ADR 0002 (`communities`), escritos con `craft-backend:persistence-decision`. Los dos contextos van a **PostgreSQL**, en una instancia compartida y con una base y un usuario por contexto. Se descartó MongoDB y el caso de estudio políglota (lo vigila el disparador DR8 de 0002). | #88 |
| Unicidad en el almacén (PER-3, «se hace» #10) | `insert` responde `CommunityInsertion::{Inserted, SlugTaken}` y `AccountInsertion::{Inserted, EmailTaken, UsernameTaken}`. `save` solo actualiza, y si se le pasa otra clave única responde `Fault`. Los adaptadores en memoria comprueban y escriben bajo el mismo `Mutex`, así que son atómicos. Las baterías de contrato tienen casos de clave ocupada y de altas concurrentes en hilos reales (`concurrent_inserts_of_a_key_keep_one` y `concurrent_inserts_of_a_slug_keep_one`). | #89 |
| Selección del adaptador por configuración | `IAM_STORE` y `COMMUNITIES_STORE` (`memory` o `postgres`) son obligatorias y no tienen valor por defecto. Con `postgres`, cada una pide su `*_DATABASE_URL`. Una URL inválida detiene el arranque sin imprimir la contraseña. | #90 |
| Adaptadores PostgreSQL («se hace» #14) | `contexts/iam/infrastructure-postgres` y `contexts/communities/infrastructure-postgres`, con sqlx 0.8 y migraciones embebidas que aplica el servidor al arrancar. Las restricciones únicas se traducen por nombre a la respuesta de `insert`. Una fila corrupta es `Fault`. No hay claves foráneas entre contextos (PER-2). | #90 |
| PostgreSQL en compose y en el CI | El servicio `db` (`postgres:16-alpine`) usa `docker/postgres/init.sql`, que crea una base y un usuario por contexto y hace `REVOKE CONNECT … FROM PUBLIC`. En compose, `app` va fijo a `postgres`. El job `rust-containers` del CI levanta Postgres como servicio. | #90 |
| Baterías contra la base real | Las baterías de contrato y los tests de datos corruptos de cada `*-infrastructure-postgres` llevan `#[ignore]` y usan `TEST_DATABASE_URL`. `rust-containers` las corre con `--ignored` y falla si no corrió ninguna. | #90 |
| Código de verificación en los logs (solo para desarrollo) | `LOG_VERIFICATION_CODES=true` envuelve `VerificationCodeService` en un decorador que escribe cada código en stderr. Compose lo deja prendido. No reemplaza la entrega del código («se hace» #13). | #91 |
| Errores de Postgres sin datos de filas | En los dos `*-infrastructure-postgres`, todo error de sqlx pasa por `sql_fault::fault`: el `Fault` de un error de la base lleva solo el SQLSTATE, la restricción y la tabla, sin el `DETAIL` (la fila) ni el mensaje. Las migraciones también. Fuera de la base, solo una lista cerrada de errores sin filas (conexión, pool, esquema) se guarda entera. De los demás (decodificación, codificación, driver, variantes nuevas) queda solo el nombre. Lo fija `tests/fault_detail.rs` contra la base real: una violación de la clave primaria y una de `CHECK` (en `insert` y en `save`) no dejan el valor ni en el `Display` ni en el `Debug`. | #93 |
| «Se hace» #8 | `HashedPassword` y `CodeValidation` tienen un `Debug` a mano que imprime `<oculto>`, así que el `Debug` derivado de `Account` ya no muestra el hash ni el código pendiente. | #93 |
| «Se hace» #1, #9 | Contar caracteres en vez de bytes (HEX-7.16 a HEX-7.18). `Problem` guarda el `StatusCode` (ERR-1.9). | #83, #85 |
| Limpieza | Se borró `contexts/iam/Cargo.lock`, que seguía versionado. | #93 |

CI hoy: los jobs `rust` (fmt, clippy y tests), `rust-containers` (baterías
contra Postgres) y `docker` (imagen y `HEALTHCHECK`).

## Pendiente, en orden

### 1. Protección de `main`

- **Hacer obligatorio `rust-containers`** en el ruleset de `main`. Quedó
  pendiente desde #90. Mientras tanto, un PR que rompa la traducción de
  restricciones puede mergearse con ese job en rojo. Lo hace el usuario.
- **Verificar el ruleset.** El 2026-12-22, la API de GitHub
  (`repos/…/rulesets` y `rules/branches/main`) no devolvió ningún ruleset ni
  ninguna regla sobre `main`. Puede que falten permisos en el token o que la
  protección se haya perdido. Lo revisa el usuario en la configuración del
  repo.

### 2. Seguridad del detalle técnico (defensa en profundidad)

- **El `Debug` de `Fault` no imprime la causa.** Desde #93, los adaptadores
  Postgres ya no guardan el `sqlx::Error` en el `Fault`, así que el `DETAIL`
  de Postgres ya no llega. Pero `kernel/src/fault.rs` sigue imprimiendo el
  `Debug` de la fuente, y el `From` de `Fault` acepta cualquier error. Un `?`
  nuevo sobre un `sqlx::Error`, sin pasar por `sql_fault::fault`, vuelve a
  meter la fila, y ningún test lo ve si no fuerza esa violación. Viene del
  hallazgo 6 de la revisión de arquitectura de #90. Va en un PR propio del
  kernel. Tamaño S.
- **Que el `?` directo sobre sqlx sea imposible, no una disciplina** (revisor
  de #93). Hoy ningún test exige el `map_err(fault)` de `connect`, las
  migraciones, `find_*` ni `exists`, y tampoco que se descarte el mensaje de
  Postgres (las violaciones probadas no lo llevan con valores). Hay dos
  formas: funciones de `sql_fault` sobre el pool que ya devuelvan
  `Result<_, Fault>`, o un test de arquitectura que prohíba el `?` sobre sqlx
  en `*/infrastructure-postgres/src` y compare las dos copias de
  `sql_fault.rs`. Un test nuevo en `tools/architecture` rompe la copia fiel
  del harness, así que la segunda forma va primero como propuesta a
  ai-harness. Tamaño S.
- **El email en el `Debug` de `Account`.** «Se hace» #8 ocultó el hash y el
  código, pero el email es un dato personal (ERR-4). Tamaño XS.

### 3. Antes del primer despliegue con usuarios (D20)

En este orden, porque cada uno se apoya en el anterior:

1. **«Se hace» #13, entregar el código de verificación.** Un puerto de
   notificación y su adaptador. Hoy el código solo sale por stderr (#91).
   Tamaño M. Abre la decisión del proveedor (ver abajo).
2. **«Se hace» #12, limitar los intentos del código.** Un contador en
   `Account`, con concurrencia optimista en `save` (`version` en la fila, ADR
   0001). En el mismo punto se decide si el código se guarda con hash. Tamaño
   M.
3. **«Se hace» #11, cerrar la enumeración** por `/auth/identify` y
   `/auth/verify`. Pide una decisión de producto. Tamaño S.
4. **Publicar la imagen y el destino del despliegue.** Hoy el CI construye la
   imagen y no la publica. No hay registro ni entorno. Pide una decisión (ver
   abajo).
5. **Reevaluar los homoglifos en el username** (aceptado en la adopción, se
   reevalúa con D20).

### 4. Limpieza, en cualquier momento

| # «se hace» | Trabajo | Tamaño |
|---|---|---|
| 2 | Corregir el motivo de la exención de `err_1_…`: debe decir «(ERR-3.4, ERR-3.5)». Lo hace el usuario, a mano. | XS |
| 3 | Un test que exija que `catch_panics` vaya por dentro de `TraceLayer` (TDD-1.10). | S |
| 4 | Que `truncated_hash_is_a_fault` no dependa del largo del hash de Argon2 (TDD-2.12). | XS |
| 5 | Renombrar la hoja `InvalidVerification` a `WrongVerificationCode`. | XS |
| 6 | Renombrar el paquete `app` a `server`. | XS |
| 7 | Las features de `tokio` en `iam-infrastructure`, `communities-api` y `apps/server` (hoy `full`). | S |

### 5. Siguiente funcionalidad del dominio

- **`Membership`** en `communities`, con su propia tabla según ADR 0002. Al
  diseñarlo se resuelve la tensión T2 (el contador de miembros contra la
  contención).
- **Sesiones o tokens de refresco** en `iam`, en la misma base según ADR 0001
  (tensión T1).

### Sincronizaciones con ai-harness

Se hacen cuando aparece un tag nuevo, con
`/craft-backend:adoption sincronizar <tag>` (ver `CLAUDE.md`). El último tag
es v1.6.1 y ya está adoptado. `main` de ai-harness tiene commits posteriores
(#73: la base de prueba como servicio), pero ningún tag los incluye todavía.

## Decisiones abiertas

| Decisión | Dónde nace | Quién decide |
|---|---|---|
| Cómo se cierra la enumeración de cuentas («se hace» #11) | P1 | Producto (el usuario) |
| Proveedor de correo para entregar el código («se hace» #13) | P1 | El usuario |
| Si el código de verificación se guarda con hash | ADR 0001, Consecuencias | Con «se hace» #12 |
| Qué hace `save` cuando choca la `version`: reintenta o responde conflicto | ADR 0001, Decisión | Con «se hace» #12 |
| Registro de imágenes y destino del despliegue | Este roadmap | El usuario |
| El contador de miembros: en el agregado, consultado o garantizado por la base | ADR 0002, T2 | Al diseñar `Membership` |
| Dónde vive el contrato de los eventos entre contextos | ADR 0002, PER-2 | Con el primer flujo entre contextos |
| Retomar el caso de estudio políglota | ADR 0002, DR8 | El usuario |
| Normalizar los confusables del username (UTS #39) | Adopción, aceptado | Con D20 |
