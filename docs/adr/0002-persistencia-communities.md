# ADR 0002: `communities` persiste en PostgreSQL, en su propia base

| Campo | Valor |
|---|---|
| Estado | Aceptado |
| Fecha | 2026-12-10 |
| Tema | persistencia |
| Contextos | `communities` y, desde el 2027-01-01, `amenope` |
| Reemplaza | ninguno |
| Reemplazado por | ninguno |

> *(2027-01-01)* **R4 renombra `communities` a `amenope`** ([ADR
> 0006](0006-nombres.md)). `Contextos` suma el nombre nuevo, y este ADR rige
> para `amenope` (el `directory` de ADR 0003; ver `docs/nombres.md`) sin
> cambiar la decisión, mientras exista `contexts/amenope`
> (antes `contexts/communities`). El título, el nombre del archivo y el texto
> conservan `communities` como historia. Es una desviación de la plantilla,
> que en un ADR aceptado solo admite cambiar «Estado» y «Reemplazado por»
> (D42 de `docs/roadmap.md`).

> *(2026-12-24)* **ADR 0003 (arquitectura federada) reemplaza este contexto.**
> `communities` pasa a ser `directory`, el directorio de comunidades del hub,
> y `Membership` pasa al servidor de comunidad. Este ADR sigue vigente
> mientras exista `contexts/communities`, porque PER-1 exige un ADR de
> persistencia vigente para su crate de Postgres. La reestructuración escribe
> los ADR de persistencia de `directory` y de `membership`, y entonces este
> pasa a «Reemplazado». Cada parte afectada lleva su nota. La lista completa
> está en «Lo que cambia en ADR 0001 y 0002», en ADR 0003.

## Contexto

`communities` solo tiene hoy el adaptador en memoria
(`InMemoryCommunityAdapter`). Como `iam` (ADR 0001), necesita uno persistente
antes del primer despliegue con usuarios (puntos 10 y 14 de «se hace» en
`docs/harness-adoption.md`). Este ADR decide la base.

**Historia de la decisión.** La primera versión de este ADR, todavía
propuesta, eligió MongoDB por un objetivo ajeno al dominio: un caso de estudio
de persistencia políglota. Ya entonces decía que el dominio, por sí solo, no
justificaba MongoDB. El 2026-12-10, con ese análisis delante, el usuario
decidió que `communities` vaya a PostgreSQL. **El caso de estudio políglota
queda sin aplicar a este contexto.**

### Agregados

**`Community`** (`contexts/communities/domain/src/model/community/`), el único
con código hoy:

| Aspecto | `Community` |
|---|---|
| Tamaño | Plano: `CommunityId`, `OwnerId`, `CommunitySlug` (ASCII en minúsculas, 3 a 32, normalizado en el dominio), `CommunityName` y `public`. No tiene colecciones internas. Se crea y se lee entero. |
| Crecimiento | Acotado: no tiene colecciones. La lista de miembros queda fuera, en `Membership`. |
| Invariantes | Las de sus value objects. Entre instancias, el slug es único. |
| Concurrencia | Hoy no tiene ninguna: solo hay alta (`create_community`), sin edición. Si más adelante el agregado lleva un **contador de miembros**, cada alta y cada baja de un miembro escribiría la misma fila, y una comunidad popular sería un punto caliente (ver T2). |
| Ciclo de vida | Se crea. No hay archivo ni borrado. Si la cuenta dueña se borra en `iam`, no hay ningún flujo que lo comunique (ver Consecuencias). No hay consideraciones legales de retención por ahora (confirmado por el usuario el 2026-12-10). |

**`Membership`**, previsto y sin código. *(2026-12-24)* **Reemplazado por
ADR 0003:** la membresía vive en el servidor de comunidad, no en este
contexto. Lo que sigue queda como antecedente para su ADR de persistencia.
Está separado de `Community` porque la lista de miembros crece sin límite. Su forma esperada: `CommunityId` y
`MemberId` por identidad, y quizá un rol y una fecha de alta.

| Aspecto | `Membership` (previsto) |
|---|---|
| Tamaño | Plano: una fila por par (comunidad, miembro). |
| Crecimiento | El agregado está acotado. **La tabla no**: es la que concentra el crecimiento del contexto. |
| Invariantes | El par (comunidad, miembro) es único. ¿Hay cupo máximo? No está definido (ver T2). |
| Concurrencia | Baja por instancia (un miembro entra o sale de una comunidad), y alta sobre la tabla. |
| Ciclo de vida | Alta, baja y quizá expulsión. Si se conserva el historial de las bajas, no está definido. **La membresía del dueño puede crearse después del alta de la comunidad** (confirmado por el usuario el 2026-12-10). |

### Criterios

1. **Forma de los datos.** `Community` es un registro plano: un documento no
   le aporta nada que no aporte una fila. **Neutral.** `Membership` es una
   relación de muchos a muchos entre una comunidad y una identidad, el caso
   típico de una tabla de unión. **Tira a relacional.**
2. **Patrones de consulta.** Hoy, solo por slug (`find_by_slug`). Previstas,
   con `Membership`:
   - los miembros de una comunidad, paginados;
   - las comunidades de un miembro, paginadas;
   - el conteo de miembros;
   - el descubrimiento de comunidades públicas.

   Las dos primeras recorren la relación en las dos direcciones, y los conteos
   y los rankings son agregaciones. **Tira a relacional.** El descubrimiento
   con búsqueda de texto es un modelo de lectura (ver T1).
3. **Unicidad y restricciones (PER-3).**
   - El slug es único, y ya está normalizado por el dominio (ASCII en
     minúsculas), así que no depende de ninguna collation. Basta un
     `UNIQUE (slug)`. Con `CommunityInsertion::{Inserted, SlugTaken}`, el
     adaptador traduce la violación de esa restricción (`23505`, por su
     nombre) a `SlugTaken`.
   - Para `Membership`, una clave primaria `(community_id, member_id)`.

   **Neutral:** las dos familias de base lo garantizan.
4. **Transacciones dentro del contexto.** Hoy, ninguna. Como la membresía del
   dueño puede crearse después del alta, ya no hay una escritura atómica
   obligatoria entre `Community` y `Membership`. Queda la outbox, cuando el
   contexto emita eventos: se escribe en la misma transacción que el
   agregado. En PostgreSQL eso no tiene costo extra. **Tira a relacional.**
5. **Evolución del esquema.** Los dos agregados son nuevos y van a cambiar.
   Cada cambio es una migración versionada en el crate (`sqlx migrate`),
   revisada en el PR. **Neutral:** es el mismo costo que ya paga `iam`.
6. **Volumen y escalado.** Ver los supuestos. Con este volumen, las dos tablas
   quedan muy lejos del límite de un solo nodo. **Neutral.**
7. **Costo operativo.** La misma instancia, el mismo driver, la misma receta de
   la plantilla y el mismo servicio de CI que `iam`. El costo marginal de este
   contexto es una base, un usuario, sus migraciones y su batería. **Tira a
   relacional.**

**Balance del dominio:** tres criterios neutrales y cuatro que tiran a
relacional. Ninguno tira a documentos.

### Hechos

- `Community` es plano, con una clave única ya normalizada y consultas solo por
  slug (código de `communities/domain` y `communities/application`).
- La identidad del dueño llega del token de acceso
  (`communities/api/src/create_community.rs`). `communities` no consulta a
  `iam` ni tiene un puerto `Client` hacia él.
- `iam` persiste en PostgreSQL (ADR 0001).
- El usuario confirmó el 2026-12-10 que no hay consideraciones legales de
  retención por ahora, y que la membresía del dueño puede crearse después del
  alta.

### Supuestos

El usuario confirmó sus proporciones el 2026-12-10 y los redujo a una séptima
parte de la primera estimación. Siguen siendo supuestos, cada uno con su
disparador.

- **S1.** Suponemos ≤ 7 100 comunidades y ≤ 29 altas de comunidad por minuto
  en el primer año.
- **S2.** Suponemos ≤ 714 000 membresías en el primer año, y ninguna comunidad
  con más de 14 300 miembros. *(2026-12-24)* **Reemplazado por ADR 0003:**
  las membresías se reparten entre los servidores de comunidad.

### Objetivos que no vienen del dominio

- **O1. Preparación para un crecimiento previsto.** El usuario espera que el
  sistema crezca. En `communities`, el crecimiento se concentra en
  `Membership` (S2). PostgreSQL lo acompaña con índices, réplicas de lectura y,
  si hiciera falta, particionado de `memberships`, mucho antes de necesitar
  repartir los datos entre servidores.

El caso de estudio de persistencia políglota ya no es un objetivo de este
contexto (ver «Historia de la decisión»). Si el proyecto lo retoma, un
disparador lo vigila.

## Decisión

`communities` persiste en **PostgreSQL**, en un crate
`contexts/communities/infrastructure-postgres` (PER-4), siguiendo la receta de
la plantilla. Detalles que este ADR fija:

- **Una base propia en una instancia compartida.** `communities` comparte la
  instancia de PostgreSQL con `iam` (ADR 0001), pero tiene su propia base
  (`communities`), con su propio usuario y sus propias migraciones. Entre bases
  distintas, PostgreSQL no admite claves foráneas ni joins: `owner_id` es una
  columna sin `REFERENCES`.
- **La tabla `communities`** tiene `UNIQUE (slug)`.
- **El repositorio.** `CommunityRepository` separa `insert` (con
  `CommunityInsertion::{Inserted, SlugTaken}`) de `save`, que solo actualiza
  (punto 10 de «se hace»). La lectura previa de `find_by_slug` en el handler
  queda como una optimización.
- **`Membership`, cuando exista**, es su propia tabla (`memberships`), con
  clave primaria `(community_id, member_id)` y un índice
  `(member_id, community_id)` para la dirección inversa. Su
  `community_id` sí puede referenciar `communities(id)`, porque las dos tablas
  son del mismo contexto. Nunca es un arreglo dentro de `Community`.
  *(2026-12-24)* **Reemplazado por ADR 0003:** `Membership` va en el
  servidor de comunidad, en su propia base, con una comunidad por
  instalación. Su ADR de persistencia se escribe con la reestructuración.

## Alternativas consideradas

| Alternativa | A favor | En contra | Por qué no |
|---|---|---|---|
| PostgreSQL, en su propia base de la instancia compartida (elegida) | Es lo que pide el dominio (balance de los criterios). Una sola tecnología que operar, y la receta de la plantilla. Joins y agregaciones para `Membership` y los reportes. PER-2 garantizado por la estructura. | Sin caso de estudio políglota. La instancia compartida es un punto de falla común de los dos contextos. | — |
| MongoDB | Habría servido de caso de estudio políglota. Esquema flexible para agregados nuevos. | El dominio no lo pide. `Membership` es relacional por forma. La outbox exige un replica set. No hay receta en la plantilla. Es una segunda tecnología que operar. | El dominio no lo justifica, y el usuario decidió el 2026-12-10 no aplicar el caso de estudio aquí. |
| PostgreSQL en la misma base que `iam`, con esquemas separados | Una conexión menos que configurar. | Una clave foránea hacia `iam.accounts` sería posible, y solo la revisión la evitaría. | Una base por contexto hace imposible por estructura lo que PER-2 prohíbe, por el mismo costo. |
| Seguir solo en memoria | Sin costo. | Se pierde todo al reiniciar. | Inviable para el primer despliegue con usuarios (D20). |

*(2026-12-28)* **ADR 0004 ([pilares y gemas](0004-pilares-y-gemas.md),
decisión 10) adopta esta forma en el servidor de comunidad:** una base por
pilar con un esquema por gema, y una base para el núcleo con un esquema por
contexto. Es una excepción a PER-1, con su razón en ese ADR: las conexiones y
el borrado de un pilar en una operación. La clave foránea entre esquemas que
aquí solo evitaba la revisión hoy la detecta
`per_2_migrations_reference_only_their_own_tables`. En el hub sigue rigiendo
una base por contexto, como decide este ADR.

## Tensiones

Con PostgreSQL desaparece la tensión principal de la versión anterior:
`Membership` ya no tira hacia otra base. Quedan dos, que no dependen de la
base elegida. *(2026-12-24)* **Con ADR 0003,** T1 pasa a `directory`, en el
hub, y T2 pasa al servidor de comunidad, junto con DR3, DR4 y DR7. El hub no
conoce las membresías. *(2027-01-01)* Con ADR 0006 (cambio 5) y la decisión
D34 de `docs/roadmap.md`, el `oasis` guarda en `footpath` las villages de
cada persona: es un índice privado de cada persona, no un directorio de
personas ni una copia de la membresía, que sigue en la village (`ochre`).
T2 y el contador de miembros siguen en la village.

**T1. El descubrimiento de comunidades públicas tira hacia un buscador.** Las
dos preguntas de PER-1:

- **a) ¿Es en realidad un modelo de lectura, un registro de solo escritura, un
  índice o una caché?** **Sí:** es un índice de búsqueda alimentado por los
  eventos del contexto.
- **b) ¿Tiene un modelo y un lenguaje propios?** No hace falta responderla:
  con a) en sí, no es un agregado.

No cambia la base de los agregados. Mientras la búsqueda por nombre alcance
con un índice de PostgreSQL (`pg_trgm` o texto completo), no hay almacén
aparte. El disparador DR5 lo vigila.

**T2. Un contador de miembros en `Community` contra la contención.** Si un
cupo o el listado piden el conteo en el agregado, cada alta de un miembro
escribe la fila de la comunidad. No se resuelve aquí. Se decide al diseñar
`Membership`: hay que elegir entre un contador en el agregado (y aceptar la
contención), un conteo consultado sobre `memberships` (sin cupo garantizado) o
un cupo garantizado por la base. El disparador DR4 lo vigila.

## Consecuencias

- **Lo que se gana:**
  - Una sola tecnología de persistencia en el sistema.
  - Unicidad del slug garantizada por la base.
  - Joins y agregaciones para `Membership`.
  - La outbox en la misma transacción que el agregado, sin infraestructura
    extra.
- **Lo que cuesta:**
  - El crate `infrastructure-postgres` de `communities`, con sus migraciones y
    su batería contra una base de prueba.
  - Una base y un usuario más en la instancia, en `docker-compose.yml` y en
    el job de CI que ya existirá para `iam`.
  - **La instancia compartida es un punto de falla común.** Si cae, caen los
    dos contextos, y una carga alta en uno afecta al otro. Lo que se acepta:
    con el volumen de los supuestos, separar instancias costaría más de lo que
    protege. El disparador DR6 lo vigila.
  - El caso de estudio políglota no se hace en este contexto.
- **Lo que queda obligado:**
  - **PER-2.** `communities` guarda solo el `OwnerId` (y, en `Membership`, el
    `MemberId`), sin `REFERENCES` hacia `iam`. Nunca guarda datos de la
    cuenta: un nombre de dueño para mostrar es una copia mantenida por eventos
    de `iam`. Lo verifican `tests/persistence.rs::per_2_migrations_*`,
    `tests/dependencies.rs::hex_1_*` y `per_2_*`, y `architecture-reviewer`
    revisa las consultas. Además, como cada contexto tiene su propia base,
    PostgreSQL rechaza una clave foránea o un join entre ellas.
  - **PER-3.** `insert` con `CommunityInsertion`, y la batería de contrato con
    un slug duplicado y altas concurrentes del mismo slug. Lo verifica
    `tests/contracts.rs::per_3_*`.
  - **PER-4.** `sqlx` solo en `communities/infrastructure-postgres`. Lo
    verifica `tests/persistence.rs::per_4_*`.
  - **PER-1.** Este ADR tiene que nombrar `postgres` en «Decisión», con filas en
    las alternativas y en los disparadores. Lo verifica
    `tests/persistence.rs::per_1_*`.
- **Lo que cruza contextos** (no se implementa ahora):
  - Si la cuenta dueña se borra o se desactiva en `iam`, hace falta un evento
    de `iam` (con su outbox) y un consumidor idempotente en `communities`.
  - Mostrar el nombre del dueño necesitaría el mismo flujo.
  - La membresía del dueño puede crearse dentro de `communities` después del
    alta (un evento interno o un segundo paso del caso de uso). Eso no cruza
    contextos.

  Se hace con el primer flujo que lo pida. Ahí se decide también dónde vive el
  contrato del evento, que es una decisión abierta de PER-2.

  *(2026-12-24)* **Necesita revisión por ADR 0003.** Entre el hub y una
  comunidad, la baja de una cuenta y los cambios de contacto los lleva el
  protocolo versionado, desde el outbox del hub (decisión 4), no un evento
  entre contextos de un mismo proceso.

## Disparadores de reevaluación

| Señal | Dónde se observa | Umbral | Qué se revisa |
|---|---|---|---|
| DR1. Comunidades totales (S1) | `SELECT count(*) FROM communities`, métrica diaria | > 7 100 en el primer año | Los supuestos de volumen. No la base. |
| DR2. Altas de comunidad por minuto (S1) | Métrica de peticiones a la creación de comunidades | p99 > 29/min durante una semana | La contención del índice único y el límite de tasa |
| DR3. Membresías y tamaño máximo de una comunidad (S2) | `count(*)` de `memberships`, y el máximo por `community_id` | > 714 000, o una comunidad con > 14 300 miembros | La paginación y los índices |
| DR4. Contención en la fila de una comunidad (T2) | `pg_stat_activity` y `pg_locks`: esperas de bloqueo sobre `communities` | p95 de espera > 50 ms durante una semana | El contador en el agregado (T2) |
| DR5. Búsqueda de comunidades (T1) | Latencia p95 de la consulta de descubrimiento | > 200 ms durante una semana con su índice | Un modelo de lectura o un buscador aparte, alimentado por eventos |
| DR6. Instancia compartida | Uso de CPU y de conexiones de la instancia, por base (`pg_stat_database`) | Una base > 70 % de la CPU o de las conexiones durante una semana | Separar instancias. Cada contexto ya tiene su propia base, así que separarlo es mover una base, no rediseñar. |
| DR7. Crecimiento previsto (O1) | Comunidades activas y membresías mensuales | ×10 sobre S1 o S2 | Réplicas de lectura, particionado de `memberships` y, recién después, el escalado horizontal |
| DR8. Se retoma el caso de estudio políglota | Decisión del usuario, anotada en `docs/` | El proyecto vuelve a pedir un contexto en otra familia de base | Qué contexto lo sirve mejor. Si es este, se escribe un ADR que reemplace a este. |
