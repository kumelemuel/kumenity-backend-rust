# Kumenity backend: estado actual

> *(2027-01-01)* **Es una instantánea de `d6329bf`** (2026-12-24). Sigue
> siendo válida para el código, que no cambió en lo que describe salvo R1
> (#111), R2 (`apps/oasis`, paquete y binario `oasis`), R3 (el contexto
> `bizmoune` en `contexts/bizmoune`, con los crates `bizmoune-*`) y R3b (la
> base y el usuario `bizmoune`, las variables `IDENTITY_STORE` e
> `IDENTITY_DATABASE_URL`, los códigos `IDENTITY_*`, el prefijo `identity:`
> de los límites y el prefijo `meseret:identity:verification-code:v3:` del
> HMAC) y R4 (el contexto `amenope` en `contexts/amenope`, con los crates
> `amenope-*` y los tipos de `docs/nombres.md`) y R4b (la ruta `POST
> /villages/register`, los códigos `DIRECTORY_*`, la tabla `village_entries`, las
> variables `DIRECTORY_STORE` y `DIRECTORY_DATABASE_URL` y la base `amenope`), que
> esta instantánea ya nombra. *(2027-01-01)* Tampoco es válida para el token
> desde el punto 5 (D47 de [`docs/roadmap.md`](roadmap.md)): ya no es HS256
> con `JWT_SECRET`, sino RS256 con el perfil de RFC 9068, las claves de
> `OASIS_SIGNING_KEYS_DIR` y el JWKS en `GET /.well-known/jwks.json`. Lo que
> esta instantánea dice de `JWT_SECRET` (§4, §6 y §7) quedó superado. *(2027-01-01)* Tampoco es válida para la entrega del código desde el outbox de `bizmoune` (D48 de [`docs/roadmap.md`](roadmap.md)): el alta y el reenvío dejan el código sellado en `account_outbox` y no entregan dentro de la petición; un despachador dentro del `oasis` lo entrega con reintentos, el reenvío responde 202 aunque falle el SMTP, la desviación de D32 se cerró, `IDENTITY_OUTBOX_KEY` es obligatoria y el binario se apaga en orden con SIGTERM. Lo que esta instantánea dice de la entrega dentro de la petición, de D32 y de la falta de eventos (§3, §4, §6 y §7) quedó superado. No es válida para el producto: es anterior a ADR 0003
> a 0006, que rediseñaron la federación, los pillars, la comunicación entre
> villages y los nombres (el producto se llama Meseret). Lo vigente está en
> [`docs/vision.md`](vision.md), [`docs/roadmap.md`](roadmap.md) y
> [`docs/nombres.md`](nombres.md). En particular, §9 está superado: los «se
> hace» #5 y #6 los reemplazan R1 y R2, y `Membership` va en `ochre`, en la
> village, no en `communities`.

Resumen del estado del proyecto para decidir infraestructura y despliegue.
Se escribió el 2026-12-24 sobre `main` en `d6329bf` (merge de #104). Las
fuentes son el código, `docs/roadmap.md`, `docs/adr/`,
`docs/harness-adoption.md` y su archivo, y los PRs mergeados (#18 a #104).

La visión de producto, con el modelo de hub y servidores de comunidad de
ADR 0003 y el glosario, está en [`docs/vision.md`](vision.md).

Convenciones:

- **Sin confirmar**: el dato no se pudo verificar en el código, o depende de
  un valor por defecto de una biblioteca o del sistema que el código no fija
  y ningún test cubre.
- **Deducido**: es una consecuencia del código, pero no se probó en
  ejecución.
- Las decisiones se citan como en el roadmap: D1 a D33, ADR 0001 y 0002, y
  los «se hace» de `docs/harness-adoption.md`.

---

## 1. Estructura

### 1.1 Crates del workspace

Son 18 crates (`Cargo.toml`, `members`). La toolchain es
`nightly-2026-11-19` (`rust-toolchain.toml`), con edición 2024,
`unsafe_code = "forbid"`, y `unwrap_used`, `todo`, `unimplemented` y
`dbg_macro` en `deny`.

| Crate (paquete) | Capa | Depende de (solo internas y principales externas) |
|---|---|---|
| `kernel` | Kernel | nada (solo std) |
| `edge/http` (`edge-http`) | Edge | `kernel`, `axum`, `serde`, `serde_json` |
| `infrastructure/stderr` (`infrastructure-stderr`) | Infraestructura compartida (capacidad del kernel) | `kernel` |
| `infrastructure/system` (`infrastructure-system`) | Infraestructura compartida | `kernel` |
| `infrastructure/uuid` (`infrastructure-uuid`) | Infraestructura compartida | `kernel`, `uuid` (v4) |
| `contexts/bizmoune/domain` (`bizmoune-domain`) | Contexto `bizmoune`, dominio | `kernel` |
| `contexts/bizmoune/application` (`bizmoune-application`) | Contexto `bizmoune`, aplicación | `bizmoune-domain`, `kernel` |
| `contexts/bizmoune/infrastructure` (`bizmoune-infrastructure`) | Contexto `bizmoune`, infraestructura (en memoria y seguridad) | `bizmoune-application`, `bizmoune-domain`, `kernel`, `argon2`, `hmac`, `sha2`, `jsonwebtoken`, `rand`, `tokio` (`full`) |
| `contexts/bizmoune/infrastructure-postgres` | Contexto `bizmoune`, infraestructura de tecnología | `bizmoune-application`, `bizmoune-domain`, `kernel`, `sqlx`, `time` |
| `contexts/bizmoune/infrastructure-smtp` | Contexto `bizmoune`, infraestructura de tecnología | `bizmoune-application`, `bizmoune-domain`, `kernel`, `lettre` (tokio y rustls) |
| `contexts/bizmoune/api` (`bizmoune-api`) | Contexto `bizmoune`, adaptador driving HTTP | `bizmoune-application`, `edge-http`, `kernel`, `axum`, `serde` |
| `contexts/amenope/domain` (`amenope-domain`) | Contexto `amenope`, dominio | nada (ni siquiera `kernel`) |
| `contexts/amenope/application` (`amenope-application`) | Contexto `amenope`, aplicación | `amenope-domain`, `kernel` |
| `contexts/amenope/infrastructure` (`amenope-infrastructure`) | Contexto `amenope`, infraestructura (en memoria) | `amenope-application`, `amenope-domain`, `kernel` |
| `contexts/amenope/infrastructure-postgres` | Contexto `amenope`, infraestructura de tecnología | `amenope-application`, `amenope-domain`, `kernel`, `sqlx` |
| `contexts/amenope/api` (`amenope-api`) | Contexto `amenope`, adaptador driving HTTP | `amenope-application`, `edge-http`, `kernel`, `axum`, `serde` |
| `apps/oasis` (paquete y binario `oasis`) | App (composition root) | todos los anteriores salvo los dominios, más `tokio` (`full`), `tower-http` (`catch-panic`, `trace`) y `dotenvy` |
| `tools/architecture` (`architecture`) | Herramienta (tests de arquitectura del harness) | `syn`, `toml`, `proc-macro2` |

`kernel` define las capacidades transversales: `Clock`, `IdGenerator` y
`FaultReporter`, los marcadores `ValueObject`, `Entity`, `AggregateRoot` y
`DomainEvent`, y `Fault`, `Failure` y `BoxFuture`. `DomainEvent` existe, pero
ningún tipo lo implementa: no hay eventos.

### 1.2 Contextos delimitados

| Contexto | Responsabilidad | Agregados | Casos de uso |
|---|---|---|---|
| `bizmoune` | Cuentas, credenciales y acceso: alta, verificación por código, login y emisión y verificación del JWT | `Account` | `RegisterAccount`, `VerifyAccount`, `ResendVerificationCode`, `AuthenticateAccount` (comandos); `IdentifyAccount`, `VerifyAccessToken` (consultas); `IssueVerificationCodeWorkflow` (lo comparten alta y reenvío) |
| `amenope` | Directorio de villages: alta de una entrada con slug único | `VillageEntry` | `RegisterVillage` |

**Cómo se relacionan.** No hay llamadas, puertos ni eventos entre contextos.
La única relación pasa por el borde HTTP:

- `BizmouneApi::protect` envuelve las rutas de `amenope` con el middleware de
  autenticación. Verifica el `Bearer` e inserta `edge_http::AuthenticatedAccount
  { account_id }` como extensión. `amenope` no depende de `bizmoune`
  (HEX-1): lo arma el composition root (`bizmoune.protect(amenope.protected())`).
- `amenope` guarda el `sub` del token como `RegistrantId` (UUID canónico, no
  nil). No comprueba que la cuenta exista: lo fija
  `create_does_not_require_the_subject_to_be_a_registered_account`.
- Cada contexto tiene su propia base de PostgreSQL. No hay claves foráneas ni
  joins entre ellas (PER-2, ADR 0001 y 0002).
- Los flujos entre contextos que prevé ADR 0002 (baja de la cuenta dueña,
  nombre del dueño para mostrar) no existen. Dónde vive el contrato de los
  eventos es una decisión diferida.

### 1.3 Composition root (`apps/oasis`)

`main.rs`:

1. `oasis healthcheck` (primer argumento): hace `GET /health` a
   `127.0.0.1:3000` con 2 s de timeout, sin cargar la configuración. Sale con
   0 o 1.
2. `AppConfig::load()`: carga `.env` si existe (`dotenvy`) y lee las
   variables (§5.1). Un error escribe `Configuration error: …` en stderr y
   sale con 1.
3. `build_app(&config)`:
   - `containers::bizmoune::accounts(&identity_store)`: `InMemoryAccountAdapter` o
     `PostgresAccountAdapter::connect(url)`, que abre el pool y aplica las
     migraciones.
   - `containers::bizmoune::code_delivery(&smtp)`: `SmtpVerificationCodeDeliveryAdapter`.
     No conecta al construirse. Un `SMTP_FROM` que no es una dirección es un
     error de arranque.
   - `BizmouneAdapters::production(...)`: Argon2, UUID v4, código con `rand`,
     HMAC con `VERIFICATION_CODE_KEY`, `SystemClockAdapter` y JWT HS256.
   - `containers::amenope::repository(&directory_store)`: en memoria o
     Postgres.
   - `AppContainer::build`: arma los handlers, calcula **una vez por
     proceso** el hash señuelo de Argon2 (D6) y crea **un**
     `InMemoryRateLimiterAdapter` compartido por todas las rutas limitadas.
     Fija `StderrFaultReporterAdapter` como `FaultReporter`.
   - `Server::build`: `/health`, rutas públicas de `bizmoune` y rutas protegidas
     de `amenope`. Capas: `CatchPanicLayer` (500 `INTERNAL_ERROR` y
     reporte) por dentro de `TraceLayer`.
   - Un `Fault` aquí se reporta en stderr y el proceso sale con 1.
4. Escucha en `0.0.0.0:3000`. El puerto es una constante (`PORT`), no se
   configura. Sirve con `into_make_service_with_connect_info` (la IP de la
   conexión, para los límites).

**Cómo se eligen los adaptadores.** Solo los dos almacenes son
configurables: `IDENTITY_STORE` y `DIRECTORY_STORE` (`memory` o `postgres`). El
resto está fijo en el código. `build_app_with` (tests HTTP) recibe
`BizmouneAdapters` con dobles y usa siempre `amenope` en memoria. Los dobles
vienen de la feature `testing`, activa solo en `[dev-dependencies]`.

**Lo que no hay en el servidor** (verificado por búsqueda en el código):
apagado ordenado (`with_graceful_shutdown`, manejo de SIGTERM), timeout por
petición, límite de cuerpo configurado (rige el de axum por defecto, 2 MB,
sin confirmar), CORS, cabeceras de seguridad, TLS en el servidor y
`tracing-subscriber` (ver §5.4).

---

## 2. Funcionalidades

### 2.1 Endpoints HTTP

Todos los errores propios son Problem Details (`application/problem+json`):
`type`, `title`, `status`, `detail` (el mensaje para el cliente) y `code`
(estable). Excepciones:

- el 500 (`INTERNAL_ERROR`) y el 401 del middleware (`IDENTITY_UNAUTHENTICATED`)
  van sin `detail` (D14, D22);
- el 401 de `POST /villages/register` sin extensión de identidad (si se
  montara sin el middleware) va sin `code`;
- los rechazos del extractor `Json` de axum (JSON malformado 400, sin
  `Content-Type: application/json` 415, campo faltante o de otro tipo 422)
  **no** son Problem Details: es la respuesta por defecto de axum, en texto
  plano;
- un método no admitido responde 405 (`auth_routes_only_accept_post`).

Una ruta desconocida responde 401 sin token y 404 con un token válido,
porque el middleware también envuelve el fallback.

Los límites se aplican en `bizmoune-api`, antes del caso de uso, en ventanas
fijas por instancia (D31). Al superarlos: 429 `IDENTITY_RATE_LIMITED` con
`Retry-After` en segundos (redondeado hacia arriba, mínimo 1).

| Método y ruta | Autenticación | Cuerpo de entrada | Respuestas | Límites (por defecto) |
|---|---|---|---|---|
| `GET /health` | No | — | 200 sin cuerpo | No |
| `POST /auth/register` | No | `{ "username", "email", "password" }` | 201 `{ "uuid", "username", "email" }`. 400 `IDENTITY_PASSWORD_TOO_SHORT`, `IDENTITY_INVALID_USERNAME`, `IDENTITY_INVALID_EMAIL` (en ese orden). 409 `IDENTITY_ACCOUNT_EMAIL_ALREADY_EXISTS`, `IDENTITY_ACCOUNT_USERNAME_ALREADY_EXISTS` (primero el email). 429. 500. | 5 por hora por IP |
| `POST /auth/verify` | No | `{ "email", "validation_code": u32 }` | 200 con cuerpo `null` (D11). 404 `IDENTITY_ACCOUNT_NOT_FOUND` (email desconocido o malformado, D10, D27). 400 `IDENTITY_INVALID_CODE_VALIDATION` (fuera de 100000–999999). 400 `IDENTITY_WRONG_VERIFICATION_CODE` (código incorrecto, intentos 1 a 4). 400 `IDENTITY_VERIFICATION_CODE_EXPIRED` (quinto intento fallido, vencido o agotado, D29). 409 `IDENTITY_ACCOUNT_ALREADY_VERIFIED` (D21). 429. 500. | 20 por minuto por IP. Por cuenta, 5 intentos por código (D25) |
| `POST /auth/verification-code/resend` | No | `{ "email" }` | 202 sin cuerpo. 404 `IDENTITY_ACCOUNT_NOT_FOUND`. 409 `IDENTITY_ACCOUNT_ALREADY_VERIFIED`. 429. 500, también si falla la entrega SMTP. | 10 por hora por IP; 1 por minuto y 5 por hora por cuenta (el email en minúsculas y sin espacios, como digest de 64 bits) |
| `POST /auth/identify` | No | `{ "identify" }` (email o username) | 200 `{ "username", "status": "registered" \| "active" }`. 404 `IDENTITY_ACCOUNT_NOT_FOUND` (desconocido o malformado). 429. 500. | 20 por minuto por IP |
| `POST /auth/authenticate` | No | `{ "username", "password" }` | 200 `{ "token" }`. 401 `IDENTITY_LOGIN_FAILED` (username desconocido, malformado o un email, o contraseña incorrecta; mismo costo por el señuelo, D6). 401 `IDENTITY_CANNOT_AUTHENTICATE` (cuenta sin verificar y contraseña correcta). 429. 500. | 10 por minuto por IP; 5 por minuto por identificador desde cada IP (`Username::lookup_key`) |
| `POST /villages/register` | `Authorization: Bearer <JWT>` | `{ "slug", "name", "is_public": bool }` | **200** (no 201) `{ "id", "name", "slug" }`. 401 `IDENTITY_UNAUTHENTICATED` (sin token, otro esquema, token inválido o vencido). 400 `DIRECTORY_INVALID_VILLAGE_SLUG`, `IDENTITY_INVALID_ACCOUNT_ID_FORMAT`, `IDENTITY_INVALID_ACCOUNT_ID` (sujeto nil), `DIRECTORY_INVALID_VILLAGE_NAME`. 409 `DIRECTORY_SLUG_ALREADY_EXISTS`. 500. | **Ninguno** |

Orden de las validaciones de `create`: formato del slug, slug ocupado (409),
formato del sujeto, nombre, `insert`. El middleware corre antes de extraer el
cuerpo (`middleware_runs_before_body_extraction`).

Si el limitador falla (tope de claves alcanzado) o falta la dirección de la
conexión, la ruta responde 500 `INTERNAL_ERROR`: falla cerrado, nunca deja
pasar sin límite.

No hay endpoints de lectura de comunidades, de perfil, de cambio o
recuperación de contraseña, de cierre de sesión ni de refresco de token.

### 2.2 Flujos de punta a punta

**Alta** (`POST /auth/register`, `RegisterAccountHandler`):

1. Límite por IP.
2. `AccountFactory::draft`: política de contraseña (8 caracteres o más,
   contados como caracteres), `Username::new` y `Email::new`.
3. `find_by_email` y `find_by_username`: fallo rápido con 409. La garantía
   es el paso 6.
4. Hash Argon2 de la contraseña (en el pool bloqueante de tokio).
5. Id UUID v4. `IssueVerificationCodeWorkflow`: código de 6 dígitos con
   `rand`, HMAC-SHA256 ligado al id y `issued_at` del reloj.
6. `Account::create` en `Registered` e `insert`. `EmailTaken` o
   `UsernameTaken` es 409 (índice único de la base).
7. **Entrega del código por SMTP dentro de la misma petición** (timeout de
   10 s). Si falla, el handler reporta el `Fault` en stderr y responde 201
   igual (D32, desviación aceptada de ERR-4). No hay reintento: el usuario
   pide un reenvío.

**Reenvío** (`POST /auth/verification-code/resend`, `ResendVerificationCodeHandler`):

1. Límites por IP, por cuenta por minuto y por cuenta por hora.
2. Carga por email. `Account::renew_code` emite un código nuevo: digest,
   `issued_at` y 0 intentos. El anterior deja de servir.
3. `save` con concurrencia optimista. Ante `Stale`, recarga y reaplica,
   hasta 3 veces (D26). Después, 500.
4. Entrega SMTP dentro de la petición. Si falla, 500 (el cliente reintenta).
   El código ya quedó guardado.

**Verificación** (`POST /auth/verify`, `VerifyAccountHandler`):

1. Límite por IP.
2. `Email::new`; si es inválido, 404.
3. Bucle de hasta 3 intentos (D26): carga, `CodeValidation::new` (400 si
   está fuera de rango), HMAC del código con el id, y
   `Account::confirm(digest, now)`:
   - cuenta activa: 409;
   - vencido (más de 30 min) o agotado: 400 `IDENTITY_VERIFICATION_CODE_EXPIRED`,
     sin guardar;
   - correcto: `Active`, se guarda y responde 200;
   - incorrecto: suma un intento, **se guarda** y responde 400
     `IDENTITY_WRONG_VERIFICATION_CODE`, o `…_EXPIRED` si fue el quinto
     (desviación aceptada de ERR-2).
4. `Stale` en el `save`: vuelve a empezar desde la carga.

**Login en dos pasos** (el cliente encadena dos endpoints; el servidor no
guarda estado entre ellos):

1. `POST /auth/identify` con email o username: responde el username tal
   como se registró y el estado (`registered` o `active`). Revela si el
   identificador existe (aceptado en D27, con límite por IP).
2. `POST /auth/authenticate` con username y contraseña: busca por la clave
   canónica del username (D13, D33). Si no existe, verifica contra el
   señuelo (D6). Si la contraseña es correcta y la cuenta está activa, emite
   un JWT HS256 con `sub` (id de la cuenta) y `exp`. **Solo username**: un
   email responde 401.

**Alta de una village en el directorio** (`POST /villages/register`, `RegisterVillageHandler`):

1. Middleware: `Bearer`, verificación del JWT (firma HS256, `exp` y `sub`
   obligatorios). Con un token válido, inserta `AuthenticatedAccount`.
2. Slug (normalizado), `find_by_slug` (409), `RegistrantId` desde el `sub`,
   nombre, id UUID v4, `VillageEntry::create` (versión 0) e `insert`.
   `SlugTaken` es 409.

### 2.3 Modelo de dominio

**`Account` (`bizmoune`).** Campos: `AccountId`, `Username`, `Email`,
`HashedPassword`, `AccountStatus` y `version`.

| Elemento | Invariantes |
|---|---|
| `Username` | Se compone la forma descompuesta de Latin-1 con una tabla. Solo admite `A`–`Z`, `a`–`z`, U+00C0–U+00FF sin `×` ni `÷`, dígitos, `.`, `_` y `-`. De 3 a 32 caracteres, contados sobre la forma compuesta y recortada. `value()` conserva la forma escrita. `key()` (unicidad y búsqueda) compone, pasa a minúsculas y pliega «ß» en «ss»: equivale a NFKC_Casefold dentro del conjunto (D33) |
| `Email` | Recortado y en minúsculas. Exactamente una `@`, partes no vacías y un `.` en el dominio. **Sin largo máximo** |
| Contraseña | 8 caracteres o más (`PasswordPolicy`), **sin máximo** |
| `HashedPassword` | Cadena PHC de Argon2. `Debug` oculto |
| `CodeValidation` | De 100000 a 999999. `Debug` oculto |
| `PendingCode` | `CodeDigest` (32 bytes, comparación en tiempo constante, `Debug` oculto), `issued_at` y `failed_attempts` (0 a 5). Vence a los 30 min (`CODE_LIFETIME`) y se agota a los 5 fallos (`MAX_FAILED_ATTEMPTS`) |
| `version` | Con la que se cargó (D26). Alta en 0. La sube el almacén, nunca el agregado |

Estados y transiciones:

| Desde | Operación | Hacia |
|---|---|---|
| — | `create` | `Registered { pending }` |
| `Registered` | `confirm` con el código correcto y vigente | `Active` |
| `Registered` | `confirm` con un código incorrecto | `Registered`, con un intento más (se guarda) |
| `Registered` | `renew_code` | `Registered`, con un código nuevo, 0 intentos y 30 min |
| `Active` | `confirm` o `renew_code` | error `AlreadyVerified` |
| `Active` | `authenticate` | permitido (solo `Active` inicia sesión) |

No hay borrado, suspensión, expiración de cuentas sin verificar ni fecha de
alta guardada.

**`VillageEntry` (`amenope`).** Campos: `VillageId`, `RegistrantId`,
`VillageSlug`, `VillageName`, `public` y `version`.

| Elemento | Invariantes |
|---|---|
| `VillageSlug` | Recortado. De 3 a 32 bytes. Solo letras ASCII y `-` (**sin dígitos**), en minúsculas, sin `-` al principio ni al final y sin `--` |
| `VillageName` | Recortado. De 5 a 64 caracteres |
| `RegistrantId` | UUID canónico 8-4-4-4-12 con guiones, en cualquier caso (se guarda en minúsculas), no nil (D2 a, D17) |

Sin estados: solo existe el alta. `Membership` está previsto (ADR 0002) y
no tiene código.

---

## 3. Persistencia

### 3.1 Esquema

Una base por contexto (`bizmoune` y `amenope`), con su propio usuario, en una
instancia compartida de PostgreSQL 16 (ADR 0001 y 0002). En desarrollo las
crea `docker/postgres/init.sql`, que también hace
`REVOKE CONNECT … FROM PUBLIC`. En otros entornos, quién crea las bases y
los usuarios **no está definido en el repo**.

**Tabla `accounts` (base `bizmoune`)**

| Columna | Tipo | Notas |
|---|---|---|
| `id` | `TEXT` | `PRIMARY KEY` (UUID v4 como texto) |
| `username` | `TEXT NOT NULL` | Forma escrita |
| `username_key` | `TEXT NOT NULL` | `Username::key()`, calculada en el dominio. `UNIQUE` (`accounts_username_key_key`) |
| `email` | `TEXT NOT NULL` | Normalizado. `UNIQUE` (`accounts_email_key`) |
| `password_hash` | `TEXT NOT NULL` | PHC de Argon2 |
| `status` | `TEXT NOT NULL` | `CHECK IN ('registered', 'active')` |
| `code_digest` | `BYTEA` | `CHECK octet_length = 32` |
| `code_issued_at` | `TIMESTAMPTZ` | `CHECK isfinite AND < '10000-01-01'` |
| `code_failed_attempts` | `SMALLINT` | `CHECK BETWEEN 0 AND 5` |
| `version` | `BIGINT NOT NULL DEFAULT 0` | `CHECK >= 0` |

`accounts_pending_code_check`: las tres columnas del código existen juntas,
y solo si `status = 'registered'`.

**Tabla `village_entries` (base `amenope`)**

| Columna | Tipo | Notas |
|---|---|---|
| `id` | `TEXT` | `PRIMARY KEY` |
| `owner_id` | `TEXT NOT NULL` | Sin `REFERENCES` (PER-2) |
| `slug` | `TEXT NOT NULL` | `UNIQUE` (`village_entries_slug_key`) |
| `name` | `TEXT NOT NULL` | |
| `is_public` | `BOOLEAN NOT NULL` | |
| `version` | `BIGINT NOT NULL DEFAULT 0` | `CHECK >= 0` |

No hay índices secundarios ni columnas de auditoría (`created_at`,
`updated_at`) en ninguna de las dos.

**Migraciones** (sqlx, embebidas en el binario con `sqlx::migrate!`, aplicadas
por cada instancia al arrancar, en la tabla `_sqlx_migrations` de cada base):

| Contexto | Migración | Qué hace |
|---|---|---|
| `bizmoune` | `20261211000000_create_accounts` | Tabla con `verification_code INTEGER` en claro |
| `bizmoune` | `20261222000000_add_accounts_version` | Columna `version` (D26) |
| `bizmoune` | `20261223000000_hash_verification_code` | Pasa a `code_digest`, `code_issued_at` y `code_failed_attempts`; invalida los códigos en claro; **`DROP COLUMN verification_code`** |
| `amenope` | `20261211000000_create_communities` | Tabla `communities` |
| `amenope` | `20261222000000_add_communities_version` | Columna `version` |
| `amenope` | `20270101000000_rename_communities_to_village_entries` | La tabla pasa a `village_entries`, con sus restricciones (R4b) |

No hay migraciones de bajada. La migración de D33 no existe: la clave se
calcula en el dominio, así que las filas con «ß» o con acentos descompuestos
quedan como `Fault` al leerlas (se vacían las bases de desarrollo).

**Concurrencia optimista (D26).** `save` es un solo
`UPDATE … WHERE id = $1 AND version = $2` que sube la versión en 1. Si no
afecta filas, una lectura distingue un id desconocido o una clave única
cambiada (`Fault`) de otra versión (`Stale`). `insert` traduce la violación
de cada restricción única, por su nombre, a `EmailTaken`, `UsernameTaken` o
`SlugTaken`.

**Pool.** `PgPoolOptions::new().connect(url)` sin opciones: rigen los valores
por defecto de sqlx 0.8 (10 conexiones como máximo, 30 s para adquirir una;
**sin confirmar**, no los fija el código). Son dos pools por instancia, uno
por contexto. Al arrancar no hay reintento: si la base no responde, el
proceso sale.

### 3.2 Adaptadores por puerto

| Puerto (capa) | Producción | Otros adaptadores | Dobles de test (`testing`) | Cómo se elige |
|---|---|---|---|---|
| `AccountRepository` (bizmoune) | `PostgresAccountAdapter` | `InMemoryAccountAdapter` | `FakeAccountAdapter` (`stale_saves`, `overtaken_on_save_by`) | `IDENTITY_STORE` (`memory` o `postgres`), obligatoria |
| `VillageEntryRepository` (amenope) | `PostgresVillageEntryAdapter` | `InMemoryVillageEntryAdapter` | `FakeVillageEntryAdapter` | `DIRECTORY_STORE`, obligatoria |
| `PasswordHashingService` (bizmoune) | `Argon2PasswordHashingAdapter` | — | `FixedPasswordHashingAdapter`, `SpyPasswordHashingAdapter` | Fijo |
| `VerificationCodeService` (bizmoune) | `RandVerificationCodeAdapter` | — | `FixedVerificationCodeAdapter`, `FakeVerificationCodeAdapter` | Fijo |
| `VerificationCodeHashingService` (bizmoune) | `HmacVerificationCodeHashingAdapter` | — | `SpyVerificationCodeHashingAdapter` | Fijo |
| `VerificationCodeDeliveryGateway` (bizmoune) | `SmtpVerificationCodeDeliveryAdapter` | — | `SpyVerificationCodeDeliveryAdapter` | Fijo; el servidor por `SMTP_*` |
| `AccessTokenService` (bizmoune) | `JwtAccessTokenAdapter` | — | `FakeAccessTokenAdapter` | Fijo |
| `Clock` (kernel) | `SystemClockAdapter` | — | `FakeClockAdapter` | Fijo |
| `IdGenerator` (kernel) | `UuidIdGeneratorAdapter` | — | sí | Fijo |
| `FaultReporter` (kernel) | `StderrFaultReporterAdapter` | — | spies en los tests | Fijo |
| `RateLimiter` (edge-http, desviación aceptada de RS-1) | `InMemoryRateLimiterAdapter` | — | `FakeRateLimiterAdapter` (`failing()`) | Fijo |

### 3.3 Baterías de contrato

Son macros en `contexts/*/application/src/testing/contracts/` y en
`edge/http/src/testing.rs`. Cada implementación de un puerto corre la misma
batería (TDD-2).

| Batería | Casos | Corre contra | Dónde corre |
|---|---|---|---|
| `account_repository_contract!` | 25 en Postgres | `FakeAccountAdapter`, `InMemoryAccountAdapter`, `PostgresAccountAdapter` | Fake y en memoria en `cargo test`; Postgres con `#[ignore]` en `rust-containers` |
| `village_entry_repository_contract!` | 15 | `FakeVillageEntryAdapter`, `InMemoryVillageEntryAdapter`, `PostgresVillageEntryAdapter` | Igual |
| `verification_code_delivery_gateway_contract!` | 2 | `SpyVerificationCodeDeliveryAdapter`, `SmtpVerificationCodeDeliveryAdapter` | SMTP contra Mailpit en `rust-containers` |
| `password_hashing_service_contract!` | 4 | Argon2, Fixed, Spy | `cargo test` |
| `access_token_service_contract!` | 6 | JWT, Fake | `cargo test` |
| `verification_code_service_contract!` | 1 | Rand, Fixed, Fake | `cargo test` |
| `verification_code_hashing_service_contract!` | 3 | HMAC, Spy | `cargo test` |
| `rate_limiter_contract!` | 4 | `InMemoryRateLimiterAdapter`, `FakeRateLimiterAdapter` | `cargo test` |

Incluyen altas duplicadas y concurrentes en hilos reales
(`concurrent_inserts_of_a_key_keep_one`, `concurrent_inserts_of_a_slug_keep_one`)
y `save` concurrentes (`concurrent_saves_of_a_version_keep_one`, 8 hilos).
Aparte de las baterías, cada crate Postgres tiene `corrupt_data.rs` (filas
corruptas son `Fault`) y `fault_detail.rs` (el `Fault` no lleva datos de
filas). *(2027-01-01)* Desde R4b, `amenope-infrastructure-postgres` tiene
además `rename_to_village_entries.rs`, que prueba la migración del renombre
sobre una fila escrita antes. Las de Postgres crean una base nueva por test desde
`TEST_DATABASE_URL`.

---

## 4. Seguridad

### 4.1 Mecanismos

| Tema | Cómo está hoy | Fuente |
|---|---|---|
| Contraseñas | Argon2 con `Argon2::default()` y sal aleatoria (`OsRng`), en `spawn_blocking`. Los parámetros son los por defecto del crate `argon2` 0.5 (Argon2id, m = 19 MiB, t = 2, p = 1; **sin confirmar**, el código no los fija). Mínimo 8 caracteres, sin máximo | `argon2_password_hashing.rs` |
| Login sin enumeración por tiempo | Una cuenta inexistente verifica contra un hash señuelo calculado al arrancar, con los mismos parámetros (D6). Si falla el hash del señuelo, el servidor no arranca | `containers/bizmoune.rs`, `AuthenticateAccountHandler` |
| JWT | HS256 con `JWT_SECRET` (32 bytes o más). Claims `sub` y `exp`, obligatorios; sin `iss`, `aud`, `iat` ni `jti`. Vida: `JWT_EXPIRATION_TIME` segundos. Sin refresco, sin revocación y sin rotación de clave (una sola clave, sin `kid`). Margen de reloj: el por defecto de `jsonwebtoken` 9 (60 s, **sin confirmar**). Todo rechazo del token es el mismo 401 (D22) | `jwt_access_token.rs`, `authenticate.rs` |
| Código de verificación | 6 dígitos uniformes (`rand::thread_rng`). Se guarda solo su HMAC-SHA256 con `VERIFICATION_CODE_KEY` (32 bytes o más), sobre un prefijo de dominio, el largo del id (8 bytes), el id y el código. Comparación en tiempo constante. Vence a los 30 min. Se agota al quinto fallo, que se guarda antes de responder (D24, D25, D29). Cambiar la clave invalida los códigos pendientes | `hmac_verification_code_hashing.rs`, `pending_code.rs` |
| Límites de frecuencia | Ventana fija por clave, en memoria, por instancia (D31; ver §2.1). IPv6 se agrupa por /64. `X-Forwarded-For` solo se usa con `RATE_LIMIT_TRUSTED_PROXY_HOPS` > 0. Las claves que vienen del texto del cliente son un digest de 64 bits. Tope de claves: `RATE_LIMIT_MAX_ENTRIES`; al alcanzarlo, una clave nueva responde 500 | `edge/http/src/rate_limit.rs`, `client_ip.rs`, `bizmoune-api/src/rate_limits.rs` |
| Saneamiento de errores | `Fault` es opaco: `Display` dice `unexpected failure`. El 500 no lleva `detail`. Postgres: `sql_fault` guarda solo SQLSTATE, restricción y tabla, sin `DETAIL` ni mensaje. SMTP: solo la clase y el código de respuesta. El `Debug` de `JwtConfig`, `Store` (URL), `VerificationCodeKey`, los DTOs con contraseña o código, `HashedPassword`, `CodeValidation` y `CodeDigest` oculta el secreto | `kernel/src/fault.rs`, `sql_fault.rs`, `smtp_fault.rs` |
| Problem Details | RFC 9457 en `edge-http` (`Problem`, `UnexpectedProblem`). Solo `unexpected()` construye un 500, y siempre lo reporta. Los pánicos van por `CatchPanicLayer` al mismo 500 | `edge/http/src/problem.rs`, `server.rs` |
| Secretos en la imagen | Ninguno: todo llega por variables de entorno; `.env` está en `.dockerignore` y fuera del índice. `JWT_SECRET` se rotó después de salir del repo (ERR-4.1, confirmado en P4) | `Dockerfile`, `docs/harness-adoption.md` |

### 4.2 Aceptado, con su motivo

| Qué | Motivo | Disparador de reevaluación |
|---|---|---|
| Enumeración de cuentas por `identify` (y por `verify`, `resend` y `register`) (D27) | El login en dos pasos revela si un identificador está registrado, no a qué comunidades pertenece. Se mitiga con límite por IP | Que estar registrado sea un dato sensible, o abuso detectado de `identify` |
| Límite por cuenta del reenvío antes de saber si existe (D31) | Un tercero puede gastar los 5 por hora de una víctima desde varias IPs; lo frena el límite por IP | Abuso del reenvío |
| Límite por identificador de `authenticate` por identificador más IP (D31) | Evita que alguien bloquee el login de otra persona; se acepta que un ataque distribuido avance más | Intentos distribuidos contra una cuenta (salida prevista: contador global solo de fallos) |
| Ventanas fijas (D31) | Lo más simple; en el borde entre ventanas pueden pasar hasta el doble del umbral | Que moleste: ventana deslizante detrás de la misma interfaz |
| Limitador en `edge-http` con adaptador en memoria (desviación de RS-1, HEX-5, HEX-7) | No hay otro lugar válido en el harness para un puerto del borde con adaptador compartido. La clave del email del reenvío repite la normalización de `Email::new` en `bizmoune-api`, y ningún test detecta si divergen | Respuesta de ai-harness a la propuesta, o más de una instancia |
| `RegisterAccountHandler` invoca el `FaultReporter` (desviación de ERR-4, D32) | La cuenta ya está guardada; un 500 mentiría sobre un alta que ocurrió | Eventos de dominio y outbox |
| `verify` guarda el intento fallido y responde una hoja de error (desviación de ERR-2) | El intento fallido es el estado que exige D25 | Respuesta de ai-harness, u otro caso de uso que guarde antes de responder un error |
| Señuelo y parámetros de Argon2 (R2) | Hoy cuestan lo mismo | Subir `argon2` o cambiar sus parámetros |
| Costura pública de `build_app_with` y `BizmouneAdapters` (HEX-2) | El composition root recibe adaptadores por diseño; los dobles no llegan a producción | — |
| Tests de caracterización en `apps/oasis/tests/` (TDD-2) | Son la red de seguridad del contrato HTTP | — |

### 4.3 Observaciones que no están registradas en `docs/`

- **«`VERIFICATION_CODE_KEY` distinta de `JWT_SECRET`» no se verifica.** Lo
  dicen D24, el comentario de `AppConfig` y `.env.example`, pero
  `AppConfig::from_vars` no compara las dos claves: con el mismo valor, el
  servidor arranca.
- **La contraseña no tiene largo máximo.** Argon2 procesa lo que llegue,
  hasta el límite de cuerpo por defecto de axum (2 MB, sin confirmar). Los
  límites por IP de `register` y `authenticate` acotan cuántas veces.
- **`POST /villages/register` no tiene límite de frecuencia.**
- **El email no tiene largo máximo** en el dominio.
- **El email sigue en el `Debug` de `Account`** (pendiente en el roadmap, §9).
- **El `Debug` de `Fault` imprime la causa completa** (pendiente en el
  roadmap, §9).

---

## 5. Configuración y operación

### 5.1 Variables de entorno

Las lee `AppConfig::from_vars` al arrancar. Si falta una obligatoria o un
valor es inválido, el proceso escribe `Configuration error: Missing required
environment variable: X` (o `Invalid value for …`) en stderr y sale con 1.
No se imprime el valor.

| Variable | Obligatoria | Por defecto | Validación y efecto |
|---|---|---|---|
| `JWT_SECRET` | Sí | — | 32 bytes o más |
| `JWT_EXPIRATION_TIME` | Sí | — (compose pone 3600) | Entero `u64`, en segundos |
| `VERIFICATION_CODE_KEY` | Sí | — | 32 bytes o más. Que sea distinta de `JWT_SECRET` no se verifica (§4.3) |
| `IDENTITY_STORE` | Sí | — | `memory` o `postgres` |
| `IDENTITY_DATABASE_URL` | Si `IDENTITY_STORE=postgres` | — | No vacía. Si no conecta o no migra, el servidor reporta el `Fault` y sale |
| `DIRECTORY_STORE` | Sí | — | `memory` o `postgres` |
| `DIRECTORY_DATABASE_URL` | Si `DIRECTORY_STORE=postgres` | — | Igual que la de `bizmoune` |
| `SMTP_HOST` | Sí | — | No vacía |
| `SMTP_PORT` | Sí | — | Entero |
| `SMTP_FROM` | Sí | — | Tiene que ser una dirección (si no, falla `build_app`) |
| `SMTP_TLS` | Sí | — | `none`, `starttls` o `tls` |
| `SMTP_USERNAME`, `SMTP_PASSWORD` | Juntas o ninguna | ninguna | Si falta una de las dos, `Missing` de la otra |
| `RATE_LIMIT_IDENTIFY_PER_IP_PER_MINUTE` | No | 20 | Entero > 0; vacío vale el valor por defecto |
| `RATE_LIMIT_REGISTER_PER_IP_PER_HOUR` | No | 5 | Igual |
| `RATE_LIMIT_AUTHENTICATE_PER_IP_PER_MINUTE` | No | 10 | Igual |
| `RATE_LIMIT_AUTHENTICATE_PER_IDENTIFIER_PER_MINUTE` | No | 5 | Igual |
| `RATE_LIMIT_VERIFY_PER_IP_PER_MINUTE` | No | 20 | Igual |
| `RATE_LIMIT_RESEND_PER_IP_PER_HOUR` | No | 10 | Igual |
| `RATE_LIMIT_RESEND_PER_ACCOUNT_PER_MINUTE` | No | 1 | Igual |
| `RATE_LIMIT_RESEND_PER_ACCOUNT_PER_HOUR` | No | 5 | Igual |
| `RATE_LIMIT_TRUSTED_PROXY_HOPS` | No | 0 | Entero ≥ 0. Con 0 se ignora `X-Forwarded-For` |
| `RATE_LIMIT_MAX_ENTRIES` | No | 100000 (unos 10 MB, según `.env.example`) | Entero > 0 |

Solo para `docker compose` (no las lee el servidor): `APP_PORT` (3000),
`MAILPIT_UI_PORT` (8025) y `MAILPIT_SMTP_PORT` (1025). Solo para los tests
contra contenedores: `TEST_DATABASE_URL`, `TEST_SMTP_URL` y
`TEST_MAILPIT_API_URL`.

No configurables: el puerto (3000), la dirección de escucha (`0.0.0.0`), el
pool de Postgres, el timeout de SMTP (10 s), la vida del código (30 min), los
intentos (5), los parámetros de Argon2 y el nivel de log (no hay logs de
nivel, ver §5.4).

### 5.2 Docker y docker-compose

**`Dockerfile`** (multi-stage):

- `toolchain`: `debian:trixie-slim`, rustup con la nightly de
  `rust-toolchain.toml` y `cargo-chef`.
- `planner` y `builder`: `cargo chef cook` de las dependencias y
  `cargo build --release --locked --package oasis --bin oasis`.
- Final: `gcr.io/distroless/cc-debian13:nonroot`, solo el binario en
  `/usr/local/bin/oasis`, `USER nonroot`, `EXPOSE 3000`,
  `HEALTHCHECK` cada 10 s (timeout 3 s, inicio 5 s, 3 reintentos) con
  `oasis healthcheck`, y `ENTRYPOINT ["/usr/local/bin/oasis"]`.
- No tiene shell ni curl. Las migraciones van dentro del binario.
- El binario es PID 1 y no maneja SIGTERM: **deducido** que `docker stop`
  espera el período de gracia y termina con SIGKILL, cortando las peticiones
  en curso. No se probó.

**`docker-compose.yml`** (solo desarrollo local):

| Servicio | Imagen | Puertos | Notas |
|---|---|---|---|
| `db` | `postgres:16-alpine` | ninguno publicado | Volumen `db-data`. `init.sql` crea las bases `bizmoune` y `amenope` con sus usuarios (contraseñas de desarrollo). Healthcheck `pg_isready` |
| `mailpit` | `axllent/mailpit:v1.35.1` | 8025 (interfaz web), 1025 (SMTP) | Acepta todo y no entrega |
| `oasis` | build local (`kumenity-backend:dev`) | `${APP_PORT:-3000}:3000` | Espera a `db` y `mailpit` sanos. Almacenes fijos en `postgres`, SMTP a Mailpit sin TLS. `JWT_SECRET` y `VERIFICATION_CODE_KEY` salen de `.env`, sin valor por defecto |

### 5.3 CI y publicación

`.github/workflows/ci.yml` corre en cada PR, en los push a `main` y a
`development`, y en los tags `v*`. Con `concurrency` por ref, cancela la
ejecución anterior.

| Job | Qué hace | Timeout |
|---|---|---|
| `rust` | `cargo fmt --check`, `cargo clippy --workspace --all-targets --locked -D warnings` y `cargo test --workspace --locked` con `ARCH_REQUIRE_MATERIAL=1` | 15 min |
| `rust-containers` | Servicios Postgres 16 y Mailpit. Corre `cargo test -p <crate> -- --ignored` para cada crate `*-infrastructure-*`, y falla si no encuentra los tres esperados o si en alguno no corrió ningún test | 20 min |
| `docker` | Construye la imagen sin publicarla (caché de GHA), la arranca en memoria y espera a que quede `healthy` | 30 min |
| `publish` | Solo en un push a `main` o de un tag `v*`, con `needs` sobre los otros tres. Llama a `publish.yml` | 30 min |

**Checks obligatorios en `main`.** Verificado con la API de GitHub el
2026-12-24: el ruleset `main` (id 30242646, activo, creado el 2026-12-22)
exige `rust`, `rust-containers` y `docker`, con la política estricta (la rama
al día con `main`). También exige PR (sin aprobaciones obligatorias, solo
merge commit) y prohíbe borrar la rama y el push no fast-forward. El punto
1 de «Pendiente» de `docs/roadmap.md` decía que no se encontró ningún ruleset
y que `rust-containers` no era obligatorio; se corrigió en este mismo PR
(#105).

**GHCR (`publish.yml`, D28).** Publica `ghcr.io/kumelemuel/kumenity-backend-rust`
solo para `linux/amd64`, con el `GITHUB_TOKEN` (`packages: write` solo en ese
job):

- en `main`: etiquetas `<sha completo>` y `main`;
- en un tag `v*`: `<sha>` y el nombre del tag. Falla si el tag no está en
  `main` o no es una etiqueta de imagen válida;
- sin `latest`;
- con procedencia (`provenance: mode=max`), SBOM y etiquetas OCI `source`,
  `revision`, `version`, `created` y `title`.

Pendiente de verificar: la visibilidad del paquete (GitHub lo crea privado) y
el camino de los tags `v*`, que todavía no se usó.

`sync-development.yml` mantiene la rama `development` al día con `main`
después de cada push (fast-forward o merge, nunca force-push).

### 5.4 Logs y reporte de fallos

| Qué | Dónde | Formato |
|---|---|---|
| Error de configuración al arrancar | stderr | `Configuration error: …` (texto) |
| `Fault` al arrancar (base, migraciones, señuelo, `SMTP_FROM`) | stderr, por `StderrFaultReporterAdapter` | `unexpected failure: <detalle>: caused by: <causa>…` (texto, una línea por fallo) |
| `Fault` durante una petición (todo 500) | stderr, igual | Igual. No lleva método, ruta, id de petición ni hora |
| Fallo de SMTP en el alta (D32) | stderr, igual, desde el handler | Igual; la respuesta es 201 |
| Pánico en una petición | stderr, igual, con el mensaje del pánico, más el mensaje del hook de pánico por defecto de Rust (**sin confirmar**) | Texto |
| `Cannot bind …`, `Server error: …` | stderr | Texto |
| Peticiones (access log) | **En ningún lado.** `TraceLayer` está montado, pero no hay `tracing-subscriber` en el workspace (`Cargo.lock` no lo tiene), así que sus eventos no se escriben | — |

No hay logs estructurados (JSON), niveles, métricas, trazas distribuidas ni
id de correlación. `GET /health` es solo de liveness: no consulta Postgres ni
SMTP. Los disparadores de los ADRs que piden métricas (registros por minuto,
choques de `version`, latencia de descubrimiento) no tienen hoy de dónde
salir, salvo las consultas a Postgres (`count(*)`, `pg_stat_*`).

---

## 6. Supuestos de escala

Esta sección lista lo que hoy asume una sola instancia o un solo proceso, y
lo que pasaría con dos o más instancias detrás de un balanceador. Salvo que
se diga otra cosa, lo que pasaría está **deducido** del código.

### 6.1 Lo que asume una sola instancia o un solo proceso

| # | Supuesto | Dónde | Con dos o más instancias detrás de un balanceador |
|---|---|---|---|
| 1 | **Contadores de los límites en memoria del proceso** (D31) | `InMemoryRateLimiterAdapter`, uno por proceso | Cada instancia cuenta por su lado. Con un reparto uniforme, el límite efectivo es N veces el configurado (`register` pasa de 5 a 5·N por hora por IP; el reenvío, de 1 a N por minuto por cuenta). Un reinicio o un despliegue borra los contadores. `RATE_LIMIT_MAX_ENTRIES` es por instancia. La interfaz `RateLimiter` ya es asíncrona y devuelve `Fault`, así que admite un almacén compartido, pero no hay dónde ponerlo sin otra desviación (decisión diferida). |
| 2 | **La IP del cliente sale de la conexión** (`RATE_LIMIT_TRUSTED_PROXY_HOPS=0`) | `ClientIpSource` | Detrás de un balanceador, con el valor por defecto, todas las peticiones tienen la IP del balanceador: **los límites por IP pasan a ser globales** (5 altas por hora para todo el mundo, por instancia). Hay que fijar los saltos según la topología, y que el proxy escriba `X-Forwarded-For`. Con un valor mayor que la cantidad real de proxies, el cliente elige su IP. |
| 3 | **Entrega del correo dentro de la petición** | `RegisterAccountHandler`, `ResendVerificationCodeHandler` | No depende de la cantidad de instancias, pero escala mal: cada alta y cada reenvío mantiene la petición abierta durante el diálogo SMTP (hasta 10 s de timeout). Una caída del proveedor da 201 sin correo en el alta (solo una línea en stderr de una de las N instancias) y 500 en el reenvío. No hay cola ni reintento. |
| 4 | **Sin eventos de dominio ni outbox** | Ningún contexto emite eventos; `DomainEvent` no tiene implementaciones | Nada se pierde hoy porque nada se publica. Pero el primer flujo entre contextos (baja de la cuenta dueña, nombre del dueño) o la entrega del correo fuera de la petición (disparador de D32) piden una outbox en Postgres y un proceso que la consuma. Con varias instancias, ese consumidor necesita coordinación (bloqueo por fila o un único consumidor). |
| 5 | **Almacenes en memoria** (`IDENTITY_STORE=memory`, `DIRECTORY_STORE=memory`) | `InMemory*Adapter` | Cada instancia tendría sus propias cuentas y comunidades: inválido con más de una instancia (y con una, se pierde todo al reiniciar). Solo sirven para `cargo run` y los tests. En compose van fijos a Postgres. |
| 6 | **Migraciones al arrancar, en cada instancia** | `PostgresAccountAdapter::connect`, `PostgresVillageEntryAdapter::connect` | Arrancan a la vez y compiten por migrar. sqlx 0.8 toma por defecto un advisory lock de Postgres durante `run` (**sin confirmar**: el código no lo configura y ningún test lo cubre). El riesgo mayor es el despliegue gradual: una migración que borra o renombra columnas (como `hash_verification_code`, con `DROP COLUMN`) rompe las instancias viejas que siguen sirviendo. No hay convención expand/contract ni migraciones de bajada. |
| 7 | **Hash señuelo por proceso** (D6) | `containers::bizmoune::api` | Cada instancia calcula el suyo al arrancar. No rompe nada: el costo es el mismo. Agrega un hash Argon2 al tiempo de arranque. |
| 8 | **Reloj del sistema de cada instancia** | `SystemClockAdapter` (vencimiento del código, ventanas), `SystemTime::now()` (`exp` del JWT) | Un desfase entre instancias adelanta o atrasa el vencimiento de 30 min y el `exp` del token. Hace falta NTP en cada nodo. |
| 9 | **Secretos compartidos** | `JWT_SECRET`, `VERIFICATION_CODE_KEY` | Todas las instancias necesitan los mismos valores: un token o un código emitido en una tiene que validarse en otra. Rotar `JWT_SECRET` invalida todos los tokens a la vez (no hay `kid` ni clave anterior). Rotar `VERIFICATION_CODE_KEY` invalida los códigos pendientes. |
| 10 | **Sesión sin estado** | JWT HS256 sin revocación | Escala horizontalmente sin estado compartido, que es una ventaja. A cambio, un token robado vale hasta su `exp`, y una cuenta no se puede cerrar de forma remota. |
| 11 | **Pool de conexiones fijo** | `PgPoolOptions::new()` | Con los valores por defecto de sqlx (10 por pool, sin confirmar) y dos pools por instancia, son hasta 20 conexiones por instancia contra la misma instancia de Postgres. El `max_connections` por defecto de Postgres es 100 (sin confirmar en el entorno de destino). No es configurable sin cambiar código. |
| 12 | **Sin apagado ordenado ni readiness** | `main.rs`, `/health` | En un despliegue gradual, el balanceador puede seguir mandando tráfico a una instancia que se está deteniendo (sin drenaje), o a una que no llega a la base (`/health` responde 200 igual). |
| 13 | **Logs solo en stderr, sin correlación** | `StderrFaultReporterAdapter` | Con N instancias, los fallos quedan repartidos en N flujos de texto, sin id de petición ni ruta. Hace falta un recolector de logs del entorno, y no hay access log. |
| 14 | **Argon2 en el pool bloqueante de tokio** | `spawn_blocking` | La capacidad de login y alta por instancia la fija la CPU: unas decenas de ms por hash (según el propio código). Escala agregando instancias o CPU. Los límites por IP acotan el abuso. |

### 6.2 Puntos únicos de falla

| Componente | Qué cae si falla | Mitigación hoy | Disparador o decisión |
|---|---|---|---|
| **Instancia compartida de PostgreSQL** | Los dos contextos: todo endpoint salvo `/health`. Una carga alta en una base afecta a la otra | Ninguna en el repo: no hay réplicas, respaldos, PITR ni monitoreo definidos | ADR 0002, DR6: separar instancias si una base pasa del 70 % de la CPU o de las conexiones durante una semana. Separar es mover una base, porque cada contexto ya tiene la suya |
| **Servidor SMTP** (proveedor sin elegir, D23) | Alta sin correo (201 igual, D32) y reenvío en 500. No se puede verificar ninguna cuenta nueva | Ninguna (sin cola ni proveedor secundario) | Proveedor de producción: decisión diferida al destino del despliegue |
| **El proceso del servidor** (con una sola instancia) | Todo | `HEALTHCHECK` de Docker (liveness) | Se resuelve con varias instancias, pero eso activa los puntos 1, 2 y 6 de §6.1 |
| **`JWT_SECRET` y `VERIFICATION_CODE_KEY`** | Si se filtran, se pueden emitir tokens o calcular digests. Si se pierden, se invalidan todas las sesiones y códigos | Rotación manual, que invalida todo | — |
| **GHCR** | Nuevos despliegues (no la ejecución) | — | — |

---

## 7. Calidad

### 7.1 Tests

`cargo test --workspace --locked` sobre `d6329bf`, el 2026-12-24: **821 en
verde y 61 ignorados** (los que corren contra contenedores), sin fallos.

*(2027-01-01)* Las cantidades son las de esa fecha, aunque los archivos
lleven el nombre actual. Después, R4b sumó dos tests: `the_old_create_route_is_gone`
en `villages_api` (26) y `rename_to_village_entries` en
`amenope-infrastructure-postgres` (ignorado). Los demás cambios desde
`d6329bf` no se recontaron aquí.

| Tipo | Cantidad | Dónde |
|---|---|---|
| Unitarios de dominio | 115 | `bizmoune-domain` 82, `amenope-domain` 33 |
| Unitarios de aplicación (handlers con dobles, más las baterías sobre los Fake) | 187 | `bizmoune-application` 156, `amenope-application` 31 |
| Adaptadores en proceso (en memoria, Argon2, JWT, HMAC, `rand`, con sus baterías) | 75 | `bizmoune-infrastructure` 52 + 8 (`account_lifecycle`), `amenope-infrastructure` 15 |
| Unitarios de los crates Postgres y SMTP sin servicio | 14 | Postgres 3 + 3; SMTP 1 + 3 (`fault_detail`) + 4 (`smtp_dialogue`, un servidor SMTP falso en proceso) |
| Borde HTTP (`edge-http`, con la batería del limitador) | 38 | `edge-http` |
| Adaptadores driving (`api`) | 66 | `bizmoune-api` 54 + 4, `amenope-api` 7 + 1 |
| HTTP de punta a punta (caracterización, con `Router` en proceso) | 104 | `apps/oasis/tests`: `auth_api` 77, `villages_api` 25, `health_api` 1, `serve_api` 1 (sobre un socket real) |
| Composition root y servidor (unitarios de `oasis`) | 49 | `apps/oasis/src` (configuración, pánicos, healthcheck) |
| Infraestructura compartida y kernel | 9 | `stderr` 2, `system` 1, `uuid` 2, `kernel` 4 |
| Arquitectura (`tools/architecture`) | 164 | 10 archivos: `naming` 35, `output` 23, `ratchet` 23, `contracts` 16, `dependencies` 16, `port_shape` 15, `ports` 15, `persistence` 9, `errors` 8, `kernel` 4 |
| **Contra contenedores** (`#[ignore]`, solo en `rust-containers`) | 61 | `bizmoune-infrastructure-postgres` 25 + 6 + 3, `amenope-infrastructure-postgres` 15 + 3 + 3, `bizmoune-infrastructure-smtp` 2 + 3 + 1 |

Los 61 ignorados no se corrieron localmente para este documento. El CI los
exige en cada PR (`rust-containers` es obligatorio).

### 7.2 Cobertura

Con `cargo llvm-cov --workspace --locked --summary-only` el 2026-12-24 (sin
los tests ignorados):

| Métrica | Cobertura | Total | Sin cubrir |
|---|---|---|---|
| Líneas | **94,13 %** | 9686 | 569 |
| Regiones | 94,49 % | 10 838 | 597 |
| Funciones | 93,76 % | 1634 | 102 |

Los adaptadores Postgres quedan en 0 % en esta medición, porque solo los
ejercitan los tests ignorados; con ellos la cifra sería mayor (no se midió).
La medición anterior, en P4 (`90b87f0`, antes de Postgres y SMTP), dio
96,60 % de líneas.

### 7.3 Reglas de arquitectura vigentes

- `tools/architecture` es una copia fiel de ai-harness **v1.6.1** (S7, #87):
  reglas HEX-1 a HEX-8, ERR-1 y ERR-4, PER-1 a PER-4, TDD-2, RS-1 a RS-3 y
  VER-1: 100 de los 164 tests llevan el nombre de una regla (`hex_…`, `err_…`, `per_…`, `tdd_…`, `rs_…`, `ver_…`); el resto no lleva prefijo de regla.
- **Línea base vacía** (`baseline.txt` sin entradas, desde R28a). Ningún PR
  de código agrega una. Solo crece en una sincronización con el harness, en
  un PR propio con el análisis de cuatro grupos.
- **3 exenciones de material** (`material-exempt.txt`, solo las escribe el
  usuario): `err_1_application_errors_do_not_implement_std_error`,
  `hex_4_event_subscribers_are_named_and_placed` y
  `per_2_bridges_use_only_the_provider_use_case`. Las tres existen porque el
  material todavía no existe: errores declarados de puertos, suscriptores de
  eventos y puentes entre contextos.
- El CI corre con `ARCH_REQUIRE_MATERIAL=1`: un conjunto vacío sin exención
  falla.
- Clippy con `-D warnings` y los `deny` del workspace (§1.1).
- Fuera del alcance de los tests: las desviaciones aceptadas de §4.2, que
  revisa `craft-backend:architecture-reviewer`.

---

## 8. Decisiones

### 8.1 ADRs

| ADR | Decisión | Puntos que fija |
|---|---|---|
| 0001 (2026-12-10) | `iam` persiste en PostgreSQL, en su propia base de una instancia compartida | `UNIQUE (email)` y `UNIQUE (username_key)` con la clave del dominio; `insert` separado de `save`; concurrencia optimista (D26); sesiones futuras en la misma base (tensión T1, con disparadores de filas y *bloat*); supuestos S1 (≤ 14 300 cuentas y ≤ 7 altas por minuto en el primer año) y S2 (≤ 143 000 sesiones vivas) |
| 0002 (2026-12-10) | `communities` persiste en PostgreSQL, en su propia base de la misma instancia | `UNIQUE (slug)`; `owner_id` sin `REFERENCES`; `Membership` futura como tabla propia con PK `(community_id, member_id)`; tensiones T1 (búsqueda) y T2 (contador de miembros); la instancia compartida es un punto de falla común (DR6); se descartó MongoDB y el caso políglota (DR8); supuestos S1 (≤ 7100 comunidades) y S2 (≤ 714 000 membresías) |

### 8.2 Decisiones D1 a D33

| ID | Estado | Resumen |
|---|---|---|
| D1 | Reemplazada por D21 | Verificar dos veces respondía 400 |
| D2 | Vigente | `RegistrantId` (antes `OwnerId`) valida el UUID, rechaza el nil y conserva los códigos `IDENTITY_INVALID_ACCOUNT_ID(_FORMAT)` |
| D3 | Vigente | Se eliminó `ListPublicCommunities`; no hay ruta de listado |
| D4 | Vigente | Se retiró el andamiaje de eventos sin uso; se implementan cuando algo los consuma |
| D5 | Vigente (ajustada por D14) | Problem Details con `code` como extensión, `title` genérico y el mensaje en `detail` |
| D6 | Vigente | El login de una cuenta inexistente verifica contra un hash señuelo |
| D7 | Reemplazada por D5 y D14 | Cuerpo interino del 500 |
| D8 | Vigente (histórica) | TDD-1.5 a TDD-1.7 descartados |
| D9 | Vigente | `app/` pasó a `apps/server`; el paquete se sigue llamando `app` (renombrarlo es «se hace» #6) |
| D10 | Vigente (ajustada por D13 y D33) | `verify`, `authenticate` e `identify` buscan con el identificador normalizado; uno inválido responde como inexistente |
| D11 | Vigente | `VerifyAccountResponse` vacío; 200 con cuerpo `null` |
| D12 | Vigente (histórica) | Forma async de las baterías |
| D13 | Vigente (clave redefinida por D33) | Username único sin distinguir mayúsculas; se conserva la forma registrada |
| D14 | Vigente | El 500 va sin `detail`, con `code: INTERNAL_ERROR` |
| D15 | Vigente (histórica) | `Field` cerrado en las hojas (R22b) |
| D16 | Vigente | `todo!` en deny también en los tests; `dbg!` sí en los tests |
| D17 | Vigente | `RegistrantId` (antes `OwnerId`) solo en la forma canónica del UUID |
| D18 | Vigente | Cada caso de uso tiene su propio enum de campos y de recursos |
| D19 | Vigente | `AccountStatus` solo con `Registered` y `Active` |
| D20 | Cumplida | ERR-3.4 y ERR-3.5 se resolvieron con la base real e `insert` (#89, #90). La condición «antes del primer despliegue con usuarios» rige los trabajos 1 a 6, ya hechos |
| D21 | Vigente | Verificar una cuenta ya verificada responde 409 `IDENTITY_ACCOUNT_ALREADY_VERIFIED` |
| D22 | Vigente | Los 401 del middleware llevan Problem con `IDENTITY_UNAUTHENTICATED`, sin `detail` |
| D23 | Vigente | Entrega del código por un puerto con adaptador SMTP (`lettre`), Mailpit en desarrollo y reenvío con límite. El proveedor de producción se elige con el destino |
| D24 | Vigente | El código se guarda con HMAC-SHA256 y una clave propia, y vence a los 30 min |
| D25 | Vigente | 5 intentos fallidos por código; el intento se guarda antes de responder |
| D26 | Vigente | Concurrencia optimista en `save`; ante `Stale`, hasta 3 reintentos y después `Fault` |
| D27 | Vigente | La enumeración de cuentas se acepta por diseño, mitigada con límites |
| D28 | Vigente | La imagen se publica en GHCR desde Actions con el `GITHUB_TOKEN` |
| D29 | Vigente | Código vencido o agotado (y el quinto fallo): 400 `IDENTITY_VERIFICATION_CODE_EXPIRED` |
| D30 | Vigente | `verify` también tiene límite por IP |
| D31 | Vigente | Contadores en memoria por instancia, detrás de una interfaz; umbrales por variable; ventanas fijas; el límite de `authenticate` es por identificador más IP. Disparador: más de una instancia |
| D32 | Vigente | Un fallo de SMTP en el alta no cambia la respuesta; se reporta. Disparador: eventos y outbox |
| D33 | Vigente | Usernames con un conjunto explícito de caracteres latinos y clave equivalente a NFKC_Casefold, calculada solo con std |

### 8.3 Decisiones diferidas

| Decisión | Origen | Se toma cuando |
|---|---|---|
| Destino del despliegue, y con él el proveedor de correo (D23) y `RATE_LIMIT_TRUSTED_PROXY_HOPS` | Roadmap | Al elegir dónde corre la imagen |
| Publicar `linux/arm64` | Trabajo 5 (#102) | Con el destino, si corre en arm64 |
| Dónde vive un almacén compartido de los límites (D31) | 2b (#99) | Con la respuesta de ai-harness a la propuesta, o con más de una instancia |
| Contador de miembros: en el agregado, consultado o garantizado por la base | ADR 0002, T2 | Cuando exista `Membership` (vigila DR4) |
| Dónde vive el contrato de los eventos entre contextos | ADR 0002, PER-2 | Con el primer flujo entre contextos |
| Admitir Latin Extended-A en el username | D33 | Usuarios de idiomas que lo necesiten |
| Retomar el caso de estudio políglota | ADR 0002, DR8 | Si el proyecto vuelve a pedir otra familia de base |
| Sesiones en un almacén con TTL | ADR 0001, T1 | Más de 143 000 filas vivas o *bloat* sostenido |
| Separar las instancias de Postgres | ADR 0002, DR6 | Una base con más del 70 % de la CPU o de las conexiones durante una semana |
| Réplicas de lectura y particionado | ADR 0001 O1, ADR 0002 DR7 | ×10 sobre los supuestos S1 y S2 |
| Si el contador de intentos sale de `Account` | ADR 0001 | Choques de `version` en más del 1 % de los `save` durante una semana (hoy no se miden) |

---

## 9. Lo que falta

**Antes del primer despliegue con usuarios.** Los seis trabajos están hechos
(#97 a #104). Queda elegir el destino del despliegue (§8.3).

**Del roadmap, en su orden:**

1. **Protección de `main`.** Resuelto (§5.3): el ruleset existe y exige
   los tres checks.
2. **Seguridad del detalle técnico (defensa en profundidad):**
   - que el `Debug` de `Fault` no imprima la causa (S);
   - que el `?` directo sobre `sqlx::Error` sea imposible, con funciones de
     `sql_fault` o con una propuesta de test a ai-harness (S);
   - sacar el email del `Debug` de `Account` (XS).
3. **Preparación para producción, independiente del despliegue:** largo
   máximo de la contraseña (XS), rechazar `VERIFICATION_CODE_KEY` igual a
   `JWT_SECRET` (XS), límite en `POST /villages/register` (S), apagado
   ordenado con SIGTERM (S), chequeos de vida y de disponibilidad separados
   (S) y registro de peticiones estructurado (S).
4. **Dependiente del despliegue:** límites compartidos entre instancias (M),
   la IP detrás del balanceador (XS), migraciones en dos fases para
   despliegues graduales (S), métricas (M) y alta disponibilidad de Postgres
   (operación, sin código).
5. **Limpieza («se hace» #2 a #7):**
   - #2: corregir el motivo de la exención de `err_1_…` (lo hace el usuario);
   - #3: un test de que `catch_panics` va por dentro de `TraceLayer`;
   - #4: que `truncated_hash_is_a_fault` no dependa del largo del hash de
     Argon2;
   - #5: renombrar `InvalidVerification` a `WrongVerificationCode`;
   - #6: renombrar el paquete `app` a `server`;
   - #7: las features de `tokio` en `bizmoune-infrastructure`, `amenope-api`
     y `apps/server`.
6. **Siguiente funcionalidad del dominio:** `Membership` en `communities`
   (resuelve T2) y sesiones o tokens de refresco en `bizmoune` (T1).
7. **Sincronizaciones con ai-harness** cuando salga un tag posterior a
   v1.6.1.

**Propuestas pendientes a ai-harness** (§6 de `archive.md`): un lugar para
los puertos del borde con adaptador compartido; que ERR-2 nombre los
contadores de seguridad; un test (VER-1) que impida invocar el
`FaultReporter` desde `application`, y otro que cubra los métodos de un
`Command`.

**Para operar en producción, todavía sin entrada en el roadmap** (surge de
§5 y §6; lo demás ya está en los puntos 3 y 4):

- pool de Postgres configurable;
- creación de bases y usuarios fuera de compose;
- respaldos de Postgres (parte de la alta disponibilidad, punto 4);
- TLS y CORS en el borde (proxy o servidor).

---

## Lectura: los tres límites más importantes para crecer

El primero es el **estado y los efectos dentro del proceso**: los límites de
frecuencia viven en la memoria de cada instancia, la IP del cliente se toma
de la conexión, y el correo se entrega dentro de la petición sin eventos ni
outbox. Una sola instancia funciona bien. Con dos, los límites se multiplican
por N, y detrás de un balanceador con la configuración por defecto se vuelven
globales. Además, cada alta queda atada a la latencia y la disponibilidad
del proveedor SMTP. Escalar horizontalmente pide primero un almacén
compartido para los límites y una outbox en Postgres, y las dos cosas tienen
su decisión diferida.

El segundo es la **operabilidad**: no hay access log (el `TraceLayer` no
tiene subscriber), ni logs estructurados, ni métricas, ni readiness, ni
apagado ordenado, y el pool y las migraciones al arrancar no son
configurables. Los disparadores de los ADRs suponen métricas que hoy no
existen, así que no se podría saber cuándo reevaluarlos.

El tercero es la **instancia única y compartida de PostgreSQL**, junto con
migraciones destructivas aplicadas por cada instancia al arrancar. Es el
punto único de falla de los dos contextos (DR6). Sin una convención
expand/contract, un despliegue gradual puede romper las instancias viejas.

El diseño del dominio no es el cuello de botella. La concurrencia optimista,
la unicidad garantizada por la base, el JWT sin estado y una base por
contexto ya están hechos, y son la base correcta para crecer. Lo que falta
está en el borde y en la operación.
