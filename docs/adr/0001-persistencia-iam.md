# ADR 0001: `iam` persiste en PostgreSQL

| Campo | Valor |
|---|---|
| Estado | Aceptado |
| Fecha | 2026-12-10 |
| Tema | persistencia |
| Contextos | `iam` y, desde el 2027-01-01, `bizmoune` |
| Reemplaza | ninguno |
| Reemplazado por | ninguno |

> *(2027-01-01)* **R3 renombra `iam` a `bizmoune`** ([ADR
> 0006](0006-nombres.md)). `Contextos` suma el nombre nuevo, y este ADR rige
> para `bizmoune` sin cambiar la decisión. El título, el nombre del archivo y
> el texto conservan `iam` como historia. Es una desviación de la plantilla,
> que en un ADR aceptado solo admite cambiar «Estado» y «Reemplazado por»
> (D42 de `docs/roadmap.md`).

> *(2027-01-01)* **D48 suma una tabla a la base `bizmoune`: `account_outbox`**
> (`docs/roadmap.md`, #122). La cuenta y sus eventos se guardan en la misma
> transacción, como ya preveía este ADR para los eventos. La decisión no
> cambia: todo sigue en PostgreSQL, en la misma base. La fila guarda el
> código de verificación sellado con AES-256-GCM (`IDENTITY_OUTBOX_KEY`),
> nunca en claro, y lo borra al procesar el evento. Las filas procesadas
> todavía no se purgan: es un pendiente de D48, y si crecen sin control, el
> disparador de *bloat* de la tabla de sesiones vale también para esta.
> *(2027-01-02)* **Ya se purgan** (D49, #123): las procesadas se borran
> después de `IDENTITY_OUTBOX_RETENTION_DAYS` (7 días por defecto). Una fila
> que no se lee se aparta con su causa y queda. La decisión no cambia.

> *(2026-12-24)* **ADR 0003 (arquitectura federada) cambia partes de este
> ADR.** La decisión se mantiene: `iam` persiste en PostgreSQL, ahora como
> contexto del hub. Necesitan revisión las sesiones o tokens de refresco
> (T1), el hecho sobre las consideraciones legales y lo que PER-2 dice de
> `communities`. Cada parte lleva su nota. La lista completa está en «Lo que
> cambia en ADR 0001 y 0002», en ADR 0003.

## Contexto

`iam` solo tiene hoy el adaptador en memoria (`InMemoryAccountAdapter`). Antes
del primer despliegue con usuarios necesita uno persistente: es el punto 14 de
«se hace» en `docs/harness-adoption.md`, y va con el punto 10 (`insert` con su
respuesta, PER-3). Este ADR decide la base. El adaptador se escribe aparte.

### Agregados

Un solo agregado hoy, `Account` (`contexts/iam/domain/src/model/account/`).

| Aspecto | `Account` |
|---|---|
| Tamaño | Plano: `AccountId`, `Username`, `Email` (normalizado a minúsculas), `HashedPassword` y `AccountStatus`. `Registered` lleva un `CodeValidation` de 6 dígitos y `Active` no lleva datos. No tiene colecciones internas. Se lee y se escribe entero (`find_by_*` y `save`). |
| Crecimiento | Acotado: no tiene colecciones. |
| Invariantes | Dentro del agregado, que la transición `Registered → Active` exija el código correcto (`confirm`). Entre instancias, el correo y el username son únicos (ver Unicidad). |
| Concurrencia | Un escritor por cuenta, en la práctica: la registra quien la crea y la verifica su dueño. Hoy dos `confirm` simultáneos escriben el mismo `Active` y no hay daño. **Cambia con el punto 12 de «se hace»** (limitar los intentos del código): un contador de intentos en el agregado, con `save` que sobrescribe sin versión, pierde incrementos cuando hay intentos concurrentes, y eso es justo lo que hace un atacante. |
| Ciclo de vida | Se crea `Registered` y pasa a `Active`. No hay borrado ni expiración. Una cuenta que nunca se verifica retiene su correo y su username para siempre. `Account` no guarda la fecha de alta, así que hoy no se puede consultar «sin verificar hace más de N días». Por ahora no hay consideraciones legales de retención (ver Hechos). |

Agregados futuros que nombra el usuario: **sesiones o tokens de refresco**.
Todavía no hay código. Su forma prevista: muchos por cuenta, de vida corta, con
expiración, consultados por hash del token y revocados en bloque por cuenta.
*(2026-12-24)* **Necesita revisión por ADR 0003.** Con el hub como proveedor
OIDC, `iam` suma códigos de autorización (de un solo uso y vida corta),
consentimientos, claves de firma y la sesión del propio hub. Las sesiones de
cada comunidad viven en su servidor, no en `iam`.

### Criterios

1. **Forma de los datos.** `Account` es un registro plano que se lee y se
   escribe entero. Encaja igual en una fila que en un documento: **neutral**.
   Con las sesiones aparece una relación uno a muchos (cuenta → sesiones) que
   se recorre en las dos direcciones (las sesiones de una cuenta, la cuenta de
   un token): **tira, débilmente, a relacional**.
2. **Patrones de consulta.** Hoy, solo por clave: `find_by_email` y
   `find_by_username`. Previstas: la purga de cuentas sin verificar (por
   estado y antigüedad), la revocación de las sesiones de una cuenta y la
   purga de las sesiones vencidas. PostgreSQL y MongoDB las resuelven con
   índices.
   Los reportes de operación (altas por día, cuentas sin verificar) **tiran a
   relacional**.
3. **Unicidad y restricciones (PER-3).**
   - El correo es único. Ya viene normalizado del dominio (`Email::new`), así
     que basta un índice único sobre la columna.
   - El username es único **sin distinguir mayúsculas**. El dominio lo define
     con `Username::key()` (`to_lowercase` de Rust, Unicode). Una restricción
     sobre `lower(username)` dependería de la collation de la base y podría no
     coincidir con el dominio. Por eso se guarda la clave que calcula el
     dominio, en una columna `username_key` con su índice único, junto al
     username tal como se escribió.
   - Son dos claves, así que `insert` responde
     `AccountInsertion::{Inserted, EmailTaken, UsernameTaken}`, y el adaptador
     traduce el nombre de la restricción violada. PostgreSQL lo garantiza con
     dos `UNIQUE`, y MongoDB con dos índices únicos.
4. **Transacciones dentro del contexto.** Hoy ningún caso de uso escribe más
   de un agregado. Previstas: el alta con un evento `AccountRegistered` en la
   outbox (para la notificación del código, punto 13, o para otros contextos),
   y la rotación de un token de refresco (revocar el viejo y crear el nuevo de
   forma atómica). Las dos son transacciones de varias filas o varios
   documentos: **tiran a relacional**. En MongoDB exigirían un replica set
   también en desarrollo y en CI.
5. **Evolución del esquema.** El agregado va a cambiar pronto: el contador de
   intentos (punto 12), la fecha de alta para la purga, la versión para la
   concurrencia y las sesiones. Con PostgreSQL, cada cambio es una migración
   versionada en el crate (`sqlx migrate`), revisada en el PR. Con esquema
   flexible, el costo es convivir con documentos de varias versiones.
   **Neutral**, con preferencia por las migraciones explícitas en un contexto
   de seguridad.
6. **Volumen y escalado.** Ver los supuestos. Con cualquier volumen razonable
   de un primer año, una tabla de cuentas con dos índices únicos queda muy
   lejos del límite de un solo nodo de PostgreSQL. **Neutral.**
7. **Costo operativo.** La plantilla del harness (v1.5.0 a v1.6.1) trae la
   receta completa de un adaptador PostgreSQL (`infrastructure-postgres`:
   migraciones, `restore`, batería contra una base de prueba y job de CI), y el
   punto 14 la toma como modelo. En PostgreSQL, el primer adaptador cuesta
   menos que en cualquier otra base. **Tira a relacional.**

### Hechos

- Un agregado plano, dos claves únicas (una sin distinguir mayúsculas) y
  consultas solo por clave (código de `iam/domain` e `iam/application`).
- Hoy hay solo adaptadores en memoria. `docker-compose.yml` y CI no tienen
  bases.
- La plantilla del harness trae la receta PostgreSQL.
- El usuario confirmó el 2026-12-10 que, por ahora, no hay consideraciones
  legales de retención ni de borrado de datos personales. *(2026-12-24)*
  **Desactualizado por ADR 0003** (decisión 4): el hub conserva los
  consentimientos, y las comunidades borran los datos ante una baja o una
  revocación. Se activa el disparador de obligaciones legales.
- `communities` también persiste en PostgreSQL (ADR 0002). El caso de estudio
  de persistencia políglota no se aplica a estos dos contextos, y esta
  decisión nunca dependió de él: la sostienen los criterios 2, 4 y 7.

### Supuestos

Estos supuestos no salen del código. El usuario confirmó sus proporciones el
2026-12-10 y los redujo a una séptima parte de la primera estimación. Siguen
siendo supuestos, cada uno con su disparador.

- **S1.** Suponemos ≤ 14 300 cuentas y ≤ 7 registros por minuto en el primer
  año.
- **S2.** Suponemos que las sesiones o los tokens de refresco, cuando se
  hagan, rotan como mucho una vez por acceso y viven ≤ 30 días: ≤ 143 000
  filas vivas.

### Objetivos que no vienen del dominio

- **O1. Preparación para un crecimiento previsto.** El usuario espera que el
  sistema crezca. En `iam`, el crecimiento se concentra en las sesiones (S2),
  no en las cuentas.

## Decisión

`iam` persiste en **PostgreSQL**, en un crate
`contexts/iam/infrastructure-postgres` (PER-4), siguiendo la receta de la
plantilla. Detalles que este ADR fija:

- La tabla `accounts` tiene `UNIQUE (email)` y `UNIQUE (username_key)`, con
  `username_key` calculado por `Username::key()` en el dominio, nunca por la
  base.
- `AccountRepository` separa `insert` (con
  `AccountInsertion::{Inserted, EmailTaken, UsernameTaken}`) de `save`, que
  solo actualiza (punto 10 de «se hace»). Las lecturas previas del handler de
  registro quedan como una optimización.
- `save` lleva **concurrencia optimista** (`version` en la fila,
  `UPDATE … WHERE id = $1 AND version = $2`) desde que el agregado tenga el
  contador de intentos (punto 12). Lo que pasa cuando choca (reintento o
  conflicto) se decide con ese punto. *(2026-12-22)* Decidido en D26 y hecho
  en #97, antes del contador: `save` responde `Saved` o `Stale`, y ante
  `Stale` el handler recarga y reaplica el caso de uso hasta 3 veces.
  Después, `Fault`.
- Las sesiones o los tokens de refresco, cuando existan, son agregados de
  `iam` en la misma base (ver Tensiones).
- **Una base propia en una instancia compartida.** `iam` comparte la instancia
  de PostgreSQL con `communities` (ADR 0002), pero tiene su propia base
  (`iam`), con su propio usuario y sus propias migraciones. Ningún otro
  contexto se conecta a ella. Entre bases distintas, PostgreSQL no admite
  claves foráneas ni joins, así que PER-2 queda garantizado también por la
  estructura y no solo por revisión.

## Alternativas consideradas

| Alternativa | A favor | En contra | Por qué no |
|---|---|---|---|
| PostgreSQL (elegida) | Restricciones únicas y transacciones de varias filas sin configuración extra. Migraciones versionadas y revisables. Receta completa en la plantilla. Consultas de operación y de purga con SQL. | Migraciones para cada cambio del agregado. Hay que traducir `Account` a filas en `restore`. | — |
| MongoDB | `Account` cabe en un documento sin traducción. Índices únicos e índices TTL para las sesiones (la purga por vencimiento sale gratis). | Las transacciones de varios documentos (outbox, rotación de tokens) exigen un replica set en todos los entornos. La plantilla no trae receta. La unicidad sin distinguir mayúsculas necesita la misma columna `username_key` o una collation. Las transacciones previstas (outbox, rotación) tiran a relacional, y sería una segunda tecnología que operar sin que el dominio la pida. |
| Un almacén clave-valor (Redis) para las sesiones y PostgreSQL para las cuentas | Expiración nativa y escrituras muy baratas para tokens. | Una tercera base que operar. Rotar un token y revocar la familia necesita atomicidad con la cuenta. | Un token de refresco con rotación es un agregado, no una caché (ver Tensiones): no pasa la pregunta a) de PER-1. |
| Seguir solo en memoria | Sin costo. | Se pierde todo al reiniciar. | Inviable para el primer despliegue con usuarios (D20). |

## Tensiones

**T1. Sesiones y tokens de refresco: muchas escrituras, vida corta, expiración.**
Ese perfil tira hacia un almacén clave-valor con TTL, no hacia una tabla
relacional. Se registra con las dos preguntas de PER-1 sin resolverlo del todo,
porque el agregado todavía no existe:

- **a) ¿Es en realidad un modelo de lectura, un registro de solo escritura, un
  índice o una caché?** Depende de lo que se construya:
  - Un **token de refresco con rotación y detección de reutilización** tiene
    invariantes: un token usado dos veces revoca toda su familia. Es un
    agregado, y la respuesta es **no**.
  - Una **lista de revocación de tokens de acceso**, en cambio, sí es un
    almacén especializado, una caché alimentada por eventos. Se decidiría
    aparte y podría ir en otra tecnología sin cambiar este ADR.
- **b) ¿Tiene un modelo y un lenguaje propios?** Por ahora, **no**: habla de
  cuentas, credenciales y accesos, el mismo lenguaje de `iam`, con el mismo
  ritmo de cambio.

Mientras las dos respuestas sean no, las sesiones van en PostgreSQL. Lo que
se acepta perder: la expiración nativa, porque la purga de vencidas será un
`DELETE` periódico. También se acepta un costo de *vacuum* en una tabla de
mucha rotación. Vigilan esta tensión los disparadores D2 y D3.

## Consecuencias

- **Lo que se gana:**
  - Unicidad de correo y de username garantizada por la base, también con
    altas concurrentes.
  - Transacciones para la outbox y la rotación de tokens, sin infraestructura
    extra.
  - El primer adaptador persistente se hace siguiendo una receta conocida.
- **Lo que cuesta:**
  - El crate `infrastructure-postgres` con `sqlx` y sus migraciones.
  - Un servicio PostgreSQL en `docker-compose.yml` y otro en un job de CI.
  - Respaldos y monitoreo de PostgreSQL.
  - Nada de segunda tecnología: `communities` usa la misma instancia
    (ADR 0002). Lo que se paga una vez sirve para los dos contextos: un
    driver, una receta de respaldo y restauración, un servicio en CI y en
    desarrollo, y un conjunto de métricas. Lo que sí se paga por contexto: su
    base, su usuario, sus migraciones y su batería.
- **Lo que queda obligado:**
  - **PER-2.** Ninguna tabla de `iam` referencia otra cosa que no sea suya, y
    nadie fuera de `iam` lee sus tablas: `communities` solo guarda el
    `account_id` como `OwnerId`. Lo verifica
    `tests/persistence.rs::per_2_migrations_*` (claves foráneas en las
    migraciones), y `architecture-reviewer` revisa las consultas.
    *(2026-12-24)* **Necesita revisión por ADR 0003:** en el hub, `directory`
    reemplaza a `communities` y guarda el dueño de cada entrada. El servidor
    de comunidad guarda el `sub` del hub como identidad del miembro.
  - **PER-3.** `insert` con `AccountInsertion`, y la batería de contrato con
    altas duplicadas por correo, por username en otra capitalización y
    concurrentes. Lo verifica `tests/contracts.rs::per_3_*`. Su cierre borra la
    exención `per_3_insert_batteries_…` (la borra quien lo cierre, cuando el
    test lo pida).
  - **PER-4.** `sqlx` solo en `iam/infrastructure-postgres`. Lo verifica
    `tests/persistence.rs::per_4_*`.
  - **PER-1.** Este ADR tiene que nombrar `postgres` en «Decisión», con filas
    en las alternativas y en los disparadores. Lo verifica
    `tests/persistence.rs::per_1_*`.
  - **Seguridad.** El código de verificación es un secreto guardado en claro
    en la fila. Si se guarda su hash, se decide con el punto 12. Este ADR solo
    lo deja anotado. *(2026-12-23)* **Resuelto por D24** (#100): la fila
    guarda el HMAC-SHA256 del código (`code_digest`), con una clave que la
    base no tiene, junto con su emisión y sus intentos fallidos.

## Disparadores de reevaluación

| Señal | Dónde se observa | Umbral | Qué se revisa |
|---|---|---|---|
| Cuentas totales (S1) | `SELECT count(*) FROM accounts`, métrica diaria | > 14 300 en el primer año | Los supuestos de volumen y el plan de índices. No la base: PostgreSQL aguanta varios órdenes de magnitud más. |
| Registros por minuto (S1) | Métrica de peticiones a `POST /auth/register` | p99 > 7/min durante una semana | La contención de los índices únicos y el límite de tasa del registro |
| Filas vivas de sesiones (S2, T1) | `pg_stat_user_tables.n_live_tup` de la tabla de sesiones | > 143 000 | Si las sesiones van a un almacén con TTL. Antes, repetir las preguntas a) y b) de T1. |
| *Bloat* o *autovacuum* de la tabla de sesiones (T1) | `pg_stat_user_tables.n_dead_tup` y duración del *autovacuum* | Muertas > 20 % de las vivas durante una semana, o *autovacuum* > 10 min | La purga, el particionado por fecha o un almacén con TTL |
| Aparece una obligación legal (hoy no hay, ver Hechos) | Requisito legal o de producto registrado en un issue | Cualquier obligación de conservar o de borrar datos personales | El ciclo de vida de `Account`, la purga y el borrado lógico |
| Crecimiento previsto (O1) | Cuentas activas mensuales | ×10 sobre S1 | Réplicas de lectura y el reparto de carga. Recién entonces, alternativas de escalado horizontal. |
| Conflictos de concurrencia optimista | Contador de choques de `version` en `save` (log o métrica del adaptador) | > 1 % de los `save` durante una semana | El diseño del agregado: si el contador de intentos tiene que salir de `Account` |
