# ADR 0006: el producto se llama Meseret, y sus piezas grandes llevan nombres del mundo *Origins*

| Campo | Valor |
|---|---|
| Estado | Aceptado |
| Fecha | 2026-12-31 |
| Tema | nombres |
| Contextos | `bizmoune`, `amenope`, `footpath`, `agadir`, `baobab`, `ochre`, `gatehouse`, `crossroads` |
| Reemplaza | ninguno |
| Reemplazado por | ninguno |

## Contexto

Los ADR 0003 a 0005 dejaron piezas con nombres provisionales («hub», «Nombre
provisional, hasta la decisión de nombre»), piezas sin nombre (el binario de
`rupu`, el canal general) y nombres en tres estilos: funcionales en inglés
(`iam`, `communities`, `directory`, `membership`, `access`), descriptivos en
español (núcleo, pilar, gema, sobre) y en mapudungun (`witral`, `rupu`). El
producto, que se llamaba kumenity, pasa a llamarse **Meseret**. Este ADR
registra las decisiones de nombres que tomó el usuario y los cambios de
diseño que trajeron. Es documentación: no renombra código. Los renombres van
en trabajos aparte, en [`docs/roadmap.md`](../roadmap.md).

El registro completo de nombres está en [`docs/nombres.md`](../nombres.md),
que es la fuente de verdad. Este ADR no lo repite entero.

### Hechos

- **El código de hoy** tiene dos contextos, `iam` y `communities`, un paquete
  `app` en `apps/server`, la imagen `ghcr.io/kumelemuel/kumenity-backend-rust`
  y las bases `iam` y `communities` (ADR 0001 y 0002).
- **Los contratos públicos de hoy** llevan los nombres antiguos: las rutas
  `/auth/*` y `POST /communities/create`, los códigos `IAM_*` y
  `COMMUNITIES_*` (`communities-api` define además dos códigos `IAM_*`) y las
  variables `IAM_STORE`, `IAM_DATABASE_URL`, `COMMUNITIES_STORE` y
  `COMMUNITIES_DATABASE_URL`. No hay clientes externos todavía.
- **`tools/architecture` lee los ADR.**
  `per_1_persistence_crates_have_an_adr` busca, para cada crate con driver,
  un ADR vigente con `Tema` persistencia que nombre el contexto en el campo
  `Contextos` de la cabecera. No mira el nombre del archivo. Este ADR tiene
  `Tema` nombres, así que ese test no lo lee.
- **La plantilla de ADR del harness** (`templates/backend/adr.md`) solo admite
  reemplazar un ADR aceptado entero. Este proyecto usa notas fechadas en el
  lugar de cada cambio (ADR 0004 y 0005), con la propuesta a ai-harness
  anotada en el roadmap.
- **Meseret (መሠረት)** significa «fundamento» en ge'ez y amárico. Es también un
  nombre de persona común en Etiopía. En npm ya existe un paquete `meseret`.
- La revisión formal de marcas y de dominio de Meseret no está hecha: la hace
  el usuario.

## Decisión

El producto se llama **Meseret**. Sus servicios, contextos y componentes
grandes llevan metáforas de un solo mundo, ***Origins***, el origen de la
humanidad, con África como su lugar. Todo lo de adentro de cada contexto y
todo contrato público es literal, en inglés estadounidense. Ningún nombre se
crea sin discutirlo antes con el usuario.

### 1. Principios

1. **Dominio literal, plataforma en metáfora.** Los pillars, las gemstones y
   todo su interior son literales. Los demás servicios, contextos y
   componentes grandes llevan metáfora.
2. **Dentro de cada contexto, todo es literal:** tipos, estados, casos de
   uso, puertos, adaptadores y tablas.
3. **Los contratos públicos son literales:** rutas, códigos de error,
   variables de entorno y OIDC. No usan la metáfora del contexto, sino su
   función (`IDENTITY_*` en `bizmoune`, `DIRECTORY_*` en `amenope`).
4. **Un solo mundo, *Origins*.**
5. **La metáfora debe predecir** qué hace la pieza. Si confunde, se cambia.
6. **Términos culturales.** Los compartidos son libres. Los de un pueblo
   concreto van solo en piezas internas, con el significado verificado y el
   origen anotado; si son visibles para usuarios, se revisan caso por caso.
   Nada sagrado ni ceremonial, y nada se registra como marca. *Excepción:* el
   producto puede llevar una palabra etíope cotidiana, con su lengua y
   significado anotados, sin reclamar la palabra como propia.
7. **Una línea explica cada nombre** en su `Cargo.toml` (`description`) y en
   `CLAUDE.md`.
8. **Ningún nombre se crea sin discutirlo antes con el usuario.**
9. **Idioma:** inglés estadounidense. *Excepciones:* `ochre`, por decisión
   propia, y las piezas internas que llevan una palabra de una lengua
   africana, si el significado está verificado en más de una fuente y se
   anota la lengua.

**Patrones:** las gemstones son sustantivos en plural, en minúsculas y con
guiones (`trade-agreements`). Las piezas de comunicación entre villages son
lugares.

### 2. Mapa de nombres

Resumen. Las tablas completas (componentes, mensajería, extensión y
gobierno, identidad, identificadores de los contratos, aplicaciones, datos y
código interno) están en [`docs/nombres.md`](../nombres.md).

| Hoy | Nombre | Qué es |
|---|---|---|
| kumenity | Meseret (`meseret`) | El producto |
| hub | `oasis` | Servicio central: identidad, directorio, catálogo y puente |
| servidor de comunidad | `village` | Lo que instala cada comunidad |
| núcleo | `foundation` | Parte de la village que siempre está presente |
| pilar / gema | `pillar` / `gemstone` | Unidad que se instala / unidad que se activa, un contexto delimitado |
| `iam` | `bizmoune` | Contexto del oasis: cuentas, login, sesión del oasis, tokens y consentimientos; será el proveedor OIDC |
| `communities` / `directory` | `amenope` | Contexto del oasis: directorio de villages |
| *(nuevo)* | `footpath` | Contexto del oasis: villages de cada persona, con sus solicitudes y estados |
| `rupu` | `agadir` | Servicio del oasis con despliegue propio: guarda y entrega sobres cifrados sin leerlos |
| canal general | `baobab` | Servicio aislado del oasis (futuro): el canal común a todas las villages |
| `membership` | `ochre` | Contexto de la village: membresía, datos de contacto y último estado conocido |
| `access` | `gatehouse` | Contexto de la village: login con dos entradas y sesión local. No decide permisos |
| `witral` | `crossroads` | Contexto de `foundation`: recibe, autoriza, entrega y registra todo mensaje |

**Meseret no es `foundation`.** Meseret nombra el producto entero;
`foundation`, la parte de la village que siempre está presente.

**Lo que no se renombra todavía.** El repositorio, la imagen y sus rutas
siguen llamándose `kumenity-backend-rust` hasta su renombre. Los enlaces y
comandos que hoy funcionan con ese nombre no cambian. En la historia de los
ADR se conserva kumenity, y los nombres antiguos.

### 3. Cambios de arquitectura

Las decisiones de nombres trajeron cambios de diseño. Cada uno lleva su nota
fechada (2026-12-31) en el ADR que cambia.

**En ADR 0003:**

1. **Dos logins.** El del oasis lista las villages de la persona y permite
   buscar otras y pedir membresía. El de cada village es independiente y
   está siempre disponible.
2. **Paso automático a la village.** Desde el oasis se entra con un clic: la
   village le pide al oasis que confirme la identidad. Ningún token viaja en
   la redirección. El oasis necesita sesión propia (`OasisSession`).
   *(2027-01-01)* **El mecanismo es el de ADR 0003, decisión 1** (decisión
   D35 de `docs/roadmap.md`): `OasisSignIn` es el flujo de código de
   autorización con PKCE. Si hay una `OasisSession` abierta, el oasis
   responde sin pedir credenciales (autenticación silenciosa), y en la
   redirección viaja el código, no un token.
3. **Límites del login de la village** (`LocalSignIn`). Solo sirve a quien ya
   es miembro, y cada village puede desactivarlo con su gobernanza. Nadie
   crea una cuenta en una village sin pasar por el oasis.
4. **Se elimina el modo emergencia.** Ya no hay que detectar si el oasis está
   caído: se cierra esa pregunta abierta.
5. **El oasis guarda el vínculo con cada village.** `footpath` guarda la
   lista, las solicitudes y el estado (solicitada, activa o terminada), que
   informa la village. Esto cambia «el hub no guarda la membresía»: la
   village sigue siendo la autoridad, y lo que informa es una declaración
   suya que no otorga identidad, sesión ni permisos fuera de ella (la regla
   de aislamiento de ADR 0005, D10).
6. **Solicitud de membresía.** La búsqueda y el consentimiento ocurren en el
   oasis; la solicitud se completa en la village, con sus reglas.
7. **Contextos que estaban abiertos.** El acceso (`gatehouse`) se separa de
   la membresía (`ochre`). Los consentimientos quedan en `bizmoune`.
8. **`bizmoune` y `footpath` se coordinan con eventos.** Retirar el
   consentimiento cierra el sendero, y terminar la membresía detiene la
   entrega de datos nuevos. Si se contradicen, manda `bizmoune`: ningún dato
   sale sin consentimiento vigente.
9. **Aplicaciones.** `apps/hub` y `apps/community` pasan a `apps/oasis` y
   `apps/village`. La prohibición de compartir contextos se mantiene con los
   nombres nuevos.

**En ADR 0004:** solo nombres (pillar, gemstone, `foundation`,
`pillar-contract`, `pillar-sdk`, `pillar-manifest`, `mason`, `mosaic`,
`pillar-management`, `component-catalog`, `quarry`, `SignedIndex` y los
identificadores que estaban en español).

**En ADR 0005:** `witral` pasa a `crossroads` y `rupu` a `agadir`, con su
aplicación en `apps/agadir`; el canal general se llama `baobab`; la
«identidad» como servicio es `bizmoune`. La tabla «Nombres» de ese ADR se
conserva como historia, con una nota que la reemplaza.

### 4. Regla de nombres

Ningún elemento técnico ni contexto delimitado se crea sin discutir antes su
nombre con el usuario. La regla y su alcance están en `CLAUDE.md`. Un nombre
solo entra a [`docs/nombres.md`](../nombres.md) después de confirmarlo.

## Alternativas consideradas

Se registran solo los motivos que dio el usuario. Donde no hubo motivo, la
alternativa se anota sin inventarlo. El análisis no registró ventajas ni
desventajas por separado, así que la tabla no tiene esas columnas.

| Pieza | Alternativa descartada | Por qué no |
|---|---|---|
| Estilo | Nombres en mapudungun (`witral`, `rupu` y otros nuevos) | Para no complicar el producto. Todo pasa a inglés, con las excepciones del principio 9 |
| Estilo | Nombres funcionales en toda la plataforma (`iam`, `directory`, `membership`) | Se prefieren metáforas en las piezas grandes, con todo lo de adentro literal para no perder claridad |
| Paquete `app` | Mantener `app` → `server` (roadmap, punto 8 #6) | Queda sin efecto, para no renombrar dos veces |
| `foundation` | `core` | Ya se usa en el harness |
| `foundation` | `kernel` | Ya es una capa |
| `village` | `community-server`, `host`, `node`, `instance` | — |
| `gemstone` | `stone` | — |
| `gemstone` | `gem` | Es el paquete de Ruby |
| `agadir` y `crossroads` | `mailroom`, `relay`, `messaging`, `message-relay`, `oracle`, `atrium`, `viaduct`, `agora`, `griot` | — |
| `agadir` y `crossroads` | `okyeame` | Tiene un papel ritual |
| `baobab` | `commons`, `baraza`, `kgotla` | — |
| `amenope` | `ishango`, `atlas`, `lukasa` | — |
| `ochre` | `clan` y `tribe` | Nombran al grupo, no la pertenencia |
| `ochre` | `kinship`, `undugu`, `navel` | — |
| `gatehouse` | `threshold`, `gatepost`, `mlango`, `thorngate` | — |
| `gatehouse` | `stile` | Se confunde con *style* |
| `gatehouse` | `gateway` | Sufijo reservado en el harness |
| `gatehouse` | `gatehome` | No existe en inglés |
| `gatehouse` | `zareba` | Ligada a la historia esclavista |
| `gatehouse` | `boma` | Ligada a la historia colonial |
| `footpath` | `pact`, `laetoli`, `trail`, `tether` | — |
| `quarry` | `bazaar` | Sugiere comprar |
| `quarry` | `pillar-catalog` | — |
| `mason` | `plinth` | Es pasiva |
| `mason` | `pillar-loader` | — |
| `mosaic` | `blombos` | Sugiere relación con `ochre` |
| `mosaic` | `loom` | — |
| `mosaic` | `canvas` | Choca con HTML |
| `VillageSteward` | `VillageOwner` | Dice que alguien posee la comunidad |
| `VillageSteward` | `VillageFounder` | Quien fundó algo lo será siempre |
| Meseret | `wonfel`, `abol`, `debo`, `Meserete Sew` | — |
| Meseret | `hibret` | Es un banco |
| Meseret | `mahber` | Uso religioso |
| Meseret | `gebeta` | Es un videojuego |

## Tensiones

**T1. Metáfora frente a claridad.** Un nombre como `agadir` o `bizmoune` no
dice su función a quien lo lee por primera vez. Se acepta porque solo lo
llevan las piezas grandes, con una línea que lo explica en su `Cargo.toml` y
en `CLAUDE.md` (principio 7), y porque los contratos públicos siguen siendo
literales (principio 3). Lo vigila el disparador de metáforas que confunden.

**T2. Nombres nuevos frente a código con los antiguos.** Hasta terminar los
renombres, la documentación habla de `bizmoune` y el código de `iam`. Se
acepta: `docs/nombres.md` tiene la equivalencia, y los renombres van antes de
las funcionalidades nuevas.

## Consecuencias

- **Lo que se gana:**
  - Un solo vocabulario, en inglés, para el código y la documentación
    técnica, con una fuente de verdad.
  - Los contextos que estaban abiertos en ADR 0003 quedan decididos:
    `gatehouse` y `ochre` en la village, los consentimientos en `bizmoune`.
  - Se cierra la pregunta de cómo detecta la village que el oasis está caído.
- **Lo que cuesta:**
  - Cinco renombres en el código, un PR por trabajo, cada uno con el CI en
    verde y sin alias de los nombres antiguos (roadmap, «Renombres»).
  - Cambios de contrato en rutas, códigos y variables, que conviene hacer
    antes de tener clientes externos.
  - `footpath`, un contexto nuevo del oasis, y una sesión propia del oasis.
  - El oasis guarda un vínculo con cada village, que antes no guardaba.
- **Lo que queda obligado:**
  - Ningún elemento técnico ni contexto delimitado se crea sin discutir su
    nombre con el usuario. Hoy lo verifica solo la disciplina: la propuesta a
    ai-harness de un test que compare contextos, paquetes, binarios y bases
    con el registro, y de un hook que impida al agente agregar entradas, está
    en el roadmap.
  - Cada crate nuevo lleva en su `description` la línea que explica su
    nombre.
  - Los contextos y aplicaciones que todavía no existen nacen con su nombre
    nuevo.
  - Las migraciones ya aplicadas no se renombran ni se editan.

## Pendientes

No se resuelven aquí. Las preguntas abiertas están también en «Decisiones
abiertas» de `docs/roadmap.md`.

**Preguntas abiertas:**

- La revisión formal de marcas y de dominio de Meseret, que hace el usuario.
  *(2027-01-01)* Es un trabajo del usuario en el roadmap, antes de R5, que
  espera su resultado (decisión D42 de `docs/roadmap.md`).
- El prefijo de los paquetes npm de los frontends.
- Si las relaciones entre villages merecen un contexto propio, fuera de
  `crossroads`.
- Dónde vive `oasis-protocol` en el harness.
- ~~Cómo usa `LocalSignIn` el `LastKnownAccountStatus`, ahora que el login de
  la village es permanente.~~ *(2027-01-01)* **Cerrada** (decisión D37 de
  `docs/roadmap.md`): se mantiene la regla de ADR 0003, decisión 5. Una
  cuenta suspendida en su último estado conocido no entra por
  `LocalSignIn`.
- Los roles y permisos dentro de la village (etapa 4).

**Elementos sin nombre** (se discuten con el usuario antes de usarlos):

- Los prefijos de los códigos de error y de las variables de `footpath`,
  `agadir`, `baobab`, `ochre`, `gatehouse` y `crossroads`. Solo están
  decididos `IDENTITY_*` (`bizmoune`) y `DIRECTORY_*` (`amenope`).
- La base de `footpath` y la de `baobab`, y los esquemas de `ochre` y de
  `gatehouse` dentro de la base `foundation`.
- El binario y la aplicación de `baobab` (no puede llamarse solo `baobab`).
- Los binarios de `apps/oasis` y `apps/village`: está decidido el paquete
  (`oasis`, `village`), no el binario, que hoy es `app`. Tampoco el servicio
  `app` de `docker-compose.yml`. *(2027-01-01)* **Decididos los de
  `apps/oasis`** (decisión D42 de `docs/roadmap.md`): el binario y el
  servicio de compose se llaman `oasis` (R2). Sigue pendiente el binario de
  `apps/village`.
- Los subdominios del oasis y de `baobab`. Solo está decidido `envelopes`,
  el de `agadir`.
- ~~El prefijo de las claves de los límites de frecuencia, que hoy empiezan con
  `iam:`.~~ *(2027-01-01)* **Decidido** (decisión D42 de
  `docs/roadmap.md`): `identity:` (R3).
- ~~El código de error de `WrongVerificationCode`: hoy es
  `IAM_ACCOUNT_INVALID_VERIFICATION`, y está decidido el prefijo
  (`IDENTITY_`), no el resto.~~ *(2027-01-01)* **Decidido** (decisión D42
  de `docs/roadmap.md`): `IDENTITY_WRONG_VERIFICATION_CODE` (R3).
- Las gemstones básicas de `communication`, `governance` y `organization`
  del MVP, y los grupos internos de `organization` (que no se llaman
  *organizations*).
- El papel de quien opera la village (el «administrador» de ADR 0003), que
  no es un rol de gobierno. *(2027-01-01)* Se decide en el lote de nombres
  de la etapa 2. Mientras tanto, los documentos vigentes dicen «quien opera
  la village» y no usan «administrador» (decisión D40 de
  `docs/roadmap.md`).

## Disparadores de reevaluación

| Señal | Dónde se observa | Umbral | Qué se revisa |
|---|---|---|---|
| Resultado de la revisión de marcas y dominio (Hechos) | La revisión que hace el usuario, anotada en `docs/roadmap.md` | Un conflicto de marca o de dominio con Meseret | El nombre del producto |
| Una metáfora que confunde (principio 5, T1) | Revisiones de PR, issues y preguntas sobre qué hace una pieza | Una pieza cuya función se interpreta mal por su nombre | Ese nombre: se cambia |
| Un término cultural visible para usuarios (principio 6) | Textos al público, interfaz y documentación de instalación | El primer término de un pueblo concreto que vaya a ser visible para usuarios | Ese término, caso por caso |
