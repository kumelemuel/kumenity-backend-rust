# Roadmap de kumenity-backend

Estado de la infraestructura y del trabajo posterior a la adopción del harness.
**Cada PR de funcionalidad o de infraestructura actualiza este documento** en
el mismo PR: mueve lo que cierra a «Hecho», con su número de PR, y ajusta
«Pendiente» y «Decisiones abiertas».

Última revisión: 2026-12-22, con las decisiones D23 a D28 (después de #93).

Fuentes: `docs/harness-adoption.md` (la lista «se hace»), `docs/adr/`, los PRs
mergeados y el repo. Las decisiones siguen la numeración del registro de la
adopción (D1 a D22, en `docs/harness-adoption/archive.md`). Las que se toman
después de la adopción van en «Decisiones cerradas», en este documento.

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

Cinco trabajos, en este orden. Cada uno va en su propio PR (o en varios, si
pasa de M). Tamaños como en la adopción: XS (<50 líneas), S (<200), M (<500)
y L (>500).

| Orden | Trabajo | Decisiones | «Se hace» | Tamaño | Contrato HTTP |
|---|---|---|---|---|---|
| 1 | Concurrencia optimista en `save` | D26 | parte de #12 | M | No cambia |
| 2 | Entrega del código y reenvío | D23 | #13 | L (dos PRs de M) | **Agrega** el endpoint de reenvío |
| 3 | Código con HMAC, vencimiento e intentos | D24, D25 | #12 | M | No cambia si se conserva la respuesta de hoy (ver abajo) |
| 4 | Límite de frecuencia | D27 | #11 | M | **Agrega** el 429 a tres endpoints existentes |
| 5 | Publicación de la imagen en GHCR | D28 | — | S | No cambia |

#### 1. Concurrencia optimista en `save` (D26). Tamaño M

- Columna `version` en `accounts` y en `communities`, con su migración.
  `save` hace `UPDATE … WHERE id = $1 AND version = $2` y responde un
  resultado esperado, `Saved` o `Stale`, como `insert` responde
  `AccountInsertion` y `CommunityInsertion`. El agregado lleva la versión con
  la que se cargó.
- En los dos contextos: los puertos, el doble, el adaptador en memoria y el de
  Postgres. Cada batería de contrato suma un caso concurrente: dos `save`
  sobre la misma versión, en hilos reales, dejan uno `Saved` y otro `Stale`.
- Ante `Stale`, el handler recarga el agregado y reaplica el caso de uso, y
  reintenta hasta 3 veces. Si sigue chocando, es un `Fault`. Hoy el único
  handler que llama a `save` es `verify_account` (iam). En communities ningún
  caso de uso actualiza todavía, así que ahí el trabajo llega hasta el puerto
  y las baterías.
- Va primero porque el contador de intentos (trabajo 3) y el reenvío
  (trabajo 2) actualizan `Account` y la necesitan.
- **Contrato HTTP: no cambia.** El `Fault` después de 3 choques es el 500 que
  ya existe.

#### 2. Entrega del código de verificación (D23, «se hace» #13). Tamaño L

Conviene partirlo en dos PRs de tamaño M:

- **2a. Puerto y adaptador.** Un puerto de salida en iam (por ejemplo
  `VerificationCodeDelivery`) y un adaptador SMTP genérico con `lettre`. El
  servidor SMTP se configura por variables de entorno. Mailpit se suma al
  `docker-compose.yml` para desarrollo. El alta envía el código por el
  puerto.
- **2b. Reenviar el código.** Un caso de uso nuevo, con su endpoint, que
  genera un código nuevo, lo guarda (con `save`, trabajo 1) y lo envía. Tiene
  su propio límite de frecuencia. Al terminar se retira
  `LOG_VERIFICATION_CODES` (#91): su decorador, la variable de
  `.env.example` y la de compose. En desarrollo, el código se lee en Mailpit.
- **Contrato HTTP: agrega, no modifica.** El endpoint de reenvío es nuevo,
  con su 429 cuando se pasa del límite. Hay que fijar en 2b el `code` del 429
  de reenvío, que el trabajo 4 reutiliza o distingue.
- **A cuidar para que `register` no cambie:** si falla el envío, el alta
  tiene que seguir respondiendo como hoy (la cuenta ya está guardada, y el
  usuario puede pedir un reenvío). Si el alta respondiera 500 por un fallo
  de SMTP, el trabajo modificaría un endpoint existente.

#### 3. Código con HMAC, vencimiento e intentos (D24, D25, «se hace» #12). Tamaño M

- El código se guarda como HMAC-SHA256 con una clave propia en una variable
  de entorno, distinta de `JWT_SECRET` y obligatoria. Vence a los 30 minutos
  (pide un reloj inyectado para probarlo).
- Un contador de intentos fallidos en `Account`. El quinto intento fallido
  invalida el código, y hay que pedir otro (trabajo 2). Guardar el contador
  es lo que pide la concurrencia optimista del trabajo 1.
- Migración: las columnas del código pasan a guardar el HMAC, el vencimiento
  y el contador. Los códigos pendientes que ya estén guardados en claro se
  invalidan (sin usuarios reales, alcanza con eso).
- **Contrato HTTP: hay que decidirlo (señalado).** Hoy un código incorrecto
  responde 400 `IAM_ACCOUNT_INVALID_VERIFICATION`. Si el código vencido o
  agotado responde lo mismo, `/auth/verify` no cambia. Si responde un `code`
  propio (para que el cliente ofrezca «pedir otro código»), **modifica un
  endpoint existente**: un `code` nuevo en una respuesta que hoy tiene uno
  solo. Queda en «Decisiones abiertas».

#### 4. Límite de frecuencia (D27). Tamaño M

- En `identify`, `register` y `authenticate`, por IP y por identificador. Al
  superarlo, 429 Problem con su propio `code`.
- La IP detrás de un proxy (qué cabecera se cree y desde qué saltos) queda
  configurable. Se completa cuando se elija el destino del despliegue.
- Es la mitigación de la enumeración aceptada en D27. Cierra «se hace» #11
  como aceptado, con esa mitigación.
- **Contrato HTTP: agrega, no modifica.** El 429 es una respuesta nueva en
  tres endpoints existentes. Sus respuestas de hoy no cambian. Los clientes
  tienen que conocerla.
- **Señalado:** `/auth/verify` no está en la lista, aunque D27 lo nombra como
  vía de enumeración («se hace» #11) y sus intentos por cuenta ya quedan
  limitados por D25. Queda en «Decisiones abiertas» si también lleva límite
  por IP.

#### 5. Publicación de la imagen en GHCR (D28). Tamaño S

- Un job de Actions publica la imagen en GitHub Container Registry con el
  `GITHUB_TOKEN` del workflow (`packages: write`), después de que pase el job
  `docker`. Las etiquetas (SHA, `latest`, versiones) se fijan en ese PR.
- No cubre el destino del despliegue, que sigue abierto.
- **Contrato HTTP: no cambia.**

#### Después de los cinco

- **Reevaluar los homoglifos en el username** (aceptado en la adopción, se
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

## Decisiones cerradas

Tomadas el 2026-12-22, después de la adopción. Siguen la numeración de D1 a
D22.

- **D23. Entrega del código de verificación («se hace» #13).** Un puerto en
  iam (por ejemplo `VerificationCodeDelivery`) con un adaptador SMTP genérico
  (`lettre`). Mailpit en el `docker-compose.yml` para desarrollo. El
  proveedor de producción se elige por configuración cuando se defina el
  destino del despliegue. Hay un caso de uso «reenviar código» con límite de
  frecuencia. Trabajo 2.
- **D24. El código se guarda con HMAC-SHA256.** Con una clave propia en una
  variable de entorno, distinta de `JWT_SECRET`. Vence a los 30 minutos.
  Cierra la decisión de ADR 0001 sobre si el código se guarda con hash.
  Trabajo 3.
- **D25. 5 intentos fallidos por código.** Al llegar al límite, el código se
  invalida y hay que pedir otro. Trabajo 3.
- **D26. Concurrencia optimista en `save`.** `save` usa la versión del
  agregado y devuelve un resultado esperado, `Saved` o `Stale`. Ante `Stale`,
  el handler recarga y reaplica el caso de uso hasta 3 veces. Si sigue
  chocando, es un `Fault`. Cierra la decisión de ADR 0001 sobre qué hace
  `save` cuando choca la `version`. Trabajo 1.
- **D27. La enumeración de cuentas se acepta por diseño («se hace» #11).** El
  login en dos pasos con `identify` revela si un identificador está
  registrado en la app, no a qué comunidades pertenece. Se mitiga con límite
  de frecuencia, sin cambios de contrato en `register`, `verify` ni
  `identify` (sus respuestas de hoy se mantienen; el 429 se agrega). El
  señuelo de `authenticate` (D6) se mantiene. **Disparadores de
  reevaluación:** que estar registrado pase a ser un dato sensible, o que se
  detecte abuso de `identify`. Trabajo 4.
- **D28. La imagen se publica en GHCR.** Desde Actions, con el
  `GITHUB_TOKEN` del workflow. Cierra la mitad «registro» de la decisión
  sobre imágenes y despliegue; el destino sigue abierto. Trabajo 5.

## Decisiones abiertas

Faltan por cerrar las siguientes. Las primeras cinco vienen de antes; las
tres últimas salieron al ordenar los trabajos de D23 a D28.

| Decisión | Dónde nace | Quién decide |
|---|---|---|
| Destino del despliegue. De él cuelgan el proveedor de correo de producción (D23) y cómo se obtiene la IP detrás de un proxy (trabajo 4) | Este roadmap | El usuario |
| El contador de miembros: en el agregado, consultado o garantizado por la base | ADR 0002, T2 | Al diseñar `Membership` |
| Dónde vive el contrato de los eventos entre contextos | ADR 0002, PER-2 | Con el primer flujo entre contextos |
| Retomar el caso de estudio políglota | ADR 0002, DR8 | El usuario |
| Normalizar los confusables del username (UTS #39) | Adopción, aceptado | Con D20 |
| Qué responde `/auth/verify` con un código vencido o agotado: el 400 de hoy o un `code` propio (este último modifica un endpoint existente) | Trabajo 3 | El usuario, antes del trabajo 3 |
| Si `/auth/verify` también lleva límite de frecuencia por IP | Trabajo 4, D27 | El usuario, antes del trabajo 4 |
| Los umbrales de los límites (reenvío, `identify`, `register`, `authenticate`) y dónde se guardan los contadores (en memoria por instancia o compartidos) | Trabajos 2 y 4 | Con cada trabajo; lo compartido, con el destino del despliegue |
