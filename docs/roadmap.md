# Roadmap de Meseret (repositorio `kumenity-backend-rust`)

La visión de producto (propósito, principios, modelo y glosario) está en
[`docs/vision.md`](vision.md), y el registro de nombres, en
[`docs/nombres.md`](nombres.md). Desde ADR 0006, este documento usa los
nombres nuevos (`oasis`, `village`, `bizmoune`, `amenope`…) para lo
pendiente, y conserva los de su fecha en «Hecho» y en las decisiones
cerradas. El código sigue con los nombres anteriores hasta los renombres
(«Renombres», abajo).

Estado de la infraestructura y del trabajo posterior a la adopción del harness.
**Cada PR de funcionalidad o de infraestructura actualiza este documento** en
el mismo PR: mueve lo que cierra a «Hecho», con su número de PR, y ajusta
«Pendiente» y «Decisiones abiertas».

## Reglas de trabajo

*(2027-01-01)* Rigen desde la revisión de coherencia que siguió a ADR 0003
a 0006:

- **No se escriben ADR nuevos hasta que funcione el corte vertical de la
  etapa 2**, salvo los de persistencia que exige PER-1 antes del primer
  crate con driver de cada contexto. Lo que se decida mientras tanto va en
  «Decisiones cerradas», con una nota fechada en cada ADR que cambia.
- **Las decisiones se toman en lote por etapa, antes de empezarla:** las
  «Decisiones abiertas» y los nombres pendientes que bloquean esa etapa se
  cierran juntos, y no a medida que aparecen.
- **Hito: el corte vertical de la etapa 2**, un login OIDC de punta a punta
  con una village mínima (de `OasisSignIn` a una `VillageSession`).
  **Después de R1 a R5 y de la etapa 1, se compara el avance con la fecha
  del disparador de ADR 0003** (2027-12-24: el `oasis` abierto a terceros),
  y el resultado se anota aquí.

Última revisión: 2027-01-02, robustez del outbox de `bizmoune` (pendientes de D48): pasa el trabajo a «Hecho», cierra D49 (las filas ilegibles se apartan con su causa y se reportan una vez, la espera creciente con la base caída, la purga de lo procesado después de `IDENTITY_OUTBOX_RETENTION_DAYS`, 7 días por defecto, y el destino de los eventos que fallan siempre, diferido con su disparador), ajusta los pendientes de D48, registra `IDENTITY_OUTBOX_RETENTION_DAYS` en `docs/nombres.md` y arregla el test de `amenope` que fallaba con PostgreSQL 18. La revisión anterior (2027-01-01, eventos de dominio con outbox, primer uso en `bizmoune`, punto 5): pasa el trabajo a «Hecho», cierra D48 (el outbox en la base de `bizmoune`, el código sellado con AES-256-GCM y la clave propia `IDENTITY_OUTBOX_KEY`, que se borra al procesar el evento y no se entrega vencido, la desviación de HEX-7, el reenvío con 202 aunque el SMTP esté caído y el apagado ordenado), cierra D32 y el apagado ordenado del punto 4, y registra `IDENTITY_OUTBOX_KEY` en `docs/nombres.md`. La revisión anterior (2027-01-01, tokens asimétricos, punto 5): pasa el trabajo a «Hecho», cierra D47 (las claves de firma en `OASIS_SIGNING_KEYS_DIR`, el `kid` de RFC 7638, `OASIS_ACTIVE_SIGNING_KEY_ID`, `OASIS_ISSUER_URL` como `iss`, `aud` y `client_id`, el JWKS en `GET /.well-known/jwks.json` y el retiro de `JWT_SECRET`), registra sus nombres en `docs/nombres.md` y deja sin objeto el rechazo de `VERIFICATION_CODE_KEY` igual a `JWT_SECRET` del punto 4. La revisión anterior (2027-01-01, decisiones de la prueba de JOSE, solo documentación): cierra D43 a D46 (el juego de los sobres, `alg` y `enc` en la cabecera protegida, `RS256` para lo que firma el `oasis` y `EdDSA` para lo que firma la village, y las bibliotecas), con sus notas en ADR 0003 y 0005 y en `docs/spikes/jose.md`, y cierra las dos decisiones abiertas de JOSE. La revisión anterior (2027-01-01, revisión de arquitectura de R4b, solo documentación): anota en la fila de R4b las mutaciones que pusieron en rojo los dos tests que solo fijan comportamiento. La revisión anterior (2027-01-01, prueba de JOSE, punto 12, paso 1, solo documentación): pasa la prueba a «Hecho», con el informe `docs/spikes/jose.md`, y anota sus recomendaciones en las decisiones abiertas, que siguen abiertas hasta que las confirme el usuario. La revisión anterior (2027-01-01, R4b, contrato, tabla, variables y base de `amenope`): pasa R4b a «Hecho» y lleva el límite de frecuencia pendiente a la ruta nueva. La revisión anterior (2027-01-01, R4, `communities` → `amenope`, sin el contrato): parte R4 en dos PRs, pasa R4 a «Hecho» y deja en R4b la ruta, los códigos, la tabla, las variables y la base, con los códigos `DIRECTORY_INVALID_VILLAGE_SLUG` y `DIRECTORY_INVALID_VILLAGE_NAME` y el prefijo `amenope_test_`, que confirmó el usuario. Pone al día el punto 8 #7 y la nota de ADR 0002 (D42). La revisión anterior (2027-01-01, R3b, contrato, base y HMAC de `bizmoune`): pasa R3b a «Hecho», con el segmento `identity` del prefijo del HMAC y el prefijo `bizmoune_test_` de las bases de prueba, que confirmó el usuario. La revisión anterior (2027-01-01, R3, `iam` → `bizmoune`, sin el contrato): parte R3 en dos PRs, pasa R3 a «Hecho» y deja en R3b lo que toca el contrato HTTP, la base y el HMAC. Pone al día el punto 8 #7 y la nota de ADR 0001 (D42). La revisión anterior (2027-01-01, R2, aplicación): pasa R2 a «Hecho», con el punto 8 #6 y las menciones vigentes de `apps/server`. La revisión anterior (2027-01-01, coherencia después de ADR 0003 a 0006, solo documentación): suma las reglas de trabajo, cierra D34 a D42 (`footpath`, `OasisSignIn`, la clave de `private_key_jwt`, `LastKnownAccountStatus`, el `VillageSteward`, el alcance de R3 a R5, «administrador», el orden de la prueba de JOSE y los nombres de R2 y R3), pasa la prueba de JOSE a la etapa 1 y la generación de la clave de firma de la village a la etapa 2, y suma lo que faltaba: documentación para quien opera una village, baterías de contrato, ciclos en la CI de los pillars, privacidad y obligaciones legales, operación de Postgres, TLS y CORS, y la revisión de marca. La revisión anterior (2027-01-01, R1, errores internos): pasa R1 a «Hecho» y cierra el punto 8 #5. La revisión anterior (2026-12-31, ADR 0006, nombres): el producto pasa a llamarse Meseret. Suma los cinco renombres (R1 a R5) como trabajos aparte, antes de las funcionalidades, y reemplaza con ellos los puntos 8 #5 y #6. Pone los nombres nuevos en las etapas y en los puntos, cierra tres decisiones abiertas (el nombre del hub, cómo se detecta la caída del hub para el modo emergencia, que se elimina, y dónde van los consentimientos, el cliente OIDC y el acceso) y suma las preguntas abiertas de ADR 0006 y una propuesta a ai-harness para verificar los nombres. La revisión anterior (2026-12-30, ADR 0005) suma la etapa 5 del MVP y la comunicación entre comunidades (punto 12), pone Witral interno en la etapa 3 y la prueba de JOSE en la etapa 2, cierra la autenticación del servidor de comunidad ante el hub (`private_key_jwt`) y agrega sus decisiones abiertas y diferidas. La revisión anterior (2026-12-28, ADR 0004) ordenó lo pendiente en las etapas del MVP y sumó los pilares (punto 10) y la gobernanza (punto 11).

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
| Reenvío del código (D23, trabajo 2b; cierra «se hace» #13) | `POST /auth/verification-code/resend` con `{ "email" }`. Caso de uso `ResendVerificationCode`: `Account::renew_code` reemplaza el código pendiente (el anterior deja de confirmar), se guarda con `save` y el mismo reintento ante `Stale` que `verify_account` (D26, 3 intentos) y, solo si se guardó, se entrega. 202 sin cuerpo. Cuenta inexistente o email malformado: 404 `IAM_ACCOUNT_NOT_FOUND` (D27, como verify). Cuenta ya verificada: 409 `IAM_ACCOUNT_ALREADY_VERIFIED`. Una entrega que falla es un `Fault` devuelto, el 500 de `unexpected`: a diferencia del alta (D32), aquí la entrega es el propósito y el cliente reintenta. Doble nuevo `FakeVerificationCodeAdapter` (una secuencia de códigos) para el flujo HTTP. *(2027-01-01)* **Reemplazado por D48 (#122):** el reenvío deja el código en el outbox y responde 202 aunque el SMTP esté caído. | #99 |
| Límites de frecuencia (D31), reutilizables en el trabajo 4 | En `edge-http`: el trait `RateLimiter` (`attempt(key, limit)` consulta y registra en un paso; asíncrono y con `Fault`, para que quepa un almacén compartido), `RateLimit` (máximo por ventana), `RateDecision::{Allowed, Limited { retry_after }}` e `InMemoryRateLimiterAdapter`: ventana fija que empieza con el primer intento de la clave, sobre `kernel::Clock`. Un intento limitado no se registra. Un barrido periódico (como mucho uno por segundo del reloj) descarta las ventanas vencidas, y el mapa tiene un tope de claves, `RATE_LIMIT_MAX_ENTRIES` (100000 por defecto). Al llegar al tope, una clave nueva falla cerrado: un `Fault`, el mismo 500 de `unexpected` que si el limitador falla; las claves que ya están siguen respondiendo. La batería `rate_limiter_contract!` (feature `testing` de `edge-http`) la pasan el adaptador y `FakeRateLimiterAdapter`, con `failing()`; si el limitador falla, el endpoint responde el 500 de `unexpected` y no atiende sin límite. Vivir en `edge-http` es una desviación de RS-1 que aceptó el usuario (`docs/harness-adoption.md`, «Aceptado»). `kernel::Clock` e `infrastructure/system` (`SystemClockAdapter`) son copias de la plantilla. `Problem::too_many_requests` lleva `Retry-After` en segundos redondeados hacia arriba (mínimo 1). La IP sale de `ConnectInfo`: `app::serve`, que usa `main`, sirve con `into_make_service_with_connect_info`, y lo fija `apps/server/tests/serve_api.rs` sobre un socket real por el extractor `ConnectionAddress`, en `Option`: sin ella, `unexpected`. `ClientIpSource` lee `X-Forwarded-For` solo con `RATE_LIMIT_TRUSTED_PROXY_HOPS` > 0 (0 por defecto): toma la entrada a esa distancia desde la derecha y, si no está, usa la de la conexión. `ip_key` agrupa una IPv6 por su /64. En el reenvío se aplican en `iam-api`, antes del caso de uso: por IP, después por cuenta por minuto y por hora. Un intento que pasa un límite y choca con el siguiente cuenta en el primero. Por cuenta, la clave es el email en minúsculas y sin espacios, como lo guarda el alta (desde #101, su digest). 429 Problem con `code` `IAM_RATE_LIMITED`. Umbrales por variable de entorno, opcionales, con los valores de D31: `RATE_LIMIT_RESEND_PER_IP_PER_HOUR` (10), `RATE_LIMIT_RESEND_PER_ACCOUNT_PER_MINUTE` (1) y `RATE_LIMIT_RESEND_PER_ACCOUNT_PER_HOUR` (5). Un 0, o algo que no es un número, detiene el arranque. | #99 |
| Código con HMAC, vencimiento e intentos (D24, D25, D29, trabajo 3; cierra «se hace» #12) | El código ya no se guarda: `Account` guarda un `PendingCode` con el digest (`CodeDigest`, 32 bytes opacos, `PartialEq` en tiempo constante escrito con std, `Debug` oculto), el momento de emisión y los intentos fallidos. `Account::confirm(digest, now)` decide: vencido (más de 30 minutos, `CODE_LIFETIME`) o agotado, `CodeExpired` aunque sea el código correcto; incorrecto, suma un intento y responde `Confirmation::WrongCode`, o `Exhausted` si llegó a 5 (`MAX_FAILED_ATTEMPTS`); correcto y vigente, `Confirmed`. `create` y `renew_code` reciben el digest y `now`, con los intentos en 0 (el reenvío trae 5 intentos y 30 minutos nuevos). Puerto `VerificationCodeHashingService`, con su batería, el doble `SpyVerificationCodeHashingAdapter` y `HmacVerificationCodeHashingAdapter` (`hmac` y `sha2`, HMAC-SHA256 de un prefijo de dominio, el largo del id de la cuenta en 8 bytes, el id y el código, fijado con un vector calculado con `openssl`: el mismo código en dos cuentas da digests distintos). `IssueVerificationCodeWorkflow` (genera, hashea y sella con el `Clock` del kernel) lo comparten el alta y el reenvío. `VerifyAccountHandler` guarda también el intento fallido antes de responder, con el reintento ante `Stale` de D26: un intento no se pierde ni se cuenta dos veces. `VERIFICATION_CODE_KEY` es obligatoria, de 32 bytes o más y distinta de `JWT_SECRET`; sin ella, el servidor no arranca. *(2027-01-01)* «Distinta» es un requisito de la documentación: el servidor no lo verifica y arranca con las dos iguales. Rechazarlo es un trabajo del punto 4. `IamAdapters` suma `code_hasher` y `clock`, y el limitador de frecuencia usa ese mismo reloj. Migración `hash_verification_code`: `verification_code` pasa a `code_digest` (`BYTEA`, 32 bytes), `code_issued_at` (`TIMESTAMPTZ`) y `code_failed_attempts` (`SMALLINT`, 0 a 5). Los códigos que ya estaban guardados en claro quedan vencidos y agotados, y hace falta pedir un reenvío. Sin usuarios reales, vaciar las bases de desarrollo también sirve. **Contrato HTTP de `/auth/verify` (D29, deliberado):** el quinto intento fallido, y un código vencido o agotado aunque sea el correcto, responden 400 `IAM_VERIFICATION_CODE_EXPIRED`. Los intentos 1 a 4 siguen respondiendo 400 `IAM_ACCOUNT_INVALID_VERIFICATION`, y la cuenta ya verificada, 409. | #100 |
| Límites de frecuencia en cuatro endpoints (D27, D30, D31, trabajo 4; cierra «se hace» #11 como aceptado) | Por IP en `identify` (20 por minuto), `register` (5 por hora), `authenticate` (10 por minuto) y `verify` (20 por minuto), y por identificador más IP en `authenticate` (5 por minuto: el mismo username desde otra IP tiene su propio contador; ver D31). Al superarlos, 429 `IAM_RATE_LIMITED` con `Retry-After`, como el reenvío. Cada ruta tiene su propio contador por IP (`iam:{ruta}:ip:…`), y lo fija un test. Se aplican en `iam-api`, antes del caso de uso, con `RateLimiting::refuse` (`contexts/iam/api/src/rate_limits.rs`), que también usa el reenvío, sin cambiar su comportamiento: primero la IP y después las demás claves, en orden. Un intento limitado por IP no cuenta para el identificador. Las claves que siguen a la de la IP la reciben (`iam:authenticate:identifier:{ip}:{digest}`). **Clave del identificador:** `Username::lookup_key` en el dominio (la `key()` del username, o, si no es un username válido, el texto recortado y en minúsculas), expuesta por `AuthenticateAccountCommand::lookup_key` porque `iam-api` no ve el dominio. Así, otras mayúsculas o espacios alrededor del mismo username comparten el límite desde una IP, y lo fija un test HTTP. Otro test fija que agotarlo desde una IP no bloquea la cuenta desde otra. **Claves acotadas:** la parte de la clave que viene del texto del cliente (ese identificador y el email del reenvío) es un digest de 64 bits (`text_key`, `DefaultHasher` de std), así que un texto de 2 MB ocupa lo mismo que uno corto. Lo señaló el revisor de arquitectura. Umbrales opcionales, con los valores de D31: `RATE_LIMIT_IDENTIFY_PER_IP_PER_MINUTE`, `RATE_LIMIT_REGISTER_PER_IP_PER_HOUR`, `RATE_LIMIT_AUTHENTICATE_PER_IP_PER_MINUTE`, `RATE_LIMIT_AUTHENTICATE_PER_IDENTIFIER_PER_MINUTE` y `RATE_LIMIT_VERIFY_PER_IP_PER_MINUTE`. Un 0, o algo que no es un número, detiene el arranque. `ConnectionAddress` lee la dirección por el extractor `ConnectInfo` de axum, que también toma la de un `MockConnectInfo`. Sin ninguna de las dos, el endpoint sigue respondiendo 500 (falla cerrado). `build_app_with` recibe el `RateLimitConfig`. El helper de `apps/server/tests/common` aplica `MockConnectInfo` y umbrales altos en los cuatro endpoints (el reenvío queda con D31), y `app_with_d31_limits()` tiene los de D31, sobre un reloj fijo. Ningún test existente de `apps/server/tests/` cambió. **Contrato HTTP: agrega** el 429 a los cuatro endpoints, y sus respuestas de hoy no cambian. | #101 |
| Publicación de la imagen en GHCR (D28, trabajo 5) | `.github/workflows/publish.yml` (reutilizable, `workflow_call`) publica `ghcr.io/kumelemuel/kumenity-backend-rust`. Lo llama el job `publish` de `ci.yml`, con `needs: [rust, rust-containers, docker]` y un `if` que exige un push a `main` o de un tag `v*`: en un PR queda omitido, como muestra el PR de prueba (la evidencia está en la descripción de #102). El CI corre también en los tags `v*`. Solo usa el `GITHUB_TOKEN`, con `packages: write` únicamente en ese job, sin credenciales nuevas. **Etiquetas:** en `main`, el SHA completo del commit y `main`; en un tag, el SHA y el nombre del tag tal cual (`v1.2.0`). Un tag que apunta a un commit fuera de `main`, o cuyo nombre no es una etiqueta de imagen válida, hace fallar el job sin publicar. No hay `latest`. Solo `linux/amd64` (arm64 queda diferido). La procedencia (`provenance: mode=max`) y el SBOM (`sbom: true`) los genera BuildKit y van adjuntos a la imagen como atestaciones, sin acciones externas. Etiquetas OCI `source`, `revision`, `version`, `created` y `title`. | #102 |
| Usernames con caracteres latinos explícitos y clave plegada solo con std (D33, trabajo 6; reemplaza lo aceptado sobre los homoglifos, R31) | `Username::new` compone las formas descompuestas de Latin-1 con una tabla (`COMPOSITIONS`: base más grave, agudo, circunflejo, tilde, diéresis, anillo o cedilla), valida la forma compuesta contra el conjunto explícito (`A`–`Z`, `a`–`z`, U+00C0–U+00FF sin `×` ni `÷`, dígitos, `.`, `_` y `-`) y cuenta el largo (3..=32) sobre ella. `key()` compone, pasa a minúsculas y pliega «ß» en «ss»: equivale a NFKC_Casefold dentro del conjunto, solo con std. `value()` conserva la forma escrita (D13), también la descompuesta. `lookup_key` no cambia: un identificador inválido cuenta por su texto recortado y en minúsculas, sin componer. Lo fija `every_allowed_character_has_the_expected_key`: recorre los 127 caracteres del conjunto, en mayúscula y minúscula y en forma compuesta y descompuesta, contra claves literales sacadas de NFKC + casefold de Python (Unicode 16), y comprueba que cualquier otro carácter de Unicode se rechaza. **Contrato HTTP:** cambio deliberado en `register` (400 fuera del conjunto; 409 por la forma descompuesta o por «ss» frente a «ß»), `identify` (200 con esas formas) y `authenticate` (verifica contra la cuenta con esas formas, y las formas compuesta y descompuesta comparten el límite por identificador más IP, el test anotado en #101). **Filas guardadas:** la clave de una fila cambia si el username tiene «ß» o un acento descompuesto, y una fila fuera del conjunto deja de ser válida; en los dos casos la fila pasa a ser `Fault` al leerla. Sin usuarios reales, alcanza con vaciar las bases de desarrollo. | #104 |
| ADR 0003: arquitectura federada | Se eligió M2: un hub con la identidad global (proveedor OIDC sobre `iam`, solo código de autorización con PKCE, firma asimétrica con `kid` y audiencia por comunidad, suite de conformidad antes de abrir a terceros), los consentimientos y el directorio de comunidades, y servidores de comunidad independientes, instalados por terceros, con cliente OIDC, sesión local, membresía y acceso de emergencia. Se descartaron M1, M3, M4 y M5, con la tabla de criterios y el motivo frente a M5. Marca en ADR 0001 y 0002 las partes que cambian: `communities` pasa a ser `directory` en el hub, y `Membership`, al servidor de comunidad. Activa el disparador de D32 (el outbox deja de ser opcional). Solo documentación. | #106 |
| ADR 0004: pilares y gemas | El servidor de comunidad es un núcleo (membresía, sesión, interfaz, carga de pilares y reparto de mensajes) más pilares que se instalan, cada uno con gemas que se activan (gema = contexto = crate = esquema). Un pilar es un `.so` cargado en el proceso, con ABI de C y mensajes versionados; solo nosotros publicamos, firmados en la CI y listados en un índice del hub, con los archivos en GHCR. Sin pilares de base: Comunicación, Gobernanza y Organización son pilares libres, y los tres forman el MVP. Autorización con tres respuestas (permitido, denegado o requiere una decisión). Una base por pilar y un esquema por gema en el servidor de comunidad, como excepción a PER-1. Eventos, consultas y órdenes entre gemas. Interfaz declarativa en el núcleo. Tres repositorios. MVP en cuatro etapas. Notas fechadas en ADR 0002 y 0003, y pilares y gemas en `docs/vision.md`. Solo documentación. | #108 |
| ADR 0005: comunicación entre comunidades | Sobre genérico en el núcleo y contratos de comunicación versionados en las gemas, con dos primitivas (mensaje dirigido y publicación). **Witral**, contexto del núcleo con base propia, recibe, autoriza, entrega y registra todo mensaje; el resguardo es un buzón técnico en el esquema de cada gema. Entre servidores todo pasa por **Rupu**, un puente del hub aislado de identidad, que la comunidad consulta con espera larga y que guarda hasta 30 días. JWS y JWE, con entrega aplanada por suscriptor; dos pares de claves por servidor, fijadas en la relación; relaciones aprobadas con permisos por contrato; decide la gobernanza de cada comunidad. Canal general y Economía, fuera del MVP. Notas fechadas en ADR 0003 y 0004, la sección y el glosario en `docs/vision.md`. Solo documentación. | #109 |
| ADR 0006: nombres | El producto kumenity pasa a llamarse **Meseret**. Dominio literal y plataforma en metáfora, en un solo mundo, *Origins*; contratos públicos literales; inglés estadounidense. El hub es el `oasis` (`bizmoune`, `amenope`, `footpath`, `quarry`, `agadir` y, en el futuro, `baobab`), y el servidor de comunidad, la `village` (`foundation` con `gatehouse`, `ochre` y `crossroads`). Cambios de diseño: dos logins y paso automático desde el `oasis`, se elimina el modo emergencia (`LocalSignIn` es permanente), `footpath` guarda el vínculo de cada persona con sus villages, el acceso se separa de la membresía y los consentimientos quedan en `bizmoune`. Registro de nombres en `docs/nombres.md`, glosario y sección *Origins* en `docs/vision.md`, notas fechadas en ADR 0003, 0004 y 0005, y la regla de nombres en `CLAUDE.md`. Solo documentación: los renombres del código son R1 a R5 | #110 |
| R1: errores internos | Los tres errores de aplicación de `iam` toman su nombre de `docs/nombres.md`: `LoginFailed` → `SignInFailed`, `InvalidVerification` → `WrongVerificationCode` y `CannotAuthenticate` → `AuthenticationNotAllowed`, con sus archivos en `iam-application/src/errors/`, los handlers, la traducción en `iam-api` y nueve tests renombrados. El `CannotAuthenticate` del dominio se queda. Sin alias. El contrato HTTP no cambia: los `code` `IAM_*` y sus mensajes siguen hasta R3, y ningún test de `apps/server/tests/` cambió. La línea base sigue vacía | #111 |
| R2: aplicación | `apps/server` (paquete y binario `app`) pasa a `apps/oasis` (paquete y binario `oasis`), con la `description` del `Cargo.toml` (principio 7 de ADR 0006). El movimiento va en un commit propio, verificado con `check_moves.py` (22 renombres al 100 %). El `Dockerfile` construye y ejecuta `oasis` (`ENTRYPOINT` y `HEALTHCHECK` con `oasis healthcheck`), el servicio de `docker-compose.yml` y el contenedor del job `docker` del CI se llaman `oasis`, y `CLAUDE.md`, `docs/vision.md`, `docs/project-overview.md` y los comentarios que nombraban `apps/server` pasan a `apps/oasis`. La imagen publicada (`kumenity-backend`) no cambia hasta R5, y el fixture de `tools/architecture` sigue nombrando `apps/server`. Refactor puro: los mismos 882 tests por nombre, y los de `apps/oasis/tests/` solo cambian el nombre del crate. El contrato HTTP no cambia. La línea base sigue vacía | #113 |
| R3: `iam` → `bizmoune`, sin el contrato | `contexts/iam` pasa a `contexts/bizmoune` en un commit propio, verificado con `check_moves.py` (155 renombres al 100 %). Los crates `iam-*` pasan a `bizmoune-*`, cada uno con su `description` y la línea que explica el nombre (principio 7 de ADR 0006). `IamApi`, `IamRateLimits` e `IamAdapters` pasan a `BizmouneApi`, `BizmouneRateLimits` y `BizmouneAdapters`; el módulo `containers::iam`, a `containers::bizmoune`, y los campos `iam` de `AppContainer` y `RateLimitConfig`, a `bizmoune`. Cambian los `use`, las rutas del workspace, el job `rust-containers` del CI (busca `bizmoune-infrastructure-postgres` y `bizmoune-infrastructure-smtp`), el módulo del IDE y la documentación vigente. ADR 0001 suma `bizmoune` a `Contextos` con una nota fechada (D42), y `per_1` sigue en verde. Refactor puro: los mismos 882 tests por nombre. En `apps/oasis/tests/`, los tests solo cambian `use`; `common/mod.rs` cambia además el tipo `BizmouneAdapters`, el campo `limits.bizmoune`, un parámetro y dos comentarios, sin tocar valores ni asertos (aprobado por el usuario). El fixture de `tools/architecture` sigue nombrando `iam`. El contrato HTTP no cambia: los códigos `IAM_*`, las variables, la base, el prefijo `iam:` de los límites y el HMAC quedan para R3b. La línea base sigue vacía | #114 |
| R3b: contrato, base y HMAC de `bizmoune` | **Contrato HTTP, cambio deliberado:** los códigos `IAM_*` pasan a `IDENTITY_*` en todas las rutas `/auth/*`, en el 401 de `protect` y en los dos de `POST /communities/create` que define `communities-api` (`IDENTITY_INVALID_ACCOUNT_ID` e `IDENTITY_INVALID_ACCOUNT_ID_FORMAT`). El código de `WrongVerificationCode` es `IDENTITY_WRONG_VERIFICATION_CODE` (D42). Los mensajes no cambian. Los tests cambiaron primero: 86 en rojo, todos por el código (57 de `apps/oasis/tests/`, 27 de `bizmoune-api` y 2 de `communities-api`), y los unitarios que nombraban el código en su nombre pasan a `…_identity_…`. **Límites:** las claves empiezan con `identity:`; dos tests nuevos las fijan, con el límite de cada una, para `authenticate` y `resend` (rojo contra `iam:`), con un `SpyRateLimiterAdapter` nuevo en `edge-http` que delega en el `Fake`, tiene `failing()` y corre `rate_limiter_contract!`. **HMAC:** el prefijo de dominio pasa de `kumenity:iam:verification-code:v2:` a `meseret:identity:verification-code:v3:` (segmento `identity` confirmado por el usuario), con el vector nuevo calculado con `openssl` y con `hmac` de Python, el mismo método que reproduce el vector de `v2`. Invalida los códigos pendientes (D39). **Variables y base:** `IAM_STORE` e `IAM_DATABASE_URL` pasan a `IDENTITY_STORE` e `IDENTITY_DATABASE_URL`, y el campo `iam_store` de `AppConfig`, a `identity_store`. `docker/postgres/init.sql` crea el usuario y la base `bizmoune`; cambian `docker-compose.yml`, `.env.example`, el `Dockerfile` y el job `docker` del CI. Las bases de prueba de `bizmoune-infrastructure-postgres` usan el prefijo `bizmoune_test_`. **Las bases de desarrollo se recrean con `docker compose down -v`** (anotado en `docker-compose.yml` y en `init.sql`). Sin alias. El fixture de `tools/architecture` sigue nombrando `iam`. La línea base sigue vacía | #115 |
| R4: `communities` → `amenope`, sin el contrato | `contexts/communities` pasa a `contexts/amenope` en un commit propio, verificado con `check_moves.py` (57 renombres al 100 %). Los crates `communities-*` pasan a `amenope-*`, cada uno con su `description` y la línea que explica el nombre (principio 7 de ADR 0006). Los tipos, según `docs/nombres.md`: `Community` → `VillageEntry`; `CommunityId`, `CommunitySlug`, `CommunityName` y `OwnerId` → `VillageId`, `VillageSlug`, `VillageName` y `RegistrantId`; sus errores, `InvalidVillageName`, `InvalidVillageSlug` e `InvalidRegistrantId`; `CreateCommunity` y sus tipos → `RegisterVillage` (con `RegisterVillageField::Registrant(RegistrantRejection)` y el campo `registrant_id` del comando); `CommunityRepository`, `CommunityInsertion` y `CommunitySave` → `VillageEntryRepository`, `VillageEntryInsertion` y `VillageEntrySave`, con la batería `village_entry_repository_contract!`; los adaptadores y dobles, `InMemoryVillageEntryAdapter`, `PostgresVillageEntryAdapter` y `FakeVillageEntryAdapter`; y `CommunitiesApi` → `AmenopeApi`. Los archivos y módulos cambian con sus tipos, y también `containers::communities` → `containers::amenope` y el campo `amenope` de `AppContainer`. Cambian el job `rust-containers` del CI, el módulo del IDE y la documentación vigente. ADR 0002 suma `amenope` a `Contextos` con una nota fechada (D42), y `per_1` sigue en verde. Refactor puro: los mismos 888 tests, con los mismos nombres de función. Solo cambia el módulo de los 97 que viven en un módulo renombrado, y la lista de antes, con el mapa de módulos aplicado, es idéntica a la de después. Los nombres de las funciones de test, los literales (mensajes, SQL, columnas y datos de prueba) y `apps/oasis/tests/` no cambian. El fixture de `tools/architecture` sigue nombrando `communities`. El contrato HTTP no cambia: la ruta, los códigos `COMMUNITIES_*`, las variables, el campo `communities_store`, la base y la tabla quedan para R4b. La línea base sigue vacía | #116 |
| R4b: contrato, tabla, variables y base de `amenope` | **Contrato HTTP, cambio deliberado:** la ruta `POST /communities/create` pasa a `POST /villages/register`, sin alias (un test nuevo fija el 404 de la vieja). Los códigos `COMMUNITIES_*` pasan a `DIRECTORY_INVALID_VILLAGE_SLUG`, `DIRECTORY_INVALID_VILLAGE_NAME` y `DIRECTORY_SLUG_ALREADY_EXISTS` (prefijo y sufijo, confirmados por el usuario y registrados en `docs/nombres.md`). Los mensajes, el status y la forma del cuerpo no cambian. **Tabla:** una migración nueva, que solo avanza, renombra `communities` a `village_entries` y sus restricciones (`village_entries_pkey`, `village_entries_slug_key`, `village_entries_version_check`); `SLUG_KEY` sigue a la única, y un test nuevo aplica las migraciones anteriores, escribe una fila en `communities` y la encuentra como `VillageEntry` después de migrar, con su versión y el slug todavía único. La columna `owner_id` no cambia. **Variables y base:** `COMMUNITIES_STORE` y `COMMUNITIES_DATABASE_URL` pasan a `DIRECTORY_STORE` y `DIRECTORY_DATABASE_URL`, y el campo `communities_store` de `AppConfig`, a `directory_store`. `docker/postgres/init.sql` crea el usuario y la base `amenope`; cambian `docker-compose.yml`, `.env.example`, el `Dockerfile` y el job `docker` del CI. Las bases de prueba usan el prefijo `amenope_test_` (confirmado por el usuario). **Las bases de desarrollo se recrean con `docker compose down -v`.** Los tests cambiaron primero: 35 en rojo, 2 de ellos nuevos (23 de la ruta y los códigos: 19 de `apps/oasis/tests/villages_api.rs`, antes `communities_api.rs`, con el de la ruta vieja; 3 unitarios de `amenope-api`, que pasan a `…_directory_…`; y 1 de `amenope-api/tests`. 7 de la tabla, con el de la migración, que también fija los nombres de las tres restricciones. 5 de las variables). `there_is_no_route_to_list_communities` suma las rutas `/villages/*` a las `/communities/*`, sin rojo posible: ninguna de las dos tuvo ruta de listado. *(2027-01-01, revisión de arquitectura después del merge)* Los dos tests que solo fijan comportamiento (commit 8366209) se vieron fallar con una mutación, después revertida: con `village_entries_version_check` renombrada a `village_entries_version_chk` en la migración, falla `a_row_saved_before_the_rename_is_a_village_entry_after_it` en la aserción de los tres nombres; con un `GET /villages` temporal en `AmenopeApi::protected`, falla `there_is_no_route_to_list_communities` en el caso `/villages` (200 en vez de 404). Desde ahora, un commit `test(...)` que fija comportamiento dice en su mensaje qué mutación lo puso en rojo. El ejemplo `COMMUNITIES_SLUG_ALREADY_EXISTS` de `edge/http/src/problem.rs` viene de la plantilla y no se toca. Sin alias. La línea base sigue vacía | #117 |
| Coherencia después de ADR 0003 a 0006 | Reglas de trabajo y decisiones D34 a D42, con sus notas fechadas en ADR 0002 a 0006, el glosario de `docs/vision.md` y `docs/nombres.md`. Notas sin decisión en ADR 0003 (S3, S5, T2 y la tabla de la decisión 6), ADR 0004 (decisión 16) y ADR 0005 (D2). La prueba de JOSE pasa a la etapa 1, y la clave de firma de la village, a la etapa 2. Se suman los trabajos que faltaban. Se aclaran la fila de #100, «se hace» #5 y #6 en `docs/harness-adoption.md` y la cabecera de `docs/project-overview.md`. Se corrigen la tabla «Hecho», un enlace roto del archivo de la adopción y una pregunta abierta repetida. Solo documentación | #112 |
| Prueba de JOSE en Rust (punto 12, paso 1; D41) | Informe en `docs/spikes/jose.md`, con el código en un repositorio aparte, fuera del workspace. josekit 0.11 firma con EdDSA, cifra un JWE general con `ECDH-ES+A256KW` (X25519) y `A256GCM` para 100 destinatarios, separa una entrada solo con JSON, como agadir, y el destinatario la descifra aplanada y verifica la firma. Rechaza un `alg` o un `enc` fuera del juego, y el `enc` necesita una comprobación propia. jose-rs no cifra con ECDH para varios destinatarios y tiene un tope de 32. Medido: 29,0 KB por publicación y 8,1 KB por JWE aplanado, lo que confirma T9. Recomienda ese juego (con `alg` en la cabecera protegida), EdDSA para los tokens y `jsonwebtoken` 12 y josekit sobre aws-lc-rs. Solo documentación | #118 |
| Tokens asimétricos con `kid` y audiencia (punto 5; D45, D46, D47) | `POST /auth/authenticate` emite un token de acceso de RFC 9068: `RS256`, `typ` `at+jwt`, el `kid` de la clave activa y los claims de §2.2 (`iss`, `exp`, `aud`, `sub`, `client_id`, `iat` y `jti`, un UUID v4 por token), con `iss`, `aud` y `client_id` iguales a `OASIS_ISSUER_URL`. Las claves privadas RSA son los `.pem` de `OASIS_SIGNING_KEYS_DIR` (PKCS#8 o PKCS#1, sin cifrar; los demás archivos se ignoran), y el `kid` de cada una es su huella de RFC 7638, fijada en los tests con una calculada fuera de la biblioteca. `OASIS_ACTIVE_SIGNING_KEY_ID` elige la que firma. El servidor no arranca si falta una variable, si una clave tiene menos de 2048 bits (medidos en el módulo de la DER PKCS#1, con `simple_asn1`, porque aws-lc no abre una clave tan corta), si un `.pem` no es una clave privada RSA, si la misma clave está dos veces o si ninguna tiene el `kid` activo; en ese caso, el error lista los `kid` del directorio, que son públicos. El middleware toma la clave por el `kid` del token y exige `RS256`, `typ` `at+jwt` (o `application/at+jwt`, RFC 9068, §4), el `iss`, el `aud` y todos los claims: un token de una clave que sigue en el directorio pero ya no es la activa vale hasta su `exp` (rotación). `GET /.well-known/jwks.json`, sin autenticación, publica todas las claves públicas del directorio (`kty` `RSA`, `use` `sig`, `alg`, `kid`, `n` y `e`), por el caso de uso `ListVerificationKeys`, sin árbol A (`Result<…, Fault>`), y el método `verification_keys` del puerto `AccessTokenService`, con su caso en la batería de contrato. También rechaza un `nbf` futuro y un `crit` desconocido (RFC 7515, §4.1.11). `jsonwebtoken` pasa de la 9 a la 12, sin las features por defecto y con `use_pem` y `aws_lc_rs` (D46); ring sigue en el árbol por rustls (lettre). El job `docker` del CI genera una clave de usar y tirar, calcula su `kid` fuera del servidor, la monta como en producción, espera el `HEALTHCHECK` y comprueba que el JWKS publica ese `kid`: es la verificación de la imagen con aws-lc-sys que pedía D46. `docker/signing-keys/` (montado por `docker-compose.yml`) no se versiona y queda fuera del contexto de la imagen. Rojo: el test de `ListVerificationKeysHandler` falló antes de su implementación en el doble, y los del adaptador y de HTTP, que se escribieron junto con el código, se vieron fallar con mutaciones, después revertidas: sin la comprobación del `typ`, con el `alg` tomado de la cabecera, con un `kid` desconocido que cae en la clave activa, con solo la activa verificando, con el umbral en 1024 bits, sin `aud`, sin `iss`, sin la ruta del JWKS y con el JWKS de solo la activa, cada test correspondiente falla. *(Revisión de arquitectura, antes del merge)* También fallan con su mutación: `InvalidKeyFormat` tratado como token (debe ser `Fault`), una clave pública aceptada como privada, sin el rechazo de la clave repetida, sin `application/at+jwt`, sin `nbf`, cualquier archivo del directorio tomado como clave, un `OASIS_ISSUER_URL` con query, la lectura de `JWT_SECRET` y un handler de `ListVerificationKeys` que solo mapea la primera clave. La revisión también pidió que el caso de uso sin árbol A devuelva `Fault` en vez de un error vacío, que la respuesta se llame `ListVerificationKeysHttpResponse`, que `the_jwks_needs_no_token` exija el 200 y que el doble publique dos claves; está todo aplicado. Queda sin aplicar, por menor, que `kty` y `use` se fijen en la api mientras `alg` llega del adaptador: D45 fija RSA. **Contrato HTTP, cambio deliberado:** los tokens anteriores (HS256 con `JWT_SECRET`) dejan de valer, y un test lo fija. **Variables:** se suman `OASIS_SIGNING_KEYS_DIR`, `OASIS_ACTIVE_SIGNING_KEY_ID` y `OASIS_ISSUER_URL`, todas obligatorias; se retira `JWT_SECRET`; `JWT_EXPIRATION_TIME` se queda. **Tests de `apps/oasis/tests/` que cambian:** `common/mod.rs` (los helpers firman con RS256 y las claves de `apps/oasis/testdata/`, y `subject_of` verifica con la clave pública), `villages_api.rs` (`create_with_token_signed_by_another_secret_returns_401` pasa a `create_with_token_signed_by_a_key_outside_the_directory_returns_401`), y los nuevos `access_tokens_api.rs` (17: la forma del token, el JWKS y la verificación con él solo, el rechazo de `alg` `none`, de HS256, de HS256 firmado con la clave pública como secreto, con su `n`, su JWK o su PEM, de un `kid` desconocido o de otra clave, del `typ`, del `iss` y del `aud`, del formato anterior, y la rotación) y `startup.rs` (2: el binario sale con 1 sin la clave activa, listando los `kid`, y con una clave de 1024 bits). `auth_api.rs` no cambia: sus aserciones del token pasan por `subject_of`. La línea base sigue vacía | #121 |
| Robustez del outbox de `bizmoune` (pendientes de D48; D49) | **Fila ilegible:** `AccountOutboxRepository::claim_due` responde un `AccountOutboxClaim`, con los eventos que se leen y, aparte, los que no (`UnreadableAccountOutboxEntry`: el id y la causa, sin el dato). Después de entregar los legibles, el despachador aparta cada ilegible (`set_aside`, con la causa y el momento; borra el código sellado y no se vuelve a tomar) y solo entonces lo reporta como ilegible, una vez. Un `Fault` al apartar es de la pasada: el bucle lo reporta como falla del outbox, y el evento no se reporta como ilegible hasta que se aparta. En Postgres cada fila se reconstituye por su cuenta: solo es ilegible lo que no pasa sus value objects; un error al decodificar la fila es del esquema y sigue siendo `Fault` de todo `claim_due`. Un tipo de evento que esta versión no conoce no se toma (lo escribió una versión más nueva, en un despliegue escalonado): queda pendiente, con su código sellado. Migración `set_aside_account_outbox`: `set_aside_at`, `set_aside_cause`, procesado o apartado pero no los dos, y el `CHECK` del código sellado, que solo vive mientras el evento está pendiente. Tests de Postgres: email inválido, tipo desconocido, el ilegible cuenta en el `limit` y conserva su turno, el apartado con su causa y su momento, y los dos `CHECK` nuevos. **Base caída:** después de un `Fault` del outbox, el bucle espera `fault_wait` (1 s, el doble en cada fallo seguido, hasta `MAX_FAULT_WAIT`, 60 s) y vuelve a `POLL` cuando una pasada sale bien; test con el reloj de tokio en pausa, que también prueba que la caída siguiente empieza de nuevo en 1 s. **Purga:** `purge_processed(before)` borra lo procesado antes del corte, no lo pendiente ni lo apartado. El bucle purga al arrancar y cada `PURGE_EVERY` (1 hora) del `Clock`; un `Fault` de la purga se reporta y no frena la entrega. `mark_processed` recibe el momento (antes, `now()` de la base), para que la purga use el mismo reloj. `IDENTITY_OUTBOX_RETENTION_DAYS` (días enteros, opcional, 7 por defecto, 0 inválido). El adaptador en memoria y `FakeAccountAdapter` numeran con un contador: con `len() + 1`, una purga repetía ids. La batería suma 3 casos (apartado, purga con su corte, ids que no se repiten). Mutaciones que pusieron en rojo los tests nuevos: `fault_wait` constante, no reiniciar el contador de fallos, no apartar, reportar antes de apartar, purgar en cada pasada, purgar sin retención, volver a `len() + 1`, la purga con `<=`, `set_aside_at = now()` en Postgres y tomar los tipos desconocidos. Revisión de arquitectura aplicada, salvo apartar dentro de `claim_due` (se mantiene `set_aside`, ver D49). **De paso:** `rename_to_village_entries` de `amenope` comprueba sus tres restricciones por nombre: PostgreSQL 18 también lista los `NOT NULL` en `pg_constraint`. | #123 |
| Eventos de dominio con outbox, primer uso en `bizmoune` (punto 5; D48; cierra D32) | `Account` registra `AccountEvent::VerificationCodeIssued` (id, email, código sellado y momento de emisión) en `create` y en `renew_code`, y lo expone con `pending_events()`. `AccountRepository` guarda la cuenta y sus eventos en una transacción, en la tabla `account_outbox` de la base `bizmoune` (migración `create_account_outbox`); el adaptador en memoria y `FakeAccountAdapter`, bajo el mismo `Mutex`. Puerto `AccountOutboxRepository` (`claim_due` con turno y `FOR UPDATE SKIP LOCKED`, `mark_processed`, `schedule_retry`), con su batería de 12 casos (cuenta y evento juntos o ninguno, turnos, reintentos, procesado que no vuelve) en memoria y en Postgres, más dos tests de Postgres con un trigger que rechaza el evento. Puerto `VerificationCodeSealingService` con su batería, el doble `FixedVerificationCodeSealingAdapter` y `AesGcmVerificationCodeSealingAdapter` (AES-256-GCM de aws-lc-rs, clave derivada con HKDF-SHA256 de `IDENTITY_OUTBOX_KEY`, nonce aleatorio, id de la cuenta en los datos autenticados). `IssueVerificationCodeWorkflow` sella el código; el código en claro no sale del workflow. Puerto de entrada `AccountEventSubscriber` y `DeliverVerificationCodeSubscriber`, que abre el sello y entrega, salvo un evento vencido (`VerificationCodeIssued::is_expired`, más de `CODE_LIFETIME`), que termina sin entregar. `OutboxAccountEventDispatcher` en la infraestructura: toma lotes de 10 con un turno de 6 minutos, da a los suscriptores 30 s por evento (`EVENT_TIMEOUT`; pasado el plazo, el evento falla), así que el turno cubre la pasada entera, entrega a cada suscriptor al menos una vez, marca procesado (lo que borra el código sellado) o reprograma con espera creciente (1 s, el doble en cada fallo, hasta 300 s) y reporta el `Fault`. Marcar o reprogramar un evento ya procesado responde `Ok` sin cambiarlo (otra instancia pudo adelantarse), en los tres adaptadores y en la batería. Los handlers de alta y de reenvío ya no entregan ni reportan: se cierra la desviación de D32 y la exención `hex_4_event_subscribers_are_named_and_placed` (la borró el agente cuando el test lo pidió, con permiso del usuario). `oasis::serve` corre el despachador junto al servidor y, con SIGTERM o SIGINT (`shutdown_signal`), deja de aceptar conexiones, termina las peticiones en curso y el evento en curso, y sale. Si el despachador termina solo mientras sirve (un pánico), el servidor se detiene igual y `serve` falla: el proceso sale con 1. `IDENTITY_OUTBOX_KEY` es obligatoria, de 32 bytes o más y distinta de `VERIFICATION_CODE_KEY`: sin ella, el servidor no arranca. **Contrato HTTP, deliberado:** el alta y el reenvío responden sin haber entregado, y el reenvío responde 202 aunque el SMTP esté caído (antes, 500; reemplaza la decisión de 2b). | #122 |

CI hoy: los jobs `rust` (fmt, clippy y tests), `rust-containers` (baterías
contra Postgres y pruebas del adaptador SMTP contra Mailpit) y `docker`
(imagen, `HEALTHCHECK` y, desde el punto 5, el JWKS con una clave montada), y `publish`, que solo corre en `main` y en los tags `v*`
(publicación en GHCR, `publish.yml`).

## Pendiente, en orden

**Las cinco etapas del MVP** (ADR 0004, decisión 16, con la etapa 5 de ADR
0005). El criterio de éxito: tres pillars (`communication`, `governance` y
`organization`) interactúan sin que ninguno conozca a los otros.
`governance` cambia cómo se comporta `communication`, y lo decide según los
grupos que define `organization` (por ejemplo, en un canal solo publican los
miembros de un equipo). Se cumple al final de la etapa 4, con `crossroads`
interno (etapa 3) como mecanismo. **Si hay que recortar,** la etapa 3 ya es
utilizable, y el MVP puede terminar en la etapa 4, sin la etapa 5. `economy`
y `baobab` (el canal común entre villages) quedan fuera del MVP.

**Antes de la etapa 1 van los renombres** R1 a R5 (ADR 0006, ver
«Renombres»). R1 y R2 ya están hechos. *(2027-01-01)* R5 espera la revisión de
marca y de dominio de Meseret, que hace el usuario (D42).

| Etapa | Resultado | Puntos de esta lista |
|---|---|---|
| 1 | Lo que ADR 0003 pone primero: la prueba corta de JOSE en Rust (ADR 0005, D8; *(2027-01-01)* antes de los tokens, D41), tokens asimétricos, eventos con outbox, frontera de datos y preparación para producción | 2, 4, 5 y 12 (paso 1) |
| 2 | `oasis` y `village`: entrar (los dos logins) y ser miembro. *(2027-01-01)* Suma la clave de firma de la village (D36), la documentación para quien opera una village y, antes de abrir el `oasis` a terceros, la privacidad y las obligaciones legales. Termina en el hito de «Reglas de trabajo» | 6, 9 y 13 |
| 3 | `pillar-contract`, `pillar-sdk`, `mason`, `quarry` con el `SignedIndex`, elección de pillars al inicializar, `crossroads` interno, y `communication` con una gemstone básica | 10 y 12 (paso 2) |
| 4 | Diseño de roles y gobernanza; después, `governance` con una gemstone básica y, al final, `organization` con una gemstone muy básica | 11 |
| 5 | Comunicación con otras villages: claves, relaciones e invitación por enlace; `agadir` con mensajes dirigidos; publicaciones (ADR 0005) | 12 (pasos 3 a 5) |

Los puntos 7 (dependiente del despliegue) y 8 (limpieza) no son de una etapa.

### Renombres (ADR 0006). Antes de las funcionalidades nuevas

Cinco trabajos, **un PR por trabajo**, en este orden. *(2027-01-01)* R3 va en dos PRs: R3 renombra el contexto sin tocar el contrato, y R3b cambia el contrato, la base y el HMAC. R4 también: R4 renombra el contexto, y R4b cambia el contrato, la tabla, las variables y la base. Cada uno deja el CI en
verde y **sin alias** de los nombres antiguos. Los nombres salen de
[`docs/nombres.md`](nombres.md). Las migraciones ya aplicadas no se
renombran ni se editan. Los contextos y aplicaciones que todavía no existen
(`footpath`, `agadir`, `baobab`, `ochre`, `gatehouse`, `crossroads`,
`apps/village`) nacen con su nombre nuevo y no son parte de estos trabajos.

**El orden se comprobó contra el código** (2026-12-31, sobre `306e21e`):
ninguna dependencia lo cambia. R1 toca solo tipos de `iam-application` y su
traducción en `iam-api`; R2, solo la aplicación y su imagen; R3b cambia
también los dos códigos `IAM_*` de `communities-api`, que R4 mueve después
con el resto del contexto. R5 va al final porque depende de que el usuario
renombre el repositorio.

**Riesgos comunes a R3 y R4:**

- **`per_1_persistence_crates_have_an_adr` lee el campo `Contextos` de la
  cabecera del ADR, no el nombre del archivo.** Busca un ADR vigente con
  `Tema` persistencia que nombre el contexto del crate con driver. Hoy ADR
  0001 dice `` `iam` `` y ADR 0002, `` `communities` ``. Al mover
  `contexts/iam` a `contexts/bizmoune`, el test falla si ningún ADR de
  persistencia vigente nombra `` `bizmoune` ``, y lo mismo con `amenope`.
  Que el archivo se llame `0001-persistencia-iam.md` no importa. Hay dos
  salidas, y la elige el usuario en cada PR: sumar el nombre nuevo a
  `Contextos` con una nota fechada (la plantilla del harness solo admite
  cambiar «Estado» y «Reemplazado por» en un ADR aceptado, así que es otra
  desviación para la propuesta de reemplazo parcial), o escribir un ADR de
  persistencia nuevo que reemplace al viejo. Para `amenope`, ADR 0003 ya
  prevé que 0002 pase a «Reemplazado» cuando se escriba el ADR de
  persistencia del directorio. *(2027-01-01)* **Decidido (D42):** R3 y R4
  suman el nombre nuevo a `Contextos` de ADR 0001 y 0002 con una nota
  fechada, sin ADR nuevo. El ADR de persistencia de `amenope` sigue en la
  reestructuración (punto 6).
- **Rutas en la línea base o en las exenciones.** Hoy `baseline.txt` está
  vacía y `material-exempt.txt` no tiene rutas con los nombres antiguos
  (comprobado el 2026-12-31). Si el renombre hace aparecer una, o si una
  exención deja de coincidir, **la edita solo el usuario**: el PR se detiene
  y avisa.
- **`ci.yml` busca paquetes por nombre.** El job `rust-containers` exige con
  `grep -qx` los paquetes `iam-infrastructure-postgres`,
  `communities-infrastructure-postgres` e `iam-infrastructure-smtp`, y el job
  `docker` pasa `IAM_STORE` y `COMMUNITIES_STORE`. Cada PR los cambia.
  *(2027-01-01)* R3 cambió los dos de `iam`, que ahora son
  `bizmoune-infrastructure-postgres` y `bizmoune-infrastructure-smtp`;
  `IAM_STORE` cambió en R3b, y ahora es `IDENTITY_STORE`. R4 cambió el de
  `communities`, que ahora es `amenope-infrastructure-postgres`;
  `COMMUNITIES_STORE` cambió en R4b, y ahora es `DIRECTORY_STORE`.
- **La base y su usuario.** `docker/postgres/init.sql` crea los roles y las
  bases `iam` y `communities`, y solo corre al crear el volumen. No hay
  ningún despliegue con datos, así que las bases se recrean
  (`docker compose down -v`) en vez de migrarse. El servicio de Postgres del
  CI también. *(2027-01-01)* R3b cambió `iam` por `bizmoune` en
  `init.sql`; R4b cambió `communities` por `amenope`. El servicio de Postgres del CI no usa
  `init.sql`: cada batería crea sus bases con su prefijo (`bizmoune_test_`,
  `amenope_test_` desde R4b), así que no hubo que cambiarlo.
- **Cambios de contrato.** Los códigos de error, las variables y la ruta de
  R4 cambian. No hay clientes externos todavía: conviene hacerlo antes.

| Orden | Trabajo | Qué incluye | Riesgos propios | Contrato |
|---|---|---|---|---|
| R1 | ~~**Errores internos**~~ *Hecho en #111 (ver «Hecho»).* | `LoginFailed` → `SignInFailed`, `InvalidVerification` → `WrongVerificationCode` y `CannotAuthenticate` → `AuthenticationNotAllowed`, **solo el error de aplicación**: el `CannotAuthenticate` del dominio se queda. Archivos, handlers, la traducción en `iam-api` y los tests. Reemplaza el punto 8 #5 | Cada error vivía en un archivo con su nombre (`errors/login_failed.rs`, `errors/invalid_verification.rs`, `errors/cannot_authenticate.rs`): se renombraron con el tipo, y `tools/architecture` siguió en verde. D25 y «Aceptado» de `docs/harness-adoption.md` nombran `InvalidVerification` como historia, y no se editan | No cambia: los `code` siguen siendo `IAM_*` hasta R3 |
| R2 | ~~**Aplicación**~~ *Hecho en #113 (ver «Hecho»).* | `apps/server` (paquete `app`) → `apps/oasis` (paquete `oasis`), con el `Dockerfile` (`--package`, `--bin`, la ruta del binario, `HEALTHCHECK` y `ENTRYPOINT`), el job `docker` del CI y la documentación que describe la imagen. *(2027-01-01)* El binario y el servicio de `docker-compose.yml` pasan de `app` a `oasis` (D42). Reemplaza el punto 8 #6. **La imagen publicada no cambia todavía** | ~~El nombre del binario y el del servicio de compose no están en el registro.~~ *(2027-01-01)* Decididos y registrados (D42). El fixture de `tools/architecture` nombra `apps/server`, y no se toca | No cambia |
| R3 | ~~**`iam` → `bizmoune`, sin el contrato**~~ *Hecho en #114 (ver «Hecho»).* | Directorio, crates (`bizmoune-*`) con su `description` (principio 7 de ADR 0006), tipos (`BizmouneApi`, `BizmouneRateLimits`, `BizmouneAdapters`), el módulo del composition root, el CI, la documentación vigente y la nota en `Contextos` de ADR 0001 (D42) | `per_1` y ADR 0001 (ver arriba). `apps/oasis/tests/common/mod.rs` cambió más que los `use` (el tipo de los adaptadores y el campo de los límites), y el usuario lo aprobó | No cambia |
| R3b | ~~**Contrato, base y HMAC de `bizmoune`**~~ *Hecho en #115 (ver «Hecho»).* | La base y el usuario `iam` → `bizmoune` (`docker/postgres/init.sql`, `docker-compose.yml`, `.env.example`, el prefijo `iam_test_` de las bases de prueba), los códigos `IAM_*` → `IDENTITY_*` (incluidos los dos que hoy define `communities-api`) y las variables `IDENTITY_STORE` e `IDENTITY_DATABASE_URL`, con el campo `iam_store` de `AppConfig`. *(2027-01-01)* También (D39 y D42): las claves de los límites pasan de `iam:` a `identity:`; el código de `WrongVerificationCode` pasa a `IDENTITY_WRONG_VERIFICATION_CODE`; y el prefijo de dominio del HMAC del código de verificación (`kumenity:iam:verification-code:v2:`) pasa a empezar con `meseret:`, con versión `v3` y un vector de prueba nuevo calculado con `openssl` | **Las claves de los límites de frecuencia** empiezan con `iam:` (`iam:{ruta}:ip:…`, `iam:authenticate:identifier:…`, `iam:resend:account:…`) en `bizmoune-api` y en `apps/oasis/tests/common`, y un test fija que cada ruta tenga su contador. **El HMAC:** cambiar el prefijo cambia todos los digests e invalida los códigos pendientes (hoy no hay usuarios), y el vector fijado en `hmac_verification_code_hashing.rs` se recalcula. El segmento del contexto dentro del prefijo (hoy `iam`) se confirma con el usuario en el PR. **La base:** el volumen se recrea (`docker compose down -v`), como dice «La base y su usuario» | **Modifica** los `code` de todos los errores de `/auth/*` y de los dos de `POST /communities/create`, y las variables `IAM_STORE` e `IAM_DATABASE_URL` |
| R4 | ~~**`communities` → `amenope`, sin el contrato**~~ *Hecho en #116 (ver «Hecho»).* | Directorio, crates (`amenope-*`) con su `description` (D39), tipos (`Community` → `VillageEntry`, `CommunityId` → `VillageId`, `OwnerId` → `RegistrantId`, `CreateCommunity` → `RegisterVillage` y los demás de `docs/nombres.md`), adaptadores (`{Tecnología}VillageEntryAdapter`), el módulo del composition root, el CI, la documentación vigente y la nota en `Contextos` de ADR 0002 (D42). Los datos nuevos del directorio (dominio, claves, dirección de entrega) siguen en la reestructuración (punto 6) | `per_1` y ADR 0002 (ver arriba) | No cambia |
| R4b | ~~**Contrato, tabla, variables y base de `amenope`**~~ *Hecho en #117 (ver «Hecho»).* | La ruta `POST /communities/create` → `POST /villages/register`; los códigos `COMMUNITIES_*` → `DIRECTORY_*`: *(2027-01-01)* `DIRECTORY_INVALID_VILLAGE_SLUG`, `DIRECTORY_INVALID_VILLAGE_NAME` y `DIRECTORY_SLUG_ALREADY_EXISTS` (prefijo y sufijo, confirmado por el usuario; se registran en `docs/nombres.md` en R4b); la tabla `communities` → `village_entries` con una migración nueva; las variables `DIRECTORY_STORE` y `DIRECTORY_DATABASE_URL`, con el campo `communities_store` de `AppConfig` → `directory_store`; la base y el usuario `communities` → `amenope` (`docker/postgres/init.sql`, `docker-compose.yml`, `.env.example`, el `Dockerfile` y el job `docker` del CI), y el prefijo `communities_test_` → `amenope_test_` (confirmado por el usuario). El status de la respuesta y la forma del cuerpo no cambian | **La tabla cambia con una migración nueva**, sin editar las aplicadas. El adaptador traduce las restricciones únicas por su nombre: si la migración renombra la tabla, revisar que los nombres de las restricciones que busca sigan coincidiendo (o renombrarlas en la misma migración). El punto 4 («Límite de frecuencia en `POST /communities/create`») pasa a la ruta nueva. **La base:** el volumen se recrea (`docker compose down -v`) | **Modifica** la ruta, sus `code` y las variables `COMMUNITIES_STORE` y `COMMUNITIES_DATABASE_URL` |
| R5 | **Producto → `meseret`** | El repositorio, las imágenes y las referencias que queden a `kumenity` en configuración y CI. *(2027-01-01)* También lo que ve el usuario (D39): el asunto y el cuerpo del correo del código de verificación, que dicen «Kumenity» (`smtp_verification_code_delivery.rs`), y los ejemplos de `SMTP_FROM` en `.env.example`, `docker-compose.yml` y los tests de la configuración SMTP. **El repositorio lo renombra el usuario en GitHub** | **Espera la revisión de marca y de dominio de Meseret** (D42), un trabajo del usuario: renombrar con un nombre sin revisar es retrabajo. **Antes del renombre:** `publish.yml` publica `ghcr.io/kumelemuel/kumenity-backend-rust` y pone ese nombre en `org.opencontainers.image.title`; pasa a `meseret-oasis` (las imágenes `meseret-village` y `meseret-agadir` llegan con sus aplicaciones). Las etiquetas locales `kumenity-backend:ci` (job `docker`) y `kumenity-backend:dev` (`docker-compose.yml`), y los enlaces de la documentación. **Después:** GitHub redirige la URL vieja, pero hay que actualizar el remoto local y comprobar que el ruleset `main` y sus tres checks sigan activos. La imagen nueva es otro paquete de GHCR, que nace privado: si se quiere pública, la cambia el usuario. La vieja queda como está. **npm:** ya existe un paquete `meseret`, así que los paquetes de los frontends necesitan un prefijo, que se decide aparte | No cambia la API. Cambia el nombre de la imagen publicada |

### 1. Protección de `main`. Resuelto

El ruleset `main` existe desde el 2026-12-22 (id 30242646, activo). Exige los
tres checks, `rust`, `rust-containers` y `docker`, con la rama al día con
`main`, y además PR con merge commit, sin borrar la rama ni push no
fast-forward. Verificado con la API de GitHub el 2026-12-24 (#105). La
consulta anterior, la que no encontró ningún ruleset, es del mismo día en que
se creó. No queda nada pendiente aquí.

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

Seis trabajos, todos hechos y en «Hecho»: el 1 (#97), el 2 (2a en #98, 2b
en #99), el 3 (#100), el 4 (#101), el 5 (#102) y el 6 (#104). Antes del primer
despliegue queda elegir su destino (ver «Decisiones diferidas»). Cada uno va en su propio PR (o en
varios, si pasa de M). Tamaños como en la adopción: XS (<50 líneas), S (<200), M (<500)
y L (>500).

| Orden | Trabajo | Decisiones | «Se hace» | Tamaño | Contrato HTTP |
|---|---|---|---|---|---|
| 1 | ~~Concurrencia optimista en `save`~~ **Hecho (#97)** | D26 | parte de #12 | M | No cambia |
| 2 | ~~Entrega del código y reenvío~~ **Hecho (2a #98, 2b #99)** | D23, D31 | #13 | L (dos PRs de M) | **Agregó** el endpoint de reenvío (2b) |
| 3 | ~~Código con HMAC, vencimiento e intentos~~ **Hecho (#100)** | D24, D25, D29 | #12 | M | **Modificó** `/auth/verify` (D29, deliberado) |
| 4 | ~~Límite de frecuencia~~ **Hecho (#101)** | D27, D30, D31 | #11 | M | **Agregó** el 429 a cuatro endpoints existentes |
| 5 | ~~Publicación de la imagen en GHCR~~ **Hecho (#102)** | D28 | — | S | No cambia |
| 6 | ~~Usernames con caracteres latinos explícitos y clave plegada solo con std~~ **Hecho (#104)** | D33 | — | S | **Modificó** `register`, `identify` y `authenticate` (D33, deliberado; ver abajo) |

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

- **El trabajo 6 (D33, #104)** cambió `Username::key()`, y la clave del
  límite por identificador de `authenticate` la siguió sola, porque
  `Username::lookup_key` usa `key()`. Lo fija
  `the_sixth_authenticate_for_the_composed_and_decomposed_forms_of_a_username_returns_429`:
  «Ána» compuesta y descompuesta agotan el mismo límite. Un identificador
  que no es un username válido sigue contando por su texto recortado y en
  minúsculas, sin componer.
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

#### 6. Usernames con caracteres latinos explícitos y clave plegada solo con std (D33). Hecho en #104

Lo que quedó está en «Hecho». Para lo que sigue:

- **Migración de los datos guardados.** La clave se calcula en el dominio,
  nunca en la base, así que una migración SQL no puede recalcularla. Una
  fila con «ß» o con un acento descompuesto queda con una clave vieja
  (`straße` frente a `strasse`), y una fila con un carácter fuera del
  conjunto ya no es un username válido: las dos pasan a ser `Fault` al
  leerlas (`an_invalid_username_is_a_fault` y
  `a_username_key_that_no_longer_matches_the_username_is_a_fault`). Una fila
  compuesta, dentro del conjunto y sin «ß», conserva su clave. Sin usuarios
  reales, alcanza con vaciar las bases de desarrollo
  (`docker compose down -v`).
- **Latin Extended-A (U+0100–U+017F) queda fuera** («č», «ł», «ő»), en
  «Decisiones diferidas». Agregarlo pide listar sus letras una a una (sin
  «ĳ», «ŀ», «ŉ» ni «ſ»), sumar sus acentos a `COMPOSITIONS` (carón, ogonek,
  doble agudo, macrón, breve), ampliar la tabla del test exhaustivo y
  revisar que la equivalencia con NFKC_Casefold se siga cumpliendo.
- **Los nombres en otros alfabetos** irían en un nombre para mostrar aparte,
  sin uso como identidad. No está planificado.

**Cambios de contrato HTTP (deliberados), como quedaron:**

| Endpoint | Caso | Antes | Con D33 |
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

### 4. Preparación para producción, independiente del despliegue

Valen para cualquier destino. Salen de `docs/project-overview.md` (§4, §5 y
§6). Cada uno va en su propio PR, en cualquier orden.

| Trabajo | Por qué | Tamaño | Contrato HTTP |
|---|---|---|---|
| Largo máximo de la contraseña | Argon2 procesa la contraseña entera. Sin tope, una contraseña de megabytes cuesta CPU en `register` y en `authenticate`,. Los límites de frecuencia acotan cuántos intentos llegan, no cuánto cuesta cada uno | XS | **Modifica** `register` (400 sobre el tope). En `authenticate`, una contraseña sobre el tope tiene que responder como una incorrecta (D6) |
| ~~Rechazar `VERIFICATION_CODE_KEY` igual a `JWT_SECRET`~~ *(2027-01-01)* **Sin objeto** (#121): `JWT_SECRET` desapareció con los tokens asimétricos | Las docs piden claves distintas, pero el servidor arranca con las dos iguales. Que la configuración falle al arrancar. Deja de hacer falta cuando los tokens sean asimétricos (punto 5): `JWT_SECRET` desaparece | XS | No cambia |
| Límite de frecuencia en `POST /villages/register` (antes `POST /communities/create`, R4b) | Es la única ruta que escribe sin límite. Por cuenta autenticada, con el limitador de D31 | S | **Agrega** el 429 |
| ~~Apagado ordenado con SIGTERM~~ *(2027-01-01)* **Hecho** con el outbox (#122; D48) | El binario es PID 1 y no maneja la señal: `docker stop` espera el plazo y lo mata con SIGKILL, cortando las peticiones en curso (deducido, sin probar). `with_graceful_shutdown` con SIGTERM y SIGINT | S | No cambia |
| Chequeos de vida y de disponibilidad separados | `/health` responde 200 aunque la base esté caída. Vida sin dependencias (el `HEALTHCHECK` de la imagen) y disponibilidad que consulte las dos bases, para que el balanceador deje de mandar tráfico sin reiniciar el proceso. *(2027-01-01)* **La ruta nueva necesita un nombre**, que se discute con el usuario antes del PR (regla de nombres): pendiente | S | **Agrega** la ruta de disponibilidad |
| Registro de peticiones estructurado | `TraceLayer` está montado, pero falta `tracing-subscriber` en el workspace: no hay registro de peticiones y los fallos salen como texto en stderr. Un subscriber JSON con método, ruta, estado y duración, sin datos personales (ERR-4) | S | No cambia |

### 5. Lo que sirve en cualquier escenario (ADR 0003, decisión 8)

Valen con cualquier modelo (M1, M2 o M5) y van antes de la reestructuración,
junto con los puntos 2 y 4. Todavía sin desglosar ni estimar.
*(2027-01-01)* La prueba de JOSE va primero (D41).

| Trabajo | Por qué | Contrato HTTP |
|---|---|---|
| ~~Prueba corta de JOSE en Rust (el paso 1 del punto 12)~~ *(2027-01-01)* **Hecha** (#118, `docs/spikes/jose.md`) | *(2027-01-01, D41)* Sale de la etapa 2. `jsonwebtoken` firma pero no cifra: si la prueba elige otra biblioteca o curva para los sobres, elegir antes el algoritmo de los tokens deja dos pilas de JOSE. De su resultado salen el juego de los sobres y la elección de EdDSA o RS256 | No cambia |
| ~~Tokens asimétricos con `kid` y audiencia~~ *(2027-01-01)* **Hechos** (#121; D47) | Reemplazan al HS256 con `JWT_SECRET`: rotar la clave sin cortar sesiones y que un tercero verifique sin poder emitir. Pide decidir EdDSA o RS256 («Decisiones abiertas»), después de la prueba de JOSE. *(2027-01-01)* Decidido: `RS256` con el perfil de RFC 9068 para los tokens de acceso (D45), con `jsonwebtoken` actualizado de la 9 a una versión con el backend `aws_lc_rs` (D46). Decide el tamaño de la clave RSA (al menos 2048 bits). El test de `authenticate` afirma `alg` `RS256`, `typ` `at+jwt`, `kid` y los claims de RFC 9068, §2.2 (`iss`, `exp`, `aud`, `sub`, `client_id`, `iat` y `jti`), y el del middleware rechaza un `alg` distinto | **Modifica** el token de `authenticate` y su verificación en las rutas protegidas |
| Eventos de dominio y outbox. *(2027-01-01)* **Primer uso hecho** (#122; D48): el outbox de `bizmoune` y la entrega del código. Queda el `OasisOutbox` hacia las villages y los eventos hacia `footpath`, con el contrato de los eventos entre contextos («Decisiones abiertas») | Con ADR 0003 el outbox deja de ser opcional: la propagación de cambios de contacto y de bajas a las villages tiene que llegar aunque la village esté caída (el `OasisOutbox`). Con ADR 0006, también lleva los eventos entre `bizmoune` y `footpath`. Activa el disparador de D32: la entrega del código pasa a un suscriptor del outbox y se cierra esa desviación | No cambia, salvo que la entrega del código deja de ocurrir dentro de la petición |
| La village como frontera explícita de los datos | Todo dato que pertenece a una village se guarda bajo su identificador y fuera de `bizmoune`, y ninguna consulta cruza villages | No cambia: es una regla para los datos nuevos |

### 6. Reestructuración en `oasis` y `village` (ADR 0003 y 0006). Trabajo grande, sin desglosar

Divide el servidor actual en dos productos, como deciden ADR 0003 y ADR
0006: el `oasis` (`bizmoune` como proveedor OIDC, con los consentimientos y
la `OasisSession`; `amenope`, con los datos nuevos del directorio; y
`footpath`, nuevo) y la `village` (`gatehouse`, con el `OidcClient`,
`OasisSignIn`, `LocalSignIn` y la `VillageSession`, y `ochre`), con el
`oasis-protocol` entre los dos y dos imágenes. La forma del monorepo está en
la decisión 7 de ADR 0003, con su nota de ADR 0006 (`apps/oasis` y
`apps/village`). Se desglosa en un PR propio, con las decisiones abiertas de
ADR 0003, y antes de abrir el `oasis` a terceros tiene que aprobar la suite
de conformidad de OpenID. Incluye los ADR de persistencia de `amenope` (si
R4 no lo escribió), `footpath`, `ochre` y `gatehouse`, y pasar ADR 0002 a
«Reemplazado». Tamaño: L, en muchos PRs. Va después del punto 5 y de los
renombres R1 a R5.

*(2027-01-01)* Lo que ya se sabe que entra, además:

- **`footpath` como índice privado de cada persona** (D34), no como
  directorio de personas ni como copia de la membresía.
- **`OasisSignIn` con el flujo de código y PKCE**, con autenticación
  silenciosa si hay una `OasisSession` abierta (D35).
- **La clave de firma de la village** (D36, antes en el paso 3 del punto
  12): la village genera su par de claves de firma al inicializarse, lo
  incluye en su respaldo y registra la clave pública en `amenope`, porque la
  necesita su `OidcClient` para `private_key_jwt`.
- **`LocalSignIn` respeta el `LastKnownAccountStatus`** (D37).
- **La batería de contrato del `oasis-protocol`**, que corre contra la
  versión actual y la anterior (ADR 0003, «Lo que queda obligado»).
- **Documentación de instalación y operación para quien opera una village**
  (ADR 0003, supuesto S5 y consecuencias): dominio con TLS, el SMTP propio
  de `LocalSignIn`, la base y sus respaldos, y el respaldo de las claves de
  la village (ADR 0005, D9).
- **Los nombres que pide la etapa, en lote** (ver «Reglas de trabajo»):
  entre ellos, el del papel de quien opera la village (D40) y los de
  «Nombres pendientes de ADR 0006».

### 7. Dependiente del despliegue

Se resuelven después de elegir el destino (ver «Decisiones diferidas»),
porque la respuesta depende de él.

| Trabajo | Por qué | Depende de | Tamaño |
|---|---|---|---|
| Límites compartidos entre instancias | Cada instancia cuenta por su lado: con N instancias, cada límite se multiplica por N | Cuántas instancias corren y qué almacén hay (Redis, Postgres). Abre la decisión diferida sobre dónde vive el almacén (D31) | M |
| La IP detrás del balanceador | Con `RATE_LIMIT_TRUSTED_PROXY_HOPS=0` detrás de un balanceador, todos los clientes comparten su IP y los límites por IP se vuelven globales | Cuántos saltos de proxy pone el destino y qué cabecera escribe | XS (configuración y su verificación) |
| Migraciones en dos fases para despliegues graduales | Cada instancia migra al arrancar, y hay migraciones que borran columnas: en un despliegue gradual, las instancias viejas fallan contra el esquema nuevo. Expandir primero y contraer en una versión posterior, y decidir si la migración corre al arrancar o en un paso aparte | Si el destino hace despliegues graduales | S |
| Métricas | Los disparadores de los ADRs suponen métricas que hoy no existen | Qué recolector ofrece el destino (Prometheus, OpenTelemetry) | M |
| Alta disponibilidad de Postgres | Una sola instancia aloja las dos bases: es el punto único de falla de los dos contextos. Respaldos, réplica y conmutación | Base administrada o propia | Sin código; operación |
| *(2027-01-01)* Pool de Postgres configurable | `PgPoolOptions::new()` sin opciones: rigen los valores por defecto de sqlx, con dos pools por instancia contra la misma instancia de Postgres (`docs/project-overview.md`, §6.1) | Cuántas instancias corren y el `max_connections` de la base | S |
| *(2027-01-01)* Bases y usuarios fuera de compose | Hoy las crea `docker/postgres/init.sql`, que solo corre al crear el volumen de compose y tiene contraseñas de desarrollo | Base administrada o propia | S (script u operación) |
| *(2027-01-01)* Respaldos de Postgres | No hay respaldos, PITR ni restauración probada. Con ADR 0003, son del `oasis`: las villages hacen los suyos (punto 6, documentación para quien opera una village) | Base administrada o propia | Sin código; operación |
| *(2027-01-01)* TLS | El servidor no termina TLS | Si lo termina un proxy del destino o el propio servidor | XS a S |
| *(2027-01-01)* CORS | No hay CORS: hace falta cuando las páginas web del `oasis` o un frontend llamen a la API desde otro origen | Los orígenes del destino y de los frontends | S |

### 8. Limpieza, en cualquier momento

| # «se hace» | Trabajo | Tamaño |
|---|---|---|
| 2 | Corregir el motivo de la exención de `err_1_…`: debe decir «(ERR-3.4, ERR-3.5)». Lo hace el usuario, a mano. | XS |
| 3 | Un test que exija que `catch_panics` vaya por dentro de `TraceLayer` (TDD-1.10). | S |
| 4 | Que `truncated_hash_is_a_fault` no dependa del largo del hash de Argon2 (TDD-2.12). | XS |
| 5 | ~~Renombrar la hoja `InvalidVerification` a `WrongVerificationCode`.~~ *(2026-12-31)* Lo reemplaza R1 («Renombres»), que renombra también `LoginFailed` y `CannotAuthenticate`. Hecho en #111. | XS |
| 6 | ~~Renombrar el paquete `app` a `server`.~~ *(2026-12-31)* Queda sin efecto, para no renombrar dos veces: lo reemplaza R2 (`apps/oasis`, paquete `oasis`). Hecho en #113. | XS |
| 7 | Las features de `tokio` en `bizmoune-infrastructure` (antes `iam-infrastructure`, R3), `amenope-api` (antes `communities-api`, R4) y `apps/oasis` (hoy `full`). | S |

### 9. Siguiente funcionalidad del dominio

- **`Membership`, en `ochre`, después de la reestructuración (punto 6).** Ya
  no va en `communities` (ADR 0003, decisión 4): `ochre` es un contexto de
  `foundation`, con su propio ADR de persistencia. Al diseñarlo se resuelve
  la tensión T2 de ADR 0002 (el contador de miembros contra la contención),
  que pasa a la village. La solicitud de membresía empieza en el `oasis`
  (`footpath`) y se completa en la village, con sus reglas (ADR 0006).
- **Sesiones o tokens de refresco** en `bizmoune`. *(2026-12-24)* Se revisan
  con ADR 0003: el `oasis` necesita su propia sesión (`OasisSession`) y los
  códigos de autorización, y la `VillageSession` vive en la village
  (`gatehouse`). Entran en el desglose de la reestructuración.

### 10. Pillars: `pillar-contract`, `pillar-sdk`, `mason` y `communication` (ADR 0004, etapa 3). Sin desglosar

Va después del punto 9. Abre los repositorios `meseret-open-pillars` y
`meseret-private-pillars` (decisión 13). Todavía sin desglosar ni estimar.

| Trabajo | Qué incluye |
|---|---|
| Verificación de las reglas de pillars y gemstones | Tests para las reglas de las decisiones 2 y 3: `unsafe` solo en `mason` y en la frontera del `pillar-sdk`, contrato sin tipos de axum ni de sqlx, mensajes serializables y versionados, capacidades declaradas. Hoy no existen en `tools/architecture`, y un test nuevo ahí rompe la copia fiel. Lo que un test estático no ve queda a cargo de `architecture-reviewer`. Ver «Decisiones abiertas» |
| Propuesta a ai-harness: precisar PER-1 | Una base por contexto se precisa en propiedad (de la gemstone), motor (lo declara la gemstone) y ubicación (la decide la plataforma). ADR 0004 la registra como excepción mientras tanto |
| `pillar-contract` y `pillar-sdk` | Frontera de ABI de C, mensajes versionados, runtime propio en cada pillar y `panic!` atrapado. `EventMessage`, `LocalQuery` y `CommandMessage`; autorización con tres respuestas; políticas gobernables; descripción de la interfaz. Contrato 0.x |
| `mason` y ciclo de vida | `install`, `uninstall`, `activate` y `deactivate`; una base por pillar (`pillar_<nombre>`) y un esquema por gemstone; migraciones de `foundation` para las gemstones `pillar_database`; dependencias y `CompatibilityMatrix` calculadas de los `pillar-manifest`; arrancar sin un pillar incompatible o perdido. `own_database` se rechaza con un mensaje claro |
| Reparto de mensajes en `foundation`: `crossroads` interno | Es el paso 2 del punto 12. Va antes de `communication`, porque sus gemstones ya hablan por `crossroads` |
| `mosaic` | El `component-catalog`, versionado con el `pillar-contract`, y `pillar-management` |
| `quarry` | Firma en la CI, `SignedIndex` en el `oasis`, archivos en el `pillar-registry` (GHCR), llave pública en la imagen de la village, `download-authorization` que hoy siempre permite. Carpeta local en desarrollo |
| Elección inicial de pillars | Al inicializar la village; se puede omitir |
| *(2027-01-01)* Ciclos en la CI de los repos de pillars | La CI de `meseret-open-pillars` y `meseret-private-pillars` rechaza, antes de publicar, un ciclo entre gemstones o entre pillars (ADR 0004, decisión 9) |
| Pillar `communication` con una gemstone básica | Su alcance se decide antes de construirla (ver «Decisiones diferidas») |

### 11. Roles, gobernanza y los pillars `governance` y `organization` (ADR 0004, etapa 4)

Empieza por el diseño de roles, permisos y formas de gobierno dentro de la
village (ver «Decisiones diferidas»). Después, `governance` con una
gemstone básica y, al final, `organization` con una gemstone muy básica,
hasta cumplir el criterio de éxito con los tres pillars. Con eso se declara
el `pillar-contract` 1.0 (ADR 0004, decisión 8). Cierra la tensión T9 de
ADR 0004: la regla provisional del `VillageSteward`.

*(2027-01-01)* Ese diseño decide también **quién es el `DecisionMaker` por
defecto al inicializar una village** (ver «Decisiones diferidas») y **cómo
se transfiere el cargo de `VillageSteward`** (D38).

### 12. Comunicación entre villages (ADR 0005). Sin desglosar

Cinco pasos, en este orden. Todavía sin estimar.

| Paso | Etapa | Trabajo | Qué incluye |
|---|---|---|---|
| 1 | ~~2~~ 1 | Prueba corta de JOSE en Rust. *(2027-01-01)* Pasa a la etapa 1, en el punto 5, antes de los tokens asimétricos (D41). *(2027-01-01)* **Hecha** (#118): informe en `docs/spikes/jose.md` | Firmar con JWS, cifrar con JWE para varios destinatarios, separar una entrada y descifrarla en formato aplanado, con `kid`, `epk` y `alg` en la cabecera por destinatario. Rechazar un `alg` o `enc` fuera del juego fijo. De su resultado sale el juego de algoritmos (D8). *(2027-01-01)* D44 pasa `alg` y `enc` a la cabecera protegida. |
| 2 | 3 | `crossroads` interno | `send` en el `pillar-sdk`, dentro de la transacción de la gemstone; `GemstoneOutbox` en el esquema de cada gemstone; `CrossroadsOutbox` y `CrossroadsInbox`; mensajes entre gemstones locales (`Publication`, `DirectedMessage` y las `LocalQuery`); `Quarantine` y `CapabilityUnavailable`. *(2027-01-01)* La batería de contrato del `pillar-sdk`: `send` es transaccional (el mensaje sale solo si la transacción de la gemstone confirma). `crossroads` tiene base propia (`crossroads`): antes de su primer crate con driver, su ADR de persistencia (PER-1) |
| 3 | 5 | Claves, relaciones e invitación por enlace | *(2027-01-01)* El par de firma, su respaldo y su clave pública en `amenope` pasan a la etapa 2 (D36, punto 6). Aquí queda el par de cifrado, firmado por el de firma y en el respaldo, con su clave pública y la `DeliveryAddress` en `amenope`; `Relationship` con permisos por `message-contract`; `RelationshipInvitation` por enlace o QR con la huella; las cuatro autorizaciones de D13 |
| 4 | 5 | `agadir` con mensajes dirigidos | Binario (`apps/agadir`), contenedor (`meseret-agadir`), base (`agadir`) y subdominio (`envelopes`) propios, aislado de `bizmoune`, con su ADR de persistencia (PER-1); JWT de corta duración firmado por la village; espera larga; retención de 30 días, acuse y caducidad; bloqueos. *(2027-01-01)* La batería de contrato del sobre: quien recibe rechaza un `alg` o un `enc` fuera del juego fijo de la versión (D8). *(2027-01-01)* Comprueba el juego completo de D43 antes de descifrar, incluido el `enc`, que josekit no fija (D44). Casos, y cada uno tiene que fallar solo por esa comprobación, con el rojo verificado por mutación: un sobre construido desde cero con `ECDH-ES+A256KW` y `A128CBC-HS256`, que usa una clave de contenido de 256 bits, como `A256GCM`; un `alg` fuera del juego; un `alg` o un `enc` en la cabecera por destinatario; un `zip`; y una cabecera compartida no protegida |
| 5 | 5 | Publicaciones: anuncios a otras villages | Subir una vez; guardar el cuerpo una vez y las entradas por separado; entregar a cada suscriptor un JWE aplanado con solo su entrada (D6) |

**El paso 2 es el corte de seguridad.** Es el mecanismo que necesita el
criterio de éxito del MVP: que `governance` cambie cómo se comporta
`communication` sin que se conozcan. Si el tiempo aprieta, el MVP termina en la
etapa 4, y los pasos 3 a 5 quedan para después.

**Primera gemstone después del MVP:** `trade-agreements`, en el pillar
`economy`, sin movimiento de valor (D21).

### 13. Privacidad y obligaciones legales (etapa 2). Sin desglosar

*(2027-01-01)* ADR 0003 activó el disparador de obligaciones legales de ADR
0001: el `oasis` conserva consentimientos, entrega datos personales a
villages de terceros y tiene que notificar bajas y revocaciones. Falta un
trabajo propio, aparte de las licencias (que siguen en «Decisiones
diferidas»): la política de privacidad del `oasis` (incluye los metadatos
que ve `agadir`, ADR 0005, D19), la retención y el borrado de los
consentimientos, las obligaciones de cada village como responsable de lo
que recibe, y qué pide la ley donde corra el `oasis`. Probablemente con
asesoría legal. Va antes de abrir el `oasis` a terceros.

### Sincronizaciones con ai-harness

Se hacen cuando aparece un tag nuevo, con
`/craft-backend:adoption sincronizar <tag>` (ver `CLAUDE.md`). El último tag
es v1.6.1 y ya está adoptado. `main` de ai-harness tiene commits posteriores
(#73: la base de prueba como servicio), pero ningún tag los incluye todavía.

**Propuesta a ai-harness: modificar un ADR aceptado sin reemplazarlo
entero** (decisión del usuario, 2026-12-30). La plantilla
(`templates/backend/adr.md`) solo admite reemplazar un ADR entero. Este
proyecto usa notas fechadas en el lugar de cada cambio (ADR 0004 en 0002 y
0003, ADR 0005 en 0003 y 0004). La propuesta es que la plantilla admita un
reemplazo parcial con esas notas. Mientras tanto, se siguen usando.
*(2026-12-31)* ADR 0006 también las usa (en 0003, 0004 y 0005), y los
renombres R3 y R4 pueden necesitar otra: sumar el contexto nuevo al campo
`Contextos` de ADR 0001 y 0002 (ver «Renombres»).

**Propuesta a ai-harness: verificar los nombres contra el registro**
(ADR 0006, 2026-12-31). Sin implementar aquí:

- un test que compare los contextos, los paquetes, los binarios y las bases
  del proyecto con `docs/nombres.md`, y falle con un nombre que no está
  registrado;
- un hook que impida al agente agregar entradas al registro por su cuenta,
  como el de `material-exempt.txt`.

Un test nuevo en `tools/architecture` rompe la copia fiel, así que va primero
como propuesta a ai-harness. Mientras tanto, la regla de nombres de
`CLAUDE.md` la cumple la disciplina.

**Propuesta a ai-harness: dos reglas de nombres de la api que hoy no verifica
`tools/architecture`** (revisión de arquitectura de los tokens asimétricos,
2027-01-01). `hex_4_use_case_signatures_are_their_own_contract` acepta un
`{Verb}{Noun}Error` sin variantes, aunque `rust.md` pide `Result<…, Fault>`
para un caso de uso sin árbol A, y nada comprueba que las respuestas HTTP de
primer nivel de `api/src/responses/` se llamen `{Verb}{Noun}HttpResponse`. En
este proyecto las dos las cumple la disciplina, y en el PR de los tokens las
encontró `architecture-reviewer`.

## Decisiones cerradas

Tomadas el 2026-12-22, después de la adopción. Siguen la numeración de D1 a
D22. *(2027-01-01)* D34 a D42 salen de la revisión de coherencia después de
ADR 0003 a 0006. Por la primera regla de trabajo, no llevan ADR propio: cada
una tiene su nota fechada en los ADR que cambia. *(2027-01-01)* D43 a D46
salen de la prueba de JOSE (`docs/spikes/jose.md`, #118), con el mismo
criterio. *(2027-01-01)* D47 sale de los tokens asimétricos (punto 5, #121).
*(2027-01-01)* D48 sale del outbox de `bizmoune` (punto 5, #122).
*(2027-01-02)* D49 sale de la robustez del outbox (#123).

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
  cierra. *(2026-12-24)* **Disparador activado por ADR 0003:** el outbox deja
  de ser opcional, y el cierre de esta desviación entra en el trabajo del
  outbox (punto 5 de «Pendiente»). *(2027-01-01)* **Cerrada con D48
  (#122):** el alta deja el código en el outbox, `DeliverVerificationCodeSubscriber`
  lo entrega y el despachador reintenta y reporta. Ningún handler entrega
  ni llama al `FaultReporter`.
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
  despliegue. Hecho en #104. *(Rehecha tres veces el 2026-12-22: en #95 rechazaba los
  alfabetos mezclados y agregaba el skeleton a la clave; en #96 admitía
  primero `Script=Latin` con clave NFC en minúsculas, y después la clave era
  NFKC_Casefold con una dependencia.)*
- **D34. `footpath` es un índice privado de cada persona** (2027-01-01).
  Guarda las villages de una persona, sus solicitudes y el estado de cada
  vínculo, y solo lo ve ella. No es un directorio de personas, porque nadie
  más lo consulta ni lo recorre, ni una copia de la membresía, que sigue en
  `ochre`, en la village, que es la autoridad. Así conviven ADR 0006 (cambio
  5) con ADR 0005, D19 («no hay directorio de personas en el hub»), y con
  ADR 0002 («el hub no conoce las membresías»). Notas en ADR 0005, D19, y en
  ADR 0002, «Tensiones». Se aplica al diseñar `footpath` (punto 6).
- **D35. `OasisSignIn` es el flujo de código de autorización con PKCE de ADR
  0003, decisión 1** (2027-01-01). No hay mecanismo propio. Si hay una
  `OasisSession` abierta, el `oasis` responde sin pedir credenciales
  (autenticación silenciosa), y en la redirección viaja el código, no un
  token. El modelo de la `OasisSession` sigue abierto. Notas en ADR 0003,
  decisión 1, y en ADR 0006, cambio 2, y glosario de `docs/vision.md`.
- **D36. `private_key_jwt` usa la clave de firma de la village de ADR 0005,
  D9** (2027-01-01), sin una tercera clave. Cada uso de la clave de firma
  (el `private_key_jwt` ante el `oasis`, el JWT ante `agadir` y la firma de
  los sobres) lleva su propio `typ` y su propia `aud`, y quien verifica
  exige los de su uso. **La generación de la clave de firma sube a la etapa
  2** (punto 6), con su respaldo y su registro en `amenope`, porque la
  necesita el login OIDC. El par de cifrado y la `DeliveryAddress` siguen en
  la etapa 5 (punto 12, paso 3). Notas en ADR 0005, D9, y en ADR 0003,
  decisión 1.
- **D37. Una cuenta suspendida en su último estado conocido no entra por
  `LocalSignIn`** (2027-01-01). Se mantiene la regla de ADR 0003, decisión
  5, y ahora vale siempre, porque `LocalSignIn` es permanente. Sigue el
  riesgo aceptado: una suspensión reciente puede no haber llegado a la
  village. Hoy no existe la suspensión (D19). Notas en ADR 0003 (decisión 5,
  T2 y disparadores) y en ADR 0006 («Pendientes»), y glosario
  (`LastKnownAccountStatus`). Sale de «Decisiones abiertas».
- **D38. El cargo de `VillageSteward` es transferible** (2027-01-01). Es un
  cambio de diseño, no un renombre: ADR 0004, decisión 5, ataba el «dueño» a
  la cuenta que inicializa la village. Esa cuenta es el primer
  `VillageSteward`, y el cargo puede pasar a otra persona. Cómo se transfiere
  y quién lo decide va con el diseño de roles (punto 11). Nota en ADR 0004,
  decisión 5.
- **D39. Lo que suman los renombres por el nombre del producto**
  (2027-01-01). **R3:** el prefijo de dominio del HMAC del código de
  verificación pasa de `kumenity:iam:verification-code:v2:` a uno que
  empieza con `meseret:`, con versión `v3` y su vector de prueba nuevo.
  Invalida los códigos pendientes, y hoy no hay usuarios. **R5:** el asunto
  y el cuerpo del correo del código, y los ejemplos de `SMTP_FROM`. **R3 y
  R4:** la `description` de cada `Cargo.toml` que renombran (principio 7 de
  ADR 0006). Agregado al alcance de cada uno en «Renombres».
- **D40. «Administrador» no se usa en los documentos vigentes**
  (2027-01-01). Choca con el principio de autogobierno («el software no
  supone administradores») y con ADR 0006, que deja sin nombre el papel de
  quien opera la village. Los documentos vigentes dicen «quien opera la
  village», y los ADR conservan el término como historia. El nombre de ese
  papel queda pendiente para el lote de nombres de la etapa 2. Corregido en
  `docs/vision.md` §6. Notas en ADR 0005, D9, y en ADR 0006, «Pendientes».
- **D41. La prueba de JOSE va antes de elegir EdDSA o RS256** (2027-01-01).
  Pasa de la etapa 2 a la etapa 1, antes de los tokens asimétricos (punto
  5). `jsonwebtoken` firma pero no cifra, y si la prueba elige otra
  biblioteca o curva, elegir antes el algoritmo de los tokens dejaría dos
  pilas de JOSE. Nota en ADR 0004, decisión 16.
- **D42. Nombres de R2 y R3, `per_1` y R5** (2027-01-01).
  - El binario de `apps/oasis` y el servicio de `docker-compose.yml` se
    llaman `oasis` (R2).
  - Las claves de los límites de frecuencia empiezan con `identity:`, y el
    código de `WrongVerificationCode` es `IDENTITY_WRONG_VERIFICATION_CODE`
    (R3).
  - Para `per_1`, R3 y R4 suman el contexto nuevo al campo `Contextos` de
    ADR 0001 y 0002 con una nota fechada, sin ADR nuevo. Es otra desviación
    de la plantilla para la propuesta de reemplazo parcial.
  - R5 espera la revisión de marca y de dominio de Meseret, que hace el
    usuario.

  Registrados en `docs/nombres.md`, con notas en ADR 0006 («Pendientes»).
  Dejan de bloquear R2 y R3.
- **D43. Juego de algoritmos de los sobres, versión 1** (2027-01-01). Firma
  interna (JWS compacto): `EdDSA` con Ed25519. Gestión de clave (JWE):
  `ECDH-ES+A256KW` con X25519 y un `epk` efímero por destinatario. Cifrado
  del contenido: `A256GCM`. Sin `zip` y sin cabecera compartida no
  protegida. Con 100 destinatarios y un cuerpo de 4 KB, la prueba midió
  29,0 KB por publicación y 8,1 KB por JWE aplanado, lo que confirma T9.
  Nota en ADR 0005, D8.
- **D44. `alg` y `enc` van en la cabecera protegida** (2027-01-01). Ajusta
  ADR 0005, D8: como el juego es fijo, los dos son iguales para todos los
  destinatarios y quedan autenticados. Por destinatario solo van `kid` y
  `epk`, y agadir ya no puede cambiar el `alg` de una entrada. Cada entrada
  pesa 23 B menos. **La batería de contrato del sobre (punto 12, paso 4)
  comprueba el juego completo antes de descifrar, incluido el `enc`:** el
  descifrador de josekit fija el `alg` pero no el `enc`, y en la prueba un
  `enc` cambiado solo falló porque no coincidía el tamaño de la clave. Nota
  en ADR 0005, D8.
- **D45. Algoritmos de firma: RS256 en el `oasis`, EdDSA en la village**
  (2027-01-01). Cierra «EdDSA o RS256» (ADR 0003, «Lo que este ADR deja
  abierto»).
  - **Lo que firma el `oasis`, los ID tokens y los tokens de acceso, va en
    `RS256`.** Para los ID tokens lo exige OpenID Connect Core 1.0
    (*incorporating errata set 2*), §15.1: «OPs MUST support signing ID
    Tokens with the RSA SHA-256 algorithm (an alg value of RS256)». La
    única excepción es un proveedor que solo devuelve ID tokens desde el
    token endpoint y solo deja registrar `none` como algoritmo, y no es el
    caso. OpenID Connect Discovery 1.0, §3, exige también que
    `id_token_signing_alg_values_supported` incluya `RS256` («The algorithm
    RS256 MUST be included»). Ninguna de las dos dice nada de los tokens de
    acceso. Para esos, el requisito viene de RFC 9068, §2.1, el perfil JWT
    de los tokens de acceso (`typ` `at+jwt`), que el `oasis` adopta:
    «Authorization servers and resource servers conforming to this
    specification MUST include RS256». Así el `oasis` firma todo con una
    clave y un algoritmo. La clave RSA tiene al menos 2048 bits (RFC 7518,
    §3.3); su tamaño exacto se fija con los tokens asimétricos (punto 5).
  - **Lo que firma la village, el `private_key_jwt` y los sobres, va en
    `EdDSA`** (Ed25519), con la clave de firma de ADR 0005, D9. El `oasis`
    publica `EdDSA` en `token_endpoint_auth_signing_alg_values_supported`.
  - Se aparta de la recomendación de la prueba, que era EdDSA para todo:
    el `oasis` queda conforme con OIDC sin un segundo algoritmo para los ID
    tokens. Nota en ADR 0003, decisión 1.
- **D46. Bibliotecas: `jsonwebtoken` para los JWT y josekit para los
  sobres, las dos sobre aws-lc-rs** (2027-01-01). `jsonwebtoken` firmará y
  verificará los JWT (los tokens del `oasis` y el `private_key_jwt`) con el
  backend `aws_lc_rs`, que existe desde la versión 10 (la prueba usó la 12).
  Hoy el código usa `jsonwebtoken` 9, sobre ring, con HS256: los tokens
  asimétricos (punto 5) lo actualizan. josekit, con el backend
  `aws-lc-rs`, cifra y descifra los sobres. La prueba comprobó que las dos
  conviven en el mismo binario sobre una sola copia de aws-lc. **El primer
  PR que use josekit (el paso 3 o el 4 del punto 12, el que llegue primero)
  fija su versión exacta** (`=`) en el `Cargo.toml`, porque su backend
  aws-lc-rs apareció en la 0.11.0 (2026-11-26). Mientras no haya un test que
  lo compruebe, lo revisa `architecture-reviewer`. **Ese mismo PR verifica
  la imagen Docker con aws-lc-sys**, que la prueba no construyó. aws-lc-sys
  entra en la imagen antes, con `jsonwebtoken` sobre `aws_lc_rs` en el punto
  5. En ese PR, el job `docker` del CI construye la imagen y espera su
  `HEALTHCHECK`, como en todos. Nota en ADR 0005, D8.
  *(2027-01-01)* **La verificación de la imagen con aws-lc-sys se adelantó
  al punto 5** (#121), a pedido del usuario: el job `docker` construye la
  imagen, la arranca con una clave de firma montada, espera el
  `HEALTHCHECK` y comprueba que el JWKS publica la clave, lo que pasa por
  aws-lc al leerla y al calcular su huella. El PR de josekit ya no la
  repite: solo fija su versión exacta.
- **D47. Claves, emisor y JWKS de los tokens asimétricos** (2027-01-01).
  Las decidió el usuario al pedir el punto 5, salvo `aud` y `client_id`,
  que eligió entre alternativas. Fija el tamaño de la clave que dejaba
  abierto D45.
  - **Las claves privadas RSA, de 2048 bits o más, son archivos PEM en el
    directorio de `OASIS_SIGNING_KEYS_DIR`.** El `kid` de cada una es su
    huella de RFC 7638 (SHA-256), así que no se configura aparte.
    `OASIS_ACTIVE_SIGNING_KEY_ID` dice cuál firma. El servidor no arranca si
    falta la clave activa o si alguna es menor de 2048 bits, aunque no sea
    la activa: todas verifican. Solo cuentan los `.pem`.
  - **`OASIS_ISSUER_URL` es el `iss`**, una URL `http` o `https` sin query
    ni fragmento. **El `aud` y el `client_id` también son esa URL**
    mientras las villages no sean clientes OIDC: el `oasis` es el cliente y
    el servidor de recursos de su propio login, sin nombres ni variables
    nuevas. Con el login OIDC, el `aud` pasa a ser el `client_id` de cada
    village (ADR 0003, decisión 1).
  - **El JWKS, con todas las claves públicas del directorio, se publica en
    `GET /.well-known/jwks.json`**, sin autenticación.
  - **Rotación:** un token firmado con una clave que sigue en el directorio
    pero ya no es la activa vale hasta su `exp`. Se agrega la clave nueva,
    se pasa a activa y se borra la vieja cuando vence el último token que
    firmó.
  - **`JWT_SECRET` desaparece.** `JWT_EXPIRATION_TIME` se queda con su
    nombre. Los tokens anteriores dejan de valer (cambio de contrato
    deliberado).
  Nombres registrados en `docs/nombres.md`. Nota en ADR 0003, decisión 1.
- **D48. Eventos de dominio con outbox transaccional, primer uso en
  `bizmoune`** (2027-01-01). Las decidió el usuario al pedir el trabajo, salvo
  el sellado del código, el arnés y el apagado, que eligió entre
  alternativas.
  - **El agregado registra sus eventos y el repositorio los guarda en el
    outbox, en la misma transacción que la cuenta:** la tabla
    `account_outbox` de la base `bizmoune`. Se guardan los dos o ninguno.
    **Desviación del arnés:** HEX-7 cuenta «persistir los eventos con el
    agregado» como violación, y su plantilla publica después de guardar.
    Aquí se usa el outbox transaccional sin una unidad de trabajo aparte
    (`docs/harness-adoption.md`, «Aceptado», con una propuesta a
    ai-harness).
  - **Un proceso dentro de `apps/oasis` entrega los eventos**
    (`OutboxAccountEventDispatcher`): al menos una vez, con reintentos de
    espera creciente (1 s, el doble en cada fallo, hasta 300 s). Toma lotes
    de 10 con un turno de 6 minutos y da 30 s por evento: el turno cubre la
    pasada más larga, así que dos instancias no entregan el mismo a la vez
    mientras la pasada sigue. Un turno vencido (un proceso que murió) sí
    puede repetir una entrega, y marcar o reprogramar un evento ya procesado
    no falla. Un suscriptor tiene que tolerar la repetición: hoy, un correo
    repetido con el mismo código. Si el despachador termina solo mientras
    el servidor sirve, el servidor se detiene y el proceso sale con error.
  - **El código viaja sellado con AES-256-GCM** (aws-lc-rs, D46), no en
    claro, y no como digest (el suscriptor lo necesita para el correo).
    - **Clave propia, `IDENTITY_OUTBOX_KEY`** (nombre confirmado por el
      usuario): separación de claves. No se usa `VERIFICATION_CODE_KEY` (el
      HMAC de D24) ni una clave de firma (D47). El servidor no arranca si
      falta, si tiene menos de 32 bytes o si es igual a
      `VERIFICATION_CODE_KEY`, como con las demás claves. Las claves de
      firma son archivos RSA de otro formato y no se comparan. La clave AES
      se deriva con HKDF-SHA256 y un prefijo de dominio. Cada sello lleva
      su nonce aleatorio, y el id de la cuenta va en los datos
      autenticados: un sello solo abre para su cuenta.
    - **El código sellado se borra apenas el evento se procesa:**
      `mark_processed` deja `sealed_code` en `NULL`, y un `CHECK` de la
      tabla impide una fila procesada que lo conserve.
    - **Un evento vencido no se entrega:** pasados los 30 minutos de vida
      del código (`CODE_LIFETIME`, D24), el código ya no confirma. El
      suscriptor termina sin abrir el sello ni entregar, y el evento queda
      procesado, así que su sello se borra.
    - Tests: el outbox en la base nunca contiene el código en claro (se lee
      la fila entera), y un evento procesado ya no conserva el código
      sellado.
  - **Reenvío (reemplaza la decisión de 2b, cambio de contrato
    deliberado):** también pasa por el outbox. Responde 202, «en cola», y
    deja de responder 500 si falla el SMTP; el código llega cuando el
    servidor de correo vuelve.
  - **Apagado ordenado** (el trabajo del punto 4): con SIGTERM o SIGINT,
    `serve` deja de aceptar conexiones, termina las peticiones en curso,
    detiene el despachador después del evento en curso y sale.
  - **Pendiente:** purgar las filas procesadas, que hoy se quedan sin el
    sello; un destino para los eventos futuros que no vencen y fallan
    siempre, que se reintentarían cada 300 s sin fin
    (`VerificationCodeIssued` se cierra solo a los 30 minutos); aislar una
    fila que no se reconstituye, que hoy hace fallar cada `claim_due` y
    bloquea el outbox entero; una espera creciente para los `Fault` del
    outbox, que con la base caída se reportan uno por segundo; y métricas
    del outbox (eventos atrasados, fallos). *(2027-01-02)* La purga, la
    fila ilegible y la espera creciente, **hechas** con D49 (#123). El
    destino de los eventos que fallan siempre, **diferido** con su
    disparador (D49). Quedan las métricas.
  Cierra D32. Nombre registrado en `docs/nombres.md`. Notas en ADR 0001 y
  ADR 0003.
- **D49. Robustez del outbox de `bizmoune`** (2027-01-02). Tres pendientes
  de D48. Los decidió el usuario al pedir el trabajo; el nombre de la
  variable lo eligió entre alternativas.
  - **Una fila que no se lee se aparta:** queda marcada como no procesable,
    con su causa sin el dato (ERR-4) y el momento, y sin el código sellado.
    No se vuelve a tomar, se reporta una sola vez (después de apartarla: si
    apartarla falla, vuelve en su turno y se reporta entonces) y el
    despachador sigue con las demás. La purga no la borra: queda para una
    persona.
  - **Con la base caída, la espera crece:** 1 s, el doble en cada `Fault`
    seguido del outbox, hasta 60 s, y vuelve al ritmo normal (`POLL`, 1 s)
    cuando una pasada sale bien.
  - **Las filas procesadas se purgan** después de
    `IDENTITY_OUTBOX_RETENTION_DAYS` (nombre confirmado por el usuario; días
    enteros, opcional, 7 por defecto, 0 inválido). El despachador purga al
    arrancar y cada hora, con el `Clock` de la aplicación: `mark_processed`
    guarda el momento que le da el despachador, no el `now()` de la base.
  - **Un tipo de evento desconocido no se aparta ni se toma:** con el
    `CHECK` de `kind`, solo puede escribirlo una versión más nueva durante
    un despliegue escalonado. Queda pendiente, con su código sellado, para
    esa versión. Un error al decodificar la fila (el esquema y el código no
    coinciden) tampoco aparta: es `Fault` de todo `claim_due`, porque
    valdría para todas las filas.
  - **Apartar es una operación aparte, no parte de `claim_due`:** la
    revisión de arquitectura propuso apartar en la misma operación que
    toma. Se mantiene `set_aside`: el orden «apartar, y después reportar»
    queda en el despachador, probado con el doble. Los legibles se
    entregan antes de apartar, así que un `Fault` al apartar no los frena.
  - **La purga es un solo `DELETE`:** con la purga cada hora, cada uno
    borra alrededor de una hora de eventos. **Disparador para borrar por
    lotes:** bajar mucho la retención de una vez, o que la purga se note en
    la latencia de `claim_due`.
  - **Diferido: un destino para los eventos que fallan siempre.** Hoy el
    único evento, `VerificationCodeIssued`, vence solo: a los 30 minutos el
    suscriptor lo da por procesado sin entregar. **Disparador:** el primer
    tipo de evento que no venza solo. Con él se decide el tope de intentos
    y a dónde va el evento después (apartarlo como una fila ilegible, con su
    causa, es el candidato).
  Nombre registrado en `docs/nombres.md`. Nota en ADR 0001.

## Decisiones abiertas

Las siete primeras las deja abiertas ADR 0003 («Lo que este ADR deja
abierto»). Se deciden al desglosar la reestructuración (punto 6), salvo la
primera, que pide el punto 5. *(2026-12-30)* ADR 0005 cerró la que seguía a
la primera: el servidor de comunidad se autentica ante el hub con
`private_key_jwt`, sin secretos compartidos. Las dos siguientes salen de las
notas de ADR 0004 en ADR 0003 y de ADR 0004 mismo, y el resto, de ADR 0005:

- ~~EdDSA o RS256 para firmar los tokens.~~ *(2027-01-01)* Se decide después
  de la prueba de JOSE (D41).
  *(2027-01-01)* La prueba (`docs/spikes/jose.md`) recomienda EdDSA, y
  `RS256` solo para los ID tokens si `bizmoune` tiene que ser un proveedor
  OIDC conforme ante terceros. Falta la confirmación del usuario.
  *(2027-01-01)* **Cerrada por D45:** `RS256` para lo que firma el `oasis`,
  y `EdDSA` para lo que firma la village.
- Cómo se verifica el dominio de una comunidad (registro DNS TXT o un
  archivo en `/.well-known/`).
- Cómo se versiona el `oasis-protocol` y cuánto dura la compatibilidad hacia
  atrás.
- ~~Cómo detecta la comunidad que el hub está caído, para entrar en modo
  emergencia.~~ *(2026-12-31)* **Cerrada por ADR 0006:** se elimina el modo
  emergencia, y `LocalSignIn` está siempre disponible.
- El modelo de sesión del `oasis` (`OasisSession`, en `bizmoune`).
- ~~Si los consentimientos y el cliente OIDC van en contextos propios, y si el
  acceso del servidor de comunidad va en `membership` o en `access`.~~
  *(2026-12-31)* **Cerrada por ADR 0006:** los consentimientos quedan en
  `bizmoune`; el acceso va en `gatehouse`, con el `OidcClient`, separado de
  la membresía (`ochre`).
- Cómo se exige que `apps/oasis` y `apps/village` no compartan contextos, y
  dónde vive el `oasis-protocol` en el harness: los dos quedan fuera de la
  copia fiel de `tools/architecture` (propuesta a ai-harness o test aparte).
- Las páginas web del `oasis` (el login, que lista las villages de la
  persona y permite buscar otras y pedir membresía, y el consentimiento).
  ADR 0003 no las define, y ADR 0004 solo resuelve la interfaz de la
  village (`mosaic`). Se decide al
  desglosar la reestructuración (punto 6).
- Cómo se verifican las reglas de las decisiones 2 y 3 de ADR 0004: tests
  propuestos a ai-harness o tests fuera de `tools/architecture`, y en qué
  repositorio corren. Se decide al empezar el punto 10.
- **El abuso del directorio.** No estaba anotado. ADR 0005, D15, aporta las
  causas tasadas por las que interviene el `oasis` (volumen abusivo, suplantación
  en el directorio y denuncias comprobadas de contenido ilegal) y la sanción,
  que suspende `agadir` y el directorio y no el inicio de sesión. Falta lo
  propio del directorio. Se decide al desglosar la reestructuración (punto
  6).
- **Preguntas abiertas de ADR 0005**, que se deciden en el punto 12:
  - límites por village en `agadir`, límite diario de solicitudes de relación y
    largo máximo de su texto;
  - tamaño máximo del sobre y número de intentos antes de la cuarentena;
  - ~~el juego concreto de algoritmos JOSE, según el resultado de la prueba
    (paso 1).~~ *(2027-01-01)* La prueba recomienda `EdDSA` en el JWS, y
    `ECDH-ES+A256KW` con X25519 y `A256GCM` en el JWE, con `alg` y `enc`
    en la cabecera protegida y solo `kid` y `epk` por destinatario. Esto
    último ajusta D8, y falta la confirmación del usuario. *(2027-01-01)*
    **Cerrada por D43 y D44;**
  - si quien entra por `LocalSignIn` (antes el acceso de emergencia, ADR
    0003, decisión 5) puede enviar en nombre de la village;
  - qué registra `crossroads` de una `LocalQuery`, para que el registro no pese;
  - cada cuánto se actualiza la copia local de claves de `agadir`;
  - el umbral de costo del `oasis` que obliga a revisar la retención, el tamaño
    del sobre y los algoritmos;
  - ~~dónde viven en el monorepo el binario de Rupu y el servicio del canal
    general~~. *(2026-12-31)* Cerrada en parte por ADR 0006: el binario es
    `agadir`, en `apps/agadir`. Sigue abierto dónde vive `baobab`, y el
    nombre de su binario.
- **Preguntas abiertas de ADR 0006** (nombres), sin resolver:
  - la revisión formal de marcas y de dominio de Meseret, que hace el
    usuario. *(2027-01-01)* Es un trabajo del usuario, antes de R5, que
    espera su resultado (D42);
  - el prefijo de los paquetes npm de los frontends (en npm ya existe
    `meseret`);
  - si las relaciones entre villages merecen un contexto propio, fuera de
    `crossroads` (reabre ADR 0005, D2, que lleva su nota);
  - ~~dónde vive `oasis-protocol` en el harness~~. *(2027-01-01)* Era la
    misma pregunta que la de ADR 0003, más arriba («Cómo se exige que
    `apps/oasis` y `apps/village` no compartan contextos, y dónde vive el
    `oasis-protocol`»): queda solo allí;
  - ~~cómo usa `LocalSignIn` el `LastKnownAccountStatus`, ahora que el login
    de la village es permanente~~. *(2027-01-01)* **Cerrada por D37:** una
    cuenta suspendida en su último estado conocido no entra;
  - los roles y permisos dentro de la village (etapa 4; ver «Decisiones
    diferidas»).
- **Etapa 3: dónde vive la llave privada de firma de la CI** (2027-01-01).
  ADR 0004, decisión 13, firma los pillars en la CI de sus repositorios,
  pero ningún documento dice dónde se guarda la llave privada, quién puede
  usarla ni cómo se rota. Se decide con el lote de la etapa 3, antes de
  `quarry` (punto 10).
- **Nombres pendientes de ADR 0006.** Se discuten con el usuario antes de
  usarlos (regla de nombres de `CLAUDE.md`). La lista está en
  [ADR 0006, «Pendientes»](adr/0006-nombres.md#pendientes).
  ~~Los que bloquean un renombre son el prefijo de las claves de los límites
  (R3), el código de `WrongVerificationCode` (R3) y el binario de
  `apps/oasis` (R2).~~ *(2027-01-01)* Decididos en D42: ya ninguno bloquea
  un renombre. El del papel de quien opera la village va en el lote de la
  etapa 2 (D40). Se suma uno que no estaba en la lista: el de la ruta de
  disponibilidad (punto 4), que pide un nombre antes de su PR.

## Decisiones diferidas

Estas quedan diferidas, cada una con la condición que la reabre.

| Decisión | Dónde nace | Se toma cuando |
|---|---|---|
| Destino del despliegue. De él cuelgan el proveedor de correo de producción (D23) y el valor de `RATE_LIMIT_TRUSTED_PROXY_HOPS` (la IP detrás de un proxy, configurable desde 2b). Con ADR 0003, es el destino del `oasis`: las villages las despliegan sus comunidades | Este roadmap | Al elegir dónde corre la imagen (ya se publica en GHCR desde #102) |
| El contador de miembros: en el agregado, consultado o garantizado por la base. Con ADR 0003, en la village (`ochre`) | ADR 0002, T2 | Cuando exista `Membership`, después de la reestructuración |
| Dónde vive el contrato de los eventos entre contextos. Con ADR 0003, entre el `oasis` y una village lo lleva el `oasis-protocol`. *(2026-12-30)* Con ADR 0005, entre gemstones, y entre villages, lo lleva el `message-contract` de cada gemstone, transportado por `crossroads` (D1). Queda abierto para los contextos del `oasis` (entre ellos, los eventos entre `bizmoune` y `footpath` de ADR 0006) y para los de `foundation` | ADR 0002, PER-2 | Con el primer flujo entre contextos de un mismo producto, o con el outbox (punto 5) |
| Admitir Latin Extended-A en el username («č», «ł», «ő») | D33 | Con su disparador: usuarios de idiomas que necesiten letras de ese bloque |
| Dónde vive un almacén compartido de los límites (D31): hoy el limitador está en `edge-http` como desviación aceptada, y ni `infrastructure/*` ni `apps/oasis` son lugares válidos | 2b (#99), revisor de arquitectura | Con la respuesta de ai-harness a la propuesta, o con el disparador de D31 (más de una instancia) |
| Publicar también `linux/arm64` | Trabajo 5 (#102) | Con el destino del despliegue, si corre en arm64 |
| Retomar el caso de estudio políglota | ADR 0002, DR8 | Con su disparador: el proyecto vuelve a pedir un contexto en otra familia de base |
| Alcance de `communication` en el MVP | ADR 0004, decisión 16 | Antes de construir su gemstone, en la etapa 3 (punto 10) |
| Roles, permisos, formas de gobierno y poderes iniciales del `VillageSteward` | ADR 0004, decisiones 5 y 7 | Al iniciar la etapa 4 (punto 11), antes de construir `governance` |
| Qué ocurre con las decisiones pendientes si se desactiva `governance`. *(2026-12-30)* Sin `governance`, un valor por defecto `DecisionRequired` lo decide el `DecisionMaker` que nombra la política (ADR 0005, D13); falta qué pasa con las decisiones ya abiertas | ADR 0004, decisión 7 | En ese mismo diseño de roles y gobernanza |
| Quién designa al `DecisionMaker` de una política sin `governance`, y quién es al inicializar la village | ADR 0005, D13 | En ese mismo diseño de roles y gobernanza |
| Operación del servidor según la forma de gobierno. Dato de entrada: el software no puede limitar a quien controla la máquina | ADR 0004, tensión T9 | En ese mismo diseño |
| Usar un motor de políticas existente, por ejemplo Cedar | ADR 0004, decisión 7 | En ese mismo diseño |
| Alcance de `governance` en el MVP | ADR 0004, decisión 16 | Después de ese diseño |
| Alcance de `organization` en el MVP, muy básico, con el ejemplo concreto del criterio de éxito | ADR 0004, decisión 16 | Antes de construir su gemstone, después de `governance` (punto 11) |
| Cómo una regla de `governance` se refiere a los grupos de `organization` sin conocer su gemstone | ADR 0004, tensión T10 | En el diseño de roles y gobernanza (punto 11) |
| Licencias de los tres repositorios y condiciones de contribución, con asesoría legal. Punto por revisar: un pillar privado corre en el mismo proceso que la village, y puede chocar con una licencia copyleft | ADR 0004, decisión 14 | Antes del primer PR externo |
| Autorización de descargas y cobro | ADR 0004, decisión 14 | Al decidir el primer pillar de pago |
| Soporte del almacenamiento `own_database` (antes `propio`) | ADR 0004, decisión 10 | La primera gemstone que demuestre con mediciones que PostgreSQL y sus extensiones no cumplen un requisito |
| Mostrar contenido de una gemstone dentro de otra | ADR 0004, decisión 12 | La primera gemstone que lo necesite |
| Importar datos exportados | ADR 0004, decisión 10 | La primera village que necesite migrar o recuperar datos de una gemstone |
| `DirectDelivery` entre villages, por la `DeliveryAddress` | ADR 0005, D4 | Más del 1 % de indisponibilidad mensual de `agadir` |
| `baobab`, el canal común entre villages | ADR 0005, D20 | 10 villages con actividad en el último mes |
| Adjuntos en publicaciones | ADR 0005, D6 | Una gemstone necesita adjuntos en sus publicaciones |
| Comparar códigos para verificar una relación | ADR 0005, D9 | La primera gemstone que exija una `Relationship` `Verified` |
| Listas de bloqueo compartidas | ADR 0005, D12 | 50 villages activas |
| ActivityPub, como traducción de lo público | ADR 0005, D18 (reemplaza el disparador de ADR 0003) | La versión 1.1 es recomendación del W3C, o tres comunidades piden publicar hacia el fediverso |
| Mensajes entre personas, directorio voluntario por village y prueba de autoría personal | ADR 0005, D11 | Una gemstone necesita que alguien actúe en nombre propio ante otra village |
| Movimiento de valor (intercambios económicos) | ADR 0005, D21 | `economy` funciona dentro de una village, y dos villages con un acuerdo piden ejecutarlo. Si hay dinero real, antes se revisan las obligaciones legales |
| Registro auditable de claves | ADR 0005, D9 | Se alojan villages bajo un dominio nuestro |
| Aviso de borrado a las villages que recibieron los datos de una persona | ADR 0005, D19 | El primer contrato que lleve datos personales |
| Añadir una primitiva a `crossroads` | ADR 0005, D1 | Una gemstone real no puede expresarse con mensajes dirigidos y publicaciones |
