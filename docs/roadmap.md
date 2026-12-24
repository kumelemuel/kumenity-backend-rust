# Roadmap de kumenity-backend

Estado de la infraestructura y del trabajo posterior a la adopción del harness.
**Cada PR de funcionalidad o de infraestructura actualiza este documento** en
el mismo PR: mueve lo que cierra a «Hecho», con su número de PR, y ajusta
«Pendiente» y «Decisiones abiertas».

Última revisión: 2026-12-23, con el trabajo 5 (publicación de la imagen en GHCR, #102) hecho.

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
| Código de verificación en los logs (solo para desarrollo) | `LOG_VERIFICATION_CODES=true` envolvía `VerificationCodeService` en un decorador que escribía cada código en stderr. **Retirado en 2b (#99)**: la variable, su lectura, el decorador y su documentación. En desarrollo, el código se lee en Mailpit. | #91 |
| Errores de Postgres sin datos de filas | En los dos `*-infrastructure-postgres`, todo error de sqlx pasa por `sql_fault::fault`: el `Fault` de un error de la base lleva solo el SQLSTATE, la restricción y la tabla, sin el `DETAIL` (la fila) ni el mensaje. Las migraciones también. Fuera de la base, solo una lista cerrada de errores sin filas (conexión, pool, esquema) se guarda entera. De los demás (decodificación, codificación, driver, variantes nuevas) queda solo el nombre. Lo fija `tests/fault_detail.rs` contra la base real: una violación de la clave primaria y una de `CHECK` (en `insert` y en `save`) no dejan el valor ni en el `Display` ni en el `Debug`. | #93 |
| «Se hace» #8 | `HashedPassword` y `CodeValidation` tienen un `Debug` a mano que imprime `<oculto>`, así que el `Debug` derivado de `Account` ya no muestra el hash ni el código pendiente. | #93 |
| «Se hace» #1, #9 | Contar caracteres en vez de bytes (HEX-7.16 a HEX-7.18). `Problem` guarda el `StatusCode` (ERR-1.9). | #83, #85 |
| Limpieza | Se borró `contexts/iam/Cargo.lock`, que seguía versionado. | #93 |
| Concurrencia optimista en `save` (D26, trabajo 1 de «Antes del primer despliegue») | `Account` y `Community` llevan la versión con la que se cargaron (alta en 0; `restore` recibe la guardada). `save` responde `AccountSave` y `CommunitySave::{Saved, Stale}`: actualiza solo si la versión sigue siendo la guardada y la sube en 1. Un id desconocido es `Fault` (`save` solo actualiza). En memoria y en los Fake, comparar y escribir bajo el mismo `Mutex`; en Postgres, un solo `UPDATE … WHERE id AND version` y, sin filas afectadas, una lectura que distingue el id desconocido y la clave cambiada (`Fault`) de otra versión (`Stale`). Migración con la columna `version` (`BIGINT`, 0 por defecto, `CHECK >= 0`) en `accounts` y `communities`. Las baterías de los dos contextos suman cuatro casos, entre ellos `concurrent_saves_of_a_version_keep_one` (8 hilos reales por ronda). `verify_account` recarga la cuenta y reaplica el caso de uso ante `Stale`, hasta 3 intentos; después, `Fault` (el 500 que ya existía: el contrato HTTP no cambia). Los Fake ganan `stale_saves(n)` y, en iam, `overtaken_on_save_by(cuenta)`. | #97 |
| Entrega del código de verificación (D23, trabajo 2a; parte de «se hace» #13) | Puerto `VerificationCodeDeliveryGateway` en iam (`Gateway` porque `hex_5_outbound_ports_are_named_by_role` no admite `VerificationCodeDelivery` a secas), con `SpyVerificationCodeDeliveryAdapter` y su batería. Crate `iam-infrastructure-smtp` con `lettre` 0.11 (tokio y rustls): `SmtpVerificationCodeDeliveryAdapter`, y de un error de SMTP queda solo la clase y el código de respuesta, nunca el texto (ni el código de verificación ni la contraseña SMTP, fijado por `tests/fault_detail.rs`). `SMTP_HOST`, `SMTP_PORT`, `SMTP_FROM` y `SMTP_TLS` (`none`, `starttls`, `tls`) son obligatorias; `SMTP_USERNAME` y `SMTP_PASSWORD`, juntas o ninguna. `register` entrega el código después de un `insert` `Inserted`; si la entrega falla, responde igual y el `Fault` se reporta con el `FaultReporter` (D32, desviación aceptada de ERR-4: ver «Aceptado» en `docs/harness-adoption.md`). Mailpit en compose (`axllent/mailpit:v1.35.1`, interfaz en `MAILPIT_UI_PORT`) y como servicio de `rust-containers`, que corre las pruebas del adaptador contra Mailpit real (`TEST_SMTP_URL`, `TEST_MAILPIT_API_URL`). `LOG_VERIFICATION_CODES` se retiró en 2b (#99). | #98 |
| Reenvío del código (D23, trabajo 2b; cierra «se hace» #13) | `POST /auth/verification-code/resend` con `{ "email" }`. Caso de uso `ResendVerificationCode`: `Account::renew_code` reemplaza el código pendiente (el anterior deja de confirmar), se guarda con `save` y el mismo reintento ante `Stale` que `verify_account` (D26, 3 intentos) y, solo si se guardó, se entrega. 202 sin cuerpo. Cuenta inexistente o email malformado: 404 `IAM_ACCOUNT_NOT_FOUND` (D27, como verify). Cuenta ya verificada: 409 `IAM_ACCOUNT_ALREADY_VERIFIED`. Una entrega que falla es un `Fault` devuelto, el 500 de `unexpected`: a diferencia del alta (D32), aquí la entrega es el propósito y el cliente reintenta. Doble nuevo `FakeVerificationCodeAdapter` (una secuencia de códigos) para el flujo HTTP. | #99 |
| Límites de frecuencia (D31), reutilizables en el trabajo 4 | En `edge-http`: el trait `RateLimiter` (`attempt(key, limit)` consulta y registra en un paso; asíncrono y con `Fault`, para que quepa un almacén compartido), `RateLimit` (máximo por ventana), `RateDecision::{Allowed, Limited { retry_after }}` e `InMemoryRateLimiterAdapter`: ventana fija que empieza con el primer intento de la clave, sobre `kernel::Clock`. Un intento limitado no se registra. Un barrido periódico (como mucho uno por segundo del reloj) descarta las ventanas vencidas, y el mapa tiene un tope de claves, `RATE_LIMIT_MAX_ENTRIES` (100000 por defecto). Al llegar al tope, una clave nueva falla cerrado: un `Fault`, el mismo 500 de `unexpected` que si el limitador falla; las claves que ya están siguen respondiendo. La batería `rate_limiter_contract!` (feature `testing` de `edge-http`) la pasan el adaptador y `FakeRateLimiterAdapter`, con `failing()`; si el limitador falla, el endpoint responde el 500 de `unexpected` y no atiende sin límite. Vivir en `edge-http` es una desviación de RS-1 que aceptó el usuario (`docs/harness-adoption.md`, «Aceptado»). `kernel::Clock` e `infrastructure/system` (`SystemClockAdapter`) son copias de la plantilla. `Problem::too_many_requests` lleva `Retry-After` en segundos redondeados hacia arriba (mínimo 1). La IP sale de `ConnectInfo`: `app::serve`, que usa `main`, sirve con `into_make_service_with_connect_info`, y lo fija `apps/server/tests/serve_api.rs` sobre un socket real por el extractor `ConnectionAddress`, en `Option`: sin ella, `unexpected`. `ClientIpSource` lee `X-Forwarded-For` solo con `RATE_LIMIT_TRUSTED_PROXY_HOPS` > 0 (0 por defecto): toma la entrada a esa distancia desde la derecha y, si no está, usa la de la conexión. `ip_key` agrupa una IPv6 por su /64. En el reenvío se aplican en `iam-api`, antes del caso de uso: por IP, después por cuenta por minuto y por hora. Un intento que pasa un límite y choca con el siguiente cuenta en el primero. Por cuenta, la clave es el email en minúsculas y sin espacios, como lo guarda el alta (desde #101, su digest). 429 Problem con `code` `IAM_RATE_LIMITED`. Umbrales por variable de entorno, opcionales, con los valores de D31: `RATE_LIMIT_RESEND_PER_IP_PER_HOUR` (10), `RATE_LIMIT_RESEND_PER_ACCOUNT_PER_MINUTE` (1) y `RATE_LIMIT_RESEND_PER_ACCOUNT_PER_HOUR` (5). Un 0, o algo que no es un número, detiene el arranque. | #99 |

| Código con HMAC, vencimiento e intentos (D24, D25, D29, trabajo 3; cierra «se hace» #12) | El código ya no se guarda: `Account` guarda un `PendingCode` con el digest (`CodeDigest`, 32 bytes opacos, `PartialEq` en tiempo constante escrito con std, `Debug` oculto), el momento de emisión y los intentos fallidos. `Account::confirm(digest, now)` decide: vencido (más de 30 minutos, `CODE_LIFETIME`) o agotado, `CodeExpired` aunque sea el código correcto; incorrecto, suma un intento y responde `Confirmation::WrongCode`, o `Exhausted` si llegó a 5 (`MAX_FAILED_ATTEMPTS`); correcto y vigente, `Confirmed`. `create` y `renew_code` reciben el digest y `now`, con los intentos en 0 (el reenvío trae 5 intentos y 30 minutos nuevos). Puerto `VerificationCodeHashingService`, con su batería, el doble `SpyVerificationCodeHashingAdapter` y `HmacVerificationCodeHashingAdapter` (`hmac` y `sha2`, HMAC-SHA256 de un prefijo de dominio, el largo del id de la cuenta en 8 bytes, el id y el código, fijado con un vector calculado con `openssl`: el mismo código en dos cuentas da digests distintos). `IssueVerificationCodeWorkflow` (genera, hashea y sella con el `Clock` del kernel) lo comparten el alta y el reenvío. `VerifyAccountHandler` guarda también el intento fallido antes de responder, con el reintento ante `Stale` de D26: un intento no se pierde ni se cuenta dos veces. `VERIFICATION_CODE_KEY` es obligatoria, de 32 bytes o más y distinta de `JWT_SECRET`; sin ella, el servidor no arranca. `IamAdapters` suma `code_hasher` y `clock`, y el limitador de frecuencia usa ese mismo reloj. Migración `hash_verification_code`: `verification_code` pasa a `code_digest` (`BYTEA`, 32 bytes), `code_issued_at` (`TIMESTAMPTZ`) y `code_failed_attempts` (`SMALLINT`, 0 a 5). Los códigos que ya estaban guardados en claro quedan vencidos y agotados, y hace falta pedir un reenvío. Sin usuarios reales, vaciar las bases de desarrollo también sirve. **Contrato HTTP de `/auth/verify` (D29, deliberado):** el quinto intento fallido, y un código vencido o agotado aunque sea el correcto, responden 400 `IAM_VERIFICATION_CODE_EXPIRED`. Los intentos 1 a 4 siguen respondiendo 400 `IAM_ACCOUNT_INVALID_VERIFICATION`, y la cuenta ya verificada, 409. | #100 |
| Límites de frecuencia en cuatro endpoints (D27, D30, D31, trabajo 4; cierra «se hace» #11 como aceptado) | Por IP en `identify` (20 por minuto), `register` (5 por hora), `authenticate` (10 por minuto) y `verify` (20 por minuto), y por identificador más IP en `authenticate` (5 por minuto: el mismo username desde otra IP tiene su propio contador; ver D31). Al superarlos, 429 `IAM_RATE_LIMITED` con `Retry-After`, como el reenvío. Cada ruta tiene su propio contador por IP (`iam:{ruta}:ip:…`), y lo fija un test. Se aplican en `iam-api`, antes del caso de uso, con `RateLimiting::refuse` (`contexts/iam/api/src/rate_limits.rs`), que también usa el reenvío, sin cambiar su comportamiento: primero la IP y después las demás claves, en orden. Un intento limitado por IP no cuenta para el identificador. Las claves que siguen a la de la IP la reciben (`iam:authenticate:identifier:{ip}:{digest}`). **Clave del identificador:** `Username::lookup_key` en el dominio (la `key()` del username, o, si no es un username válido, el texto recortado y en minúsculas), expuesta por `AuthenticateAccountCommand::lookup_key` porque `iam-api` no ve el dominio. Así, otras mayúsculas o espacios alrededor del mismo username comparten el límite desde una IP, y lo fija un test HTTP. Otro test fija que agotarlo desde una IP no bloquea la cuenta desde otra. **Claves acotadas:** la parte de la clave que viene del texto del cliente (ese identificador y el email del reenvío) es un digest de 64 bits (`text_key`, `DefaultHasher` de std), así que un texto de 2 MB ocupa lo mismo que uno corto. Lo señaló el revisor de arquitectura. Umbrales opcionales, con los valores de D31: `RATE_LIMIT_IDENTIFY_PER_IP_PER_MINUTE`, `RATE_LIMIT_REGISTER_PER_IP_PER_HOUR`, `RATE_LIMIT_AUTHENTICATE_PER_IP_PER_MINUTE`, `RATE_LIMIT_AUTHENTICATE_PER_IDENTIFIER_PER_MINUTE` y `RATE_LIMIT_VERIFY_PER_IP_PER_MINUTE`. Un 0, o algo que no es un número, detiene el arranque. `ConnectionAddress` lee la dirección por el extractor `ConnectInfo` de axum, que también toma la de un `MockConnectInfo`. Sin ninguna de las dos, el endpoint sigue respondiendo 500 (falla cerrado). `build_app_with` recibe el `RateLimitConfig`. El helper de `apps/server/tests/common` aplica `MockConnectInfo` y umbrales altos en los cuatro endpoints (el reenvío queda con D31), y `app_with_d31_limits()` tiene los de D31, sobre un reloj fijo. Ningún test existente de `apps/server/tests/` cambió. **Contrato HTTP: agrega** el 429 a los cuatro endpoints, y sus respuestas de hoy no cambian. | #101 |
| Publicación de la imagen en GHCR (D28, trabajo 5) | `.github/workflows/publish.yml` (reutilizable, `workflow_call`) publica `ghcr.io/kumelemuel/kumenity-backend-rust`. Lo llama el job `publish` de `ci.yml`, con `needs: [rust, rust-containers, docker]` y un `if` que exige un push a `main` o de un tag `v*`: en un PR queda omitido, como muestra el PR de prueba (la evidencia está en la descripción de #102). El CI corre también en los tags `v*`. Solo usa el `GITHUB_TOKEN`, con `packages: write` únicamente en ese job, sin credenciales nuevas. **Etiquetas:** en `main`, el SHA completo del commit y `main`; en un tag, el SHA y el nombre del tag tal cual (`v1.2.0`). Un tag que apunta a un commit fuera de `main`, o cuyo nombre no es una etiqueta de imagen válida, hace fallar el job sin publicar. No hay `latest`. Solo `linux/amd64` (arm64 queda diferido). La procedencia (`provenance: mode=max`) y el SBOM (`sbom: true`) los genera BuildKit y van adjuntos a la imagen como atestaciones, sin acciones externas. Etiquetas OCI `source`, `revision`, `version`, `created` y `title`. | #102 |

CI hoy: los jobs `rust` (fmt, clippy y tests), `rust-containers` (baterías
contra Postgres y pruebas del adaptador SMTP contra Mailpit) y `docker`
(imagen y `HEALTHCHECK`), y `publish`, que solo corre en `main` y en los tags `v*`
(publicación en GHCR, `publish.yml`).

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

Seis trabajos. El 1 (#97), el 2 (2a en #98, 2b en #99), el 3 (#100) y el 4
(#101) y el 5 (#102) ya están hechos, en «Hecho». Queda el 6, que no depende de los otros y
va en cualquier momento antes del despliegue. Cada uno va en su propio PR (o en
varios, si pasa de M). Tamaños como en la adopción: XS (<50 líneas), S (<200), M (<500)
y L (>500).

| Orden | Trabajo | Decisiones | «Se hace» | Tamaño | Contrato HTTP |
|---|---|---|---|---|---|
| 1 | ~~Concurrencia optimista en `save`~~ **Hecho (#97)** | D26 | parte de #12 | M | No cambia |
| 2 | ~~Entrega del código y reenvío~~ **Hecho (2a #98, 2b #99)** | D23, D31 | #13 | L (dos PRs de M) | **Agregó** el endpoint de reenvío (2b) |
| 3 | ~~Código con HMAC, vencimiento e intentos~~ **Hecho (#100)** | D24, D25, D29 | #12 | M | **Modificó** `/auth/verify` (D29, deliberado) |
| 4 | ~~Límite de frecuencia~~ **Hecho (#101)** | D27, D30, D31 | #11 | M | **Agregó** el 429 a cuatro endpoints existentes |
| 5 | ~~Publicación de la imagen en GHCR~~ **Hecho (#102)** | D28 | — | S | No cambia |
| 6 | Usernames con caracteres latinos explícitos y clave plegada solo con std | D33 | — | S | **Modifica** `register`, `identify` y `authenticate` (D33, deliberado; ver abajo) |

#### 1. Concurrencia optimista en `save` (D26). Hecho en #97

Lo que quedó está en «Hecho». Los trabajos 2 y 3 ya pueden guardar `Account`
con `save`: un caso de uso nuevo que lo haga maneja `Stale` como
`verify_account` (recarga y reaplica, hasta 3 intentos) y suma sus tests con
`FakeAccountAdapter::stale_saves`.

#### 2. Entrega del código de verificación (D23, «se hace» #13). Hecho en #98 y #99

Lo que quedó está en «Hecho»: 2a (puerto, adaptador SMTP y Mailpit, #98) y
2b (reenvío con sus límites, y retiro de `LOG_VERIFICATION_CODES`, #99).
Para los trabajos siguientes:

- **El trabajo 3** (#100) cambió qué guarda `renew_code`: el digest nuevo,
  emitido ahora y con los intentos en 0. Lo fijan
  `renewing_resets_the_failed_attempts` y `renewing_restarts_the_expiry` en
  el dominio, y `resets_the_failed_attempts_and_the_expiry` en el handler.
- **El trabajo 4** (#101) reutilizó los límites de 2b.

#### 3. Código con HMAC, vencimiento e intentos (D24, D25, D29, «se hace» #12). Hecho en #100

Lo que quedó está en «Hecho». Para los trabajos siguientes:

- **El trabajo 4** (#101) sumó el límite por IP a `verify` (D30). Por cuenta
  rigen los 5 intentos por código (D25).
- **`VERIFICATION_CODE_KEY` en el despliegue.** Es obligatoria, como
  `JWT_SECRET`. Cambiarla invalida los códigos pendientes: hay que pedir un
  reenvío.
- **La migración de los códigos en claro se probó a mano, no con un test.**
  Contra Postgres 16: una cuenta `registered` con `verification_code` quedó
  con 32 bytes en ceros, emitida en 1970 y con 5 intentos, y una activa quedó
  sin columnas de código. No hay usuarios reales, así que no se agregó un
  test que aplique las migraciones por partes.

#### 4. Límite de frecuencia (D27, D30, D31, «se hace» #11). Hecho en #101

Lo que quedó está en «Hecho». Para los trabajos siguientes:

- **El trabajo 6 (D33)** cambia `Username::key()`, y la clave del límite por
  identificador de `authenticate` la sigue sola, porque `Username::lookup_key`
  usa `key()`. Así, las formas descompuestas del mismo username compartirán
  el límite. Ese PR suma el test HTTP: «Ana» con la «a» acentuada compuesta y
  descompuesta agotan el mismo límite. Un identificador que no es un username
  válido sigue contando por su texto recortado y en minúsculas, sin componer.
- **La clave por cuenta del reenvío** sigue normalizando el email en
  `iam-api` (desviación aceptada en #99). Ahora guarda su digest.
- **El límite por identificador cuenta por identificador más IP** (decisión
  del usuario en #101, en D31). Con la clave global, un tercero podía gastar
  los 5 intentos de un username y dejar a esa persona sin entrar. Con su
  disparador, la salida prevista es un contador global que cuente solo
  fallos, con un umbral alto.
- `RATE_LIMIT_TRUSTED_PROXY_HOPS` se fija cuando se elija el destino del
  despliegue.

#### 5. Publicación de la imagen en GHCR (D28). Hecho en #102

Lo que quedó está en «Hecho». Para lo que sigue:

- **Visibilidad del paquete.** El primer push crea el paquete en GHCR, y GitHub
  lo deja privado aunque el repo sea público. Si la imagen se quiere pública,
  lo cambia el usuario en la configuración del paquete. El enlace al repo lo
  da la etiqueta `org.opencontainers.image.source`.
- **arm64** se decide con el destino del despliegue (ver «Decisiones
  diferidas»).
- **El camino de los tags `v*` no se probó todavía**: corre la primera vez que
  se cree uno.
- No cubre el destino del despliegue, que sigue diferido.
- **Contrato HTTP: no cambia.**

#### 6. Usernames con caracteres latinos explícitos y clave plegada solo con std (D33). Tamaño S

- **Conjunto permitido explícito, por rangos de Unicode.** No se usa la
  propiedad de alfabeto latino (`Script=Latin`), que incluye las formas de
  ancho completo, las ligaduras y otras letras que no se quieren.

  | Qué | Rango |
  |---|---|
  | Letras latinas básicas | U+0041–U+005A (`A`–`Z`), U+0061–U+007A (`a`–`z`) |
  | Letras con tildes y eñes | U+00C0–U+00FF (Latin-1 Supplement), sin U+00D7 (`×`) ni U+00F7 (`÷`) |
  | Dígitos | U+0030–U+0039 (`0`–`9`) |
  | Separadores | U+002E (`.`), U+005F (`_`), U+002D (`-`) |

  Quedan fuera, entre otras, las formas de ancho completo («Ａｎａ»,
  U+FF21–U+FF5A), las ligaduras («ﬁ», U+FB01; «ĳ», U+0133), los superíndices
  («²», «ª», «º», que están en Latin-1 pero fuera de U+00C0–U+00FF), los
  dígitos de otros sistemas, cualquier otro alfabeto, los símbolos y los
  emojis.
- **Sin dependencias.** La clave se calcula en el dominio, y
  `hex_2_core_depends_only_on_std_and_the_kernel` (`tools/architecture`) solo
  admite std y el kernel. Con el conjunto explícito alcanza con std.
  `Username::new` y `key()` siguen estos pasos, después del `trim` de hoy:
  1. **Componer** las formas descompuestas de Latin-1 con una tabla: una
     letra base seguida de un acento grave (U+0300), agudo (U+0301),
     circunflejo (U+0302), tilde (U+0303), diéresis (U+0308), anillo
     (U+030A) o cedilla (U+0327) se reemplaza por la letra compuesta del
     rango U+00C0–U+00FF, si existe («e» más U+0301 → «é»). Un acento que no
     compone (otra letra base, otro acento, o un segundo acento) queda suelto.
  2. **Validar** la forma compuesta contra el conjunto. Un acento suelto, o
     cualquier carácter fuera de los rangos, la rechaza. El largo (3..=32,
     punto 1 de «se hace») se cuenta sobre la forma compuesta, así que la «é»
     descompuesta vale un carácter.
  3. **Plegar las mayúsculas:** `to_lowercase` y después «ß» → «ss».
- **Equivale a NFKC_Casefold dentro del conjunto permitido.** En
  U+00C0–U+00FF no hay formas de compatibilidad, así que NFKC solo compone,
  y la única letra que el plegado de Unicode trata distinto de
  `to_lowercase` es «ß». Fuera del conjunto no hace falta equivaler, porque
  la validación rechaza antes de calcular la clave (por ejemplo «Ÿ»,
  U+0178, la mayúscula de «ÿ», o «ẞ», U+1E9E).
- `value()` conserva la forma escrita (D13). La clave se vuelve a calcular
  desde ella al restaurar la fila.
- **Sin skeleton de UTS #39.** Con un solo alfabeto no hay confusables entre
  alfabetos, y el skeleton produce falsos choques como «rn» contra «m».
- **Los nombres en otros alfabetos** irían en un nombre para mostrar aparte,
  sin uso como identidad: ni unicidad, ni búsqueda, ni login. No es parte de
  este trabajo.
- Reemplaza lo aceptado en la adopción sobre los homoglifos (R31), que se
  reevaluaba con D20.
- **Migración de los datos guardados.** La clave se calcula en el dominio,
  nunca en la base, así que una migración SQL no puede recalcularla. Una
  fila con un username fuera del conjunto, o con una clave que no es la que
  calculan los pasos de arriba, pasa a ser `Fault`. Lo fijan `an_invalid_username_is_a_fault`
  y `a_username_key_that_no_longer_matches_the_username_is_a_fault`
  (`contexts/iam/infrastructure-postgres/tests/corrupt_data.rs`). Sin
  usuarios reales alcanza con vaciar las bases de desarrollo, pero el PR
  tiene que decirlo.
- **Latin Extended-A (U+0100–U+017F) queda fuera**, así que se rechazan
  letras como «č», «ł» u «ő». **Disparador de reevaluación:** usuarios de
  idiomas que necesiten «č», «ł», «ő» u otras letras de ese bloque.
  Agregarlas pide listarlas una a una (sin las ligaduras ni las formas
  especiales del bloque: «ĳ», «ŀ», «ŉ», «ſ»), sumar sus acentos a la tabla
  de composición (carón, ogonek, doble agudo, macrón, breve) y revisar que la
  equivalencia con NFKC_Casefold se siga cumpliendo.

**Cambios de contrato HTTP (deliberados):**

| Endpoint | Caso | Hoy | Con D33 |
|---|---|---|---|
| `register` | Username con caracteres fuera del conjunto: otro alfabeto, mezclado, ancho completo, ligaduras, superíndices, símbolos fuera de `.`, `_` y `-` | 201 | 400 `IAM_INVALID_USERNAME` (el `code` de hoy para un username inválido) |
| `register` | La forma descompuesta de un username registrado con la compuesta, o al revés | 201 | 409 `IAM_ACCOUNT_USERNAME_ALREADY_EXISTS` |
| `register` | «STRASSE» o «Strasse» con «Straße» registrado, o al revés | 201 | 409 `IAM_ACCOUNT_USERNAME_ALREADY_EXISTS` |
| `identify` | La forma descompuesta de un username registrado con la compuesta, o al revés | 404 `IAM_ACCOUNT_NOT_FOUND` | 200, con el username tal como se registró |
| `identify` | «STRASSE» con «Straße» registrado, o al revés | 404 `IAM_ACCOUNT_NOT_FOUND` | 200, con el username tal como se registró |
| `authenticate` | La forma descompuesta de un username registrado con la compuesta, o al revés | 401 (contra el señuelo, D6) | Verifica la contraseña contra esa cuenta: 200 con la contraseña correcta, 401 sin ella |
| `authenticate` | «STRASSE» con «Straße» registrado, o al revés | 401 (contra el señuelo, D6) | Verifica la contraseña contra esa cuenta |

Un identificador fuera del conjunto no se puede construir y, en `identify` y
`authenticate`, responde como una cuenta inexistente (D10), como hoy.

**Tests nuevos (en rojo primero):**

| Capa | Archivo | Test |
|---|---|---|
| Dominio | `contexts/iam/domain/src/model/account/username.rs` | `accepts_latin_letters_with_accents_digits_and_separators` («José.Peña_2-b», «Straße») |
| Dominio | ídem | `rejects_fullwidth_letters` («Ａｎａ») |
| Dominio | ídem | `rejects_ligatures_and_superscripts` («ﬁna», «ĳsel», «ana²», «ana.ª») |
| Dominio | ídem | `rejects_username_in_another_script` («Анна», en cirílico) |
| Dominio | ídem | `rejects_username_that_mixes_scripts` («Аna», con la «А» cirílica) |
| Dominio | ídem | `rejects_symbols_outside_dot_underscore_and_hyphen` («ana!», «ana+b», «ana@b», «a×b», un emoji) |
| Dominio | ídem | `composed_and_decomposed_e_have_the_same_key` («José» con U+00E9 y con «e» más U+0301) |
| Dominio | ídem | `eszett_and_double_s_have_the_same_key` («Straße» y «STRASSE») |
| Dominio | ídem | `counts_length_on_the_composed_form` (32 «é» descompuestas se aceptan) |
| Dominio | ídem | `rejects_a_combining_accent_that_does_not_compose` («x» más U+0301, «e» más U+0304, «é» más U+0300) |
| Dominio | ídem | **`every_allowed_character_has_the_expected_key`** (exhaustivo, ver abajo) |
| Aplicación | `contexts/iam/application/src/commands/register_account/handler.rs` | `fails_with_conflict_when_username_differs_only_in_normalization` (forma descompuesta) |
| Aplicación | ídem | `fails_with_conflict_when_username_differs_only_in_case_folding` («Strasse» con «Straße» registrado) |
| HTTP | `apps/server/tests/auth_api.rs` | `register_rejects_username_outside_the_allowed_characters_with_400` (otro alfabeto, mezclado, «Ａｎａ», símbolo) |
| HTTP | ídem | `register_rejects_the_decomposed_form_of_a_taken_username_with_409` |
| HTTP | ídem | `register_rejects_strasse_when_the_eszett_form_is_taken_with_409` |
| HTTP | ídem | `identify_with_the_decomposed_form_returns_the_registered_username` |
| HTTP | ídem | `identify_with_double_s_returns_the_eszett_username` |
| HTTP | ídem | `authenticate_finds_the_account_with_the_decomposed_form` |
| HTTP | ídem | `authenticate_finds_the_account_with_double_s` |

**El test exhaustivo** recorre cada carácter del conjunto permitido (las 26
letras básicas en mayúscula y minúscula, las 62 letras de U+00C0–U+00FF, los
10 dígitos y los 3 separadores). Para cada uno arma un username válido, en
mayúscula y en minúscula cuando tiene las dos dentro del rango («ß» y «ÿ» no
tienen mayúscula en él), y en forma compuesta y descompuesta cuando la tiene,
y afirma la clave esperada. La clave esperada sale de una tabla literal en el
test (por ejemplo «À», «à» y «a» más U+0300 → «à»; «ß» → «ss»), no de la
función que se prueba.

Sin caso nuevo en la batería del repositorio: la clave llega calculada desde
el dominio, y el adaptador ya la compara literalmente
(`compares_the_username_key_by_unicode_lowercase_and_literally`).

**Tests existentes que se tocan o tienen que seguir en verde:**

| Archivo | Test | Qué pasa |
|---|---|---|
| `apps/server/tests/auth_api.rs` | `register_rejects_invalid_usernames` | Su lista suma un username en otro alfabeto, uno de ancho completo y uno con símbolos |
| `contexts/iam/domain/src/model/account/username.rs` | `usernames_that_differ_only_in_casing_have_the_same_key` | Sigue en verde: la clave de «Ana» es «ana» |
| `contexts/iam/domain/src/model/account/username.rs` y `apps/server/tests/auth_api.rs` | `accepts_username_of_32_accented_characters`, `register_accepts_username_of_32_accented_characters` | Siguen en verde: la «é» (U+00E9) está en el conjunto |
| `contexts/iam/application/src/testing/contracts/account_repository.rs` | `compares_the_username_key_by_unicode_lowercase_and_literally` | Sigue en verde: «Ñandú» y «ana_b» son válidos, y `_` no es comodín. Su comentario suma la composición y «ß» → «ss» |
| `contexts/iam/infrastructure-postgres/tests/corrupt_data.rs` | `an_invalid_username_is_a_fault`, `a_username_key_that_no_longer_matches_the_username_is_a_fault` | Siguen en verde. Son el motivo de la migración |
| `apps/server/tests/auth_api.rs`, handlers de `identify` y `authenticate` | Los de mayúsculas y espacios (`…_in_another_casing`, `…_surrounding_spaces_…`) | Siguen en verde: el plegado sigue usando `to_lowercase` |
| Baterías de altas concurrentes | `concurrent_inserts_of_a_key_keep_one` (usernames `race-{round}`) | Siguen en verde: el guion está admitido |
| `contexts/iam/domain/src/model/account/username.rs` | El comentario de `Username` y de `key()` (D13 b) | Se actualiza: la clave compone y pliega «ß», además de pasar a minúsculas |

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
  Trabajo 3, hecho en #100 (`VERIFICATION_CODE_KEY`). El HMAC incluye el id
  de la cuenta, con su largo delante: el mismo código en dos cuentas da
  digests distintos.
- **D25. 5 intentos fallidos por código.** Al llegar al límite, el código se
  invalida y hay que pedir otro. Trabajo 3, hecho en #100.

  **Desviación de ERR-2, aceptada por el usuario (2026-12-23).** El intento
  fallido se guarda y después `verify` responde una hoja
  (`InvalidVerification` o `CodeExpired`). ERR-2 reserva las hojas para un
  caso que aborta sin dejar estado, pero el intento fallido es el cambio de
  estado que exige D25, no un efecto colateral, y D21 y D29 fijan el 400. Lo
  señaló el revisor de arquitectura de #100. Está en «Aceptado» de
  `docs/harness-adoption.md`, y la propuesta a ai-harness (que ERR-2 nombre
  los contadores de seguridad como categoría de error que registra estado),
  en §6 de `docs/harness-adoption/archive.md`.
- **D26. Concurrencia optimista en `save`.** `save` usa la versión del
  agregado y devuelve un resultado esperado, `Saved` o `Stale`. Ante `Stale`,
  el handler recarga y reaplica el caso de uso hasta 3 veces. Si sigue
  chocando, es un `Fault`. Cierra la decisión de ADR 0001 sobre qué hace
  `save` cuando choca la `version`. Trabajo 1, hecho en #97.
- **D27. La enumeración de cuentas se acepta por diseño («se hace» #11).** El
  login en dos pasos con `identify` revela si un identificador está
  registrado en la app, no a qué comunidades pertenece. Se mitiga con límite
  de frecuencia, sin cambios de contrato en `register`, `verify` ni
  `identify` por la enumeración (sus respuestas de hoy se mantienen; el 429
  se agrega). D29 y D33 cambian `verify`, `register`, `identify` y `authenticate` por
  otros motivos. El
  señuelo de `authenticate` (D6) se mantiene. **Disparadores de
  reevaluación:** que estar registrado pase a ser un dato sensible, o que se
  detecte abuso de `identify`. Trabajo 4, hecho en #101: el 429 se agregó a
  `identify`, `register`, `authenticate` y `verify`.
- **D28. La imagen se publica en GHCR.** Desde Actions, con el
  `GITHUB_TOKEN` del workflow. Cierra la mitad «registro» de la decisión
  sobre imágenes y despliegue; el destino queda diferido. Trabajo 5, hecho
  en #102: etiquetas SHA, `main` y el nombre del tag `v*`, solo amd64.
- **D29. Código vencido o agotado: 400 `IAM_VERIFICATION_CODE_EXPIRED`.**
  `/auth/verify` responde el mismo `code` para los dos casos. El quinto
  intento fallido, el que agota el código, responde directamente
  `IAM_VERIFICATION_CODE_EXPIRED`, y lo fija el test rojo del trabajo 3. Es
  un cambio de contrato deliberado en `/auth/verify`, dentro del trabajo 3.
  Hecho en #100.
- **D30. `verify` también lleva límite por IP.** Se suma al trabajo 4. Hecho
  en #101.
- **D31. Contadores de los límites en memoria por instancia.** Detrás de una
  interfaz que permite moverlos a un almacén compartido. **Disparador:** más
  de una instancia. Los umbrales se configuran por variable de entorno, con
  estos valores iniciales:

  | Endpoint | Por IP | Por identificador o cuenta |
  |---|---|---|
  | `identify` | 20 por minuto | — |
  | `authenticate` | 10 por minuto | 5 por minuto, por identificador |
  | `register` | 5 por hora | — |
  | `verify` | 20 por minuto | Por cuenta rige D25 (5 intentos por código) |
  | Reenviar código | 10 por hora | 1 por minuto y 5 por hora, por cuenta |

  **Límite por cuenta antes de saber si la cuenta existe (aceptado en 2b,
  #99).** En el reenvío, el límite por cuenta cuenta desde cualquier IP y
  antes del caso de uso. Un tercero puede gastar los 5 por hora de una
  víctima desde varias IPs, y la deja hasta una hora sin poder pedir el
  reenvío. El límite por IP lo frena. **Disparador de reevaluación:** que se
  detecte abuso del reenvío. Tampoco se descuenta un reenvío cuya entrega
  falló (500): el cliente que reintenta espera el minuto de su cuenta.

  **Ventanas fijas.** Es lo más simple detrás de la interfaz de D31: por
  cada clave, un contador y el inicio de su ventana. Se acepta que en el
  borde entre dos ventanas pasen hasta el doble del umbral. Si eso molesta,
  se cambia a ventana deslizante detrás de la misma interfaz.

  **Límite por identificador de `authenticate`: identificador más IP
  (decidido por el usuario el 2026-12-23, en #101).** 5 por minuto por
  username desde cada IP, en lugar de desde cualquier IP: así nadie puede
  bloquear el login de una cuenta desde otra IP. Se acepta que un ataque
  distribuido contra una cuenta, desde muchas IPs, avance más que con la
  clave global. Lo mitigan el límite por IP (10 por minuto), el costo de
  Argon2 en cada intento y el mínimo de 8 caracteres de la contraseña.
  **Disparador de reevaluación:** que se detecten intentos distribuidos
  contra una misma cuenta. **En ese caso:** un contador global por cuenta
  que cuente solo los fallos, con un umbral alto, además del de
  identificador más IP.

  Trabajos 2 (reenvío) y 4 (#101).
- **D32. Un fallo de SMTP en el alta no cambia la respuesta de `register`.**
  El `Fault` se reporta, y el usuario pide un reenvío. Trabajo 2. Hecho en 2a
  (#98): lo reporta el handler con el `FaultReporter`, una desviación de
  ERR-4 que el usuario aceptó (`docs/harness-adoption.md`, «Aceptado»). El
  reenvío existe desde 2b (#99), y ahí un fallo de entrega es un 500.
  **Disparador de reevaluación: los eventos de dominio y el outbox.** Con
  ellos, el alta registra el evento, la entrega pasa a un suscriptor que la
  reintenta desde el outbox, y el handler deja de reportar: la desviación se
  cierra.
- **D33. Usernames con un conjunto explícito de caracteres latinos.** El
  conjunto se define por rangos de Unicode, sin usar la propiedad de
  alfabeto latino: letras latinas básicas, letras con tildes y eñes
  (Latin-1 Supplement, U+00C0–U+00FF sin `×` ni `÷`), dígitos y `.`, `_` y
  `-`. Quedan fuera las formas de ancho completo, las ligaduras, los
  superíndices y Latin Extended-A (disparador: usuarios de idiomas que
  necesiten «č», «ł», «ő» u otras letras de ese bloque). La clave se calcula
  solo con std, porque el dominio solo admite std y el kernel
  (`hex_2_core`): se componen las formas descompuestas de Latin-1 con una
  tabla, se valida contra el conjunto y se pliega con `to_lowercase` más
  «ß» → «ss». Equivale a NFKC_Casefold dentro del conjunto, y fuera de él la
  validación rechaza antes. Lo fija un test exhaustivo sobre cada carácter
  permitido. Sin skeleton de UTS #39: con un solo alfabeto no hay
  confusables entre alfabetos, y el skeleton produce falsos choques como «rn»
  contra «m». Los nombres en otros alfabetos irían en un nombre para mostrar
  aparte, sin uso como identidad. Es un cambio de contrato deliberado en
  `register`, `identify` y `authenticate`. Reemplaza lo aceptado sobre los
  homoglifos en la adopción (R31). Trabajo 6, tamaño S, antes del
  despliegue. *(Rehecha tres veces el 2026-12-22: en #95 rechazaba los
  alfabetos mezclados y agregaba el skeleton a la clave; en #96 admitía
  primero `Script=Latin` con clave NFC en minúsculas, y después la clave era
  NFKC_Casefold con una dependencia.)*

## Decisiones abiertas

No hay.

## Decisiones diferidas

Estas quedan diferidas, cada una con la condición que la reabre.

| Decisión | Dónde nace | Se toma cuando |
|---|---|---|
| Destino del despliegue. De él cuelgan el proveedor de correo de producción (D23) y el valor de `RATE_LIMIT_TRUSTED_PROXY_HOPS` (la IP detrás de un proxy, configurable desde 2b) | Este roadmap | Al elegir dónde corre la imagen (ya se publica en GHCR desde #102) |
| El contador de miembros: en el agregado, consultado o garantizado por la base | ADR 0002, T2 | Cuando exista `Membership` |
| Dónde vive el contrato de los eventos entre contextos | ADR 0002, PER-2 | Con el primer flujo entre contextos |
| Admitir Latin Extended-A en el username («č», «ł», «ő») | D33 | Con su disparador: usuarios de idiomas que necesiten letras de ese bloque |
| Dónde vive un almacén compartido de los límites (D31): hoy el limitador está en `edge-http` como desviación aceptada, y ni `infrastructure/*` ni `apps/server` son lugares válidos | 2b (#99), revisor de arquitectura | Con la respuesta de ai-harness a la propuesta, o con el disparador de D31 (más de una instancia) |
| Publicar también `linux/arm64` | Trabajo 5 (#102) | Con el destino del despliegue, si corre en arm64 |
| Retomar el caso de estudio políglota | ADR 0002, DR8 | Con su disparador: el proyecto vuelve a pedir un contexto en otra familia de base |
