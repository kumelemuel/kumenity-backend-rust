# ADR 0004: el servidor de comunidad se extiende con pilares que se instalan y gemas que se activan

| Campo | Valor |
|---|---|
| Estado | Aceptado |
| Fecha | 2026-12-28 |
| Tema | arquitectura |
| Contextos | `membership` |
| Reemplaza | ninguno |
| Reemplazado por | ninguno |

> *(2026-12-30)* **ADR 0005 ([comunicación entre
> comunidades](0005-comunicacion-entre-comunidades.md)) amplía este ADR.**
> Los mensajes entre gemas pasan por Witral, un contexto del núcleo con base
> propia. El contrato de pilar suma `enviar`, los contratos externos y los
> compromisos vigentes. Un valor por defecto «requiere una decisión» nombra a
> un encargado. El MVP suma una etapa 5. Cada parte lleva su nota.
>
> *(2026-12-31)* **ADR 0006 ([nombres](0006-nombres.md)) renombra las piezas
> de este ADR, sin cambiar sus decisiones.** El texto conserva los nombres de
> su fecha. Equivalencias: pilar y gema son `pillar` y `gemstone`; el
> servidor de comunidad, la `village`; el núcleo, `foundation`; el contrato
> de pilar, `pillar-contract`; el SDK del contrato, `pillar-sdk`; el
> manifiesto, `pillar-manifest`; el cargador, `mason`; la interfaz,
> `mosaic`; el panel, `pillar-management`; el catálogo de componentes,
> `component-catalog`; el catálogo de pilares, `quarry`; el índice firmado,
> `SignedIndex`; el registro, `pillar-registry`; el punto de autorización,
> `download-authorization`; el dueño de la comunidad, `VillageSteward`.
> Los pilares son `communication`, `governance`, `organization`, `economy` y
> `wellbeing`. Los identificadores en español pasan a inglés (ver las notas
> de las decisiones 10, 12 y 14). La lista completa está en
> [`docs/nombres.md`](../nombres.md).

## Contexto

ADR 0003 ([arquitectura federada](0003-arquitectura-federada.md)) divide
kumenity en un hub de identidad y servidores de comunidad. Lo que una
comunidad hace con su servidor (conversar, organizarse, gobernarse,
administrar su economía) no cabe en un solo producto igual para todas: cada
comunidad elige qué necesita. Este ADR fija cómo se extiende el servidor de
comunidad, antes de escribir su código. El orden del trabajo está en
`docs/roadmap.md`.

### Vocabulario

| Término | Significado |
|---|---|
| Pilar | Unidad de distribución, versión e instalación. Agrupa gemas de un mismo ámbito: comunicación, economía, bienestar, organización, gobernanza |
| Gema | Unidad de activación dentro de un pilar. Es exactamente un contexto delimitado |
| Núcleo | Parte del servidor de comunidad que siempre está presente: membresía, sesión, interfaz, carga de pilares y reparto de mensajes |

**Un pilar se instala; una gema se activa.** El resto de los términos (contrato,
manifiesto, índice firmado, orden, copia local…) está en el glosario de
[`docs/vision.md`](../vision.md). Quedan retirados «módulo» (para una gema),
«Sphere» y «pilar de base» (ver la decisión 6).

*(2026-12-31)* Con ADR 0006, los términos de esta tabla son `pillar`,
`gemstone` y `foundation`.

### Hechos

- **ADR 0003** reparte el servidor de comunidad en contextos propios, empezando
  por `membership`, y deja abierto si el acceso va en `membership` o en un
  contexto `access` aparte. Antes de reestructurar pone tokens asimétricos,
  eventos con outbox, la comunidad como frontera de los datos y la
  preparación para producción (decisión 8).
- **Persistencia de hoy.** `iam` y `communities` usan una base cada uno en una
  instancia de PostgreSQL compartida (ADR 0001 y 0002), como pide PER-1 por
  defecto. ADR 0002 descartó «la misma base que `iam`, con esquemas
  separados» porque una clave foránea entre contextos sería posible y solo la
  revisión la detectaría. Desde entonces,
  `per_2_migrations_reference_only_their_own_tables` sí la detecta.
- **Imagen.** El servidor se construye con una nightly fijada
  (`rust-toolchain.toml`) sobre `distroless/cc-debian13`, con glibc. Se
  publica en GHCR (#102).
- **Los tests de arquitectura de hoy** (`tools/architecture`, copia fiel de
  ai-harness v1.6.1) no tienen reglas sobre `unsafe`, sobre los tipos que
  expone un contrato, sobre mensajes serializables ni sobre capacidades
  declaradas. Un test nuevo ahí rompe la copia fiel (ADR 0003, decisión 7).
- **Prueba mínima de carga dinámica**, en Rust 1.100.1 con tokio 1.55.1, sin
  base de datos ni HTTP:

  | Prueba | Resultado |
  |---|---|
  | El servidor ejecuta un futuro de la biblioteca que usa tokio, con ABI de Rust | El proceso aborta: cada lado tiene su propia copia de tokio |
  | `panic!` que cruza la frontera | El proceso aborta |
  | `panic!` atrapado dentro de la biblioteca | El servidor sobrevive |
  | Runtime propio y mensajes serializados sobre ABI de C | Funciona |
  | Escritura en memoria inválida | El proceso muere |
  | Descargar la biblioteca con un hilo activo | El código sigue en memoria |

- **Equipo.** Una o dos personas, con desarrollo asistido por agentes (ADR
  0003, S2).

### Supuestos

Cada uno tiene un disparador abajo.

- **S1. Los errores de memoria de un pilar serán raros**, porque solo nosotros
  publicamos pilares (decisión 1) y el `unsafe` se limita al cargador y a la
  frontera del SDK.
- **S2. El PostgreSQL de quien instala permite crear bases** y hacer un
  respaldo físico.
- **S3. Las conexiones alcanzan** para un grupo por pilar, con su límite, más
  el del núcleo.
- **S4. Un catálogo de componentes con significado cubre a casi todas las
  gemas**, y crece por componentes que sirven a varias.
- **S5. El contrato se estabiliza** lo bastante para sostener tres
  repositorios sin que cada cambio rompa los pilares.

## Decisión

El servidor de comunidad es un **núcleo** que siempre está presente, más
**pilares** que se descargan del catálogo e instalan, cada uno con **gemas**
que se activan por separado. Un pilar es una biblioteca nativa cargada en el
proceso del servidor, con una frontera de ABI de C y mensajes serializados y
versionados. Solo nosotros publicamos pilares.

### 1. Quién construye y publica pilares

Solo nosotros publicamos pilares. Los pilares **libres** aceptan
contribuciones externas por PR, que revisamos y publicamos nosotros. Los
pilares **privados o de pago** los crea solo el dueño del proyecto y no
aceptan PR. **No existirán pilares publicados por terceros**: es una decisión
cerrada, no diferida.

### 2. Forma técnica de un pilar

Un pilar es una biblioteca nativa (`.so`) que el servidor carga dentro de su
proceso. La frontera usa **ABI de C con mensajes serializados y versionados**.
Cada pilar trae su propio runtime asíncrono y atrapa sus `panic!` en la
frontera.

La prueba mínima (ver «Hechos») lo exige: con ABI de Rust, cada lado tiene su
propia copia de tokio y el proceso aborta; un `panic!` que cruza la frontera
también lo aborta. Con un runtime propio, `panic!` atrapado y mensajes sobre
ABI de C, funciona. WASM queda **descartado**: su ventaja principal era aislar
código de terceros, y no lo habrá (decisión 1).

- **Desinstalar** borra los datos al momento, pero el código sale de memoria
  al reiniciar: descargar una biblioteca con un hilo activo la deja en
  memoria. **Actualizar un pilar también exige reiniciar.**
- **El `unsafe` se limita al cargador y a la frontera del SDK.** Lo vigilarán
  tests de arquitectura (ver «Lo que queda obligado»).
- **La imagen no puede usar un binario estático con musl**: necesita el
  cargador dinámico. La de hoy (glibc) ya cumple.
- **El grupo de conexiones de cada pilar tiene un límite.**

### 3. Restricciones entre gemas

Rigen también entre gemas del mismo pilar:

- Las gemas se comunican solo con mensajes serializables y versionados
  (decisión 11).
- Ninguna gema lee tablas de otra ni comparte transacción con ella.
- Cada gema declara las capacidades que usa. **Son informativas:** se muestran
  al instalar y no se imponen en ejecución.
- El contrato no expone tipos de axum ni de sqlx.
- *(2026-12-30)* **Con ADR 0005 (D1 a D3):** todo mensaje entre gemas pasa por
  Witral, también entre gemas del mismo pilar. Todo mensaje recibido lleva su
  origen, y lo que viene de otra comunidad entra por una entrada distinta de
  la interna.

### 4. Pilar y gema

Un pilar se instala; una gema se activa. **Gema = contexto delimitado = crate
= esquema**, uno a uno.

- No todo contexto es una gema: la membresía y la sesión son del núcleo y no
  se desactivan.
- Si dos funciones comparten modelo e invariantes, son una gema con una
  opción de configuración. Si son dos modelos que siempre van juntos, son dos
  gemas y una requiere a la otra (decisión 9).

### 5. Ciclo de vida

- **Instalar y desinstalar** son operaciones del pilar. **Activar y
  desactivar**, de la gema. «Desactivar un pilar» apaga todas sus gemas.
- Desactivar conserva los datos.
- Desinstalar borra permanentemente los datos de todas las gemas del pilar,
  con aviso explícito.
- Se pueden borrar los datos de una sola gema, con las mismas reglas.
- **Reglas para borrar:**
  - desactivar antes;
  - ofrecer una exportación;
  - bloquear si otra gema instalada depende de ella;
  - un aviso exacto, que mencione los respaldos y las copias que guarden
    otras gemas;
  - *(2026-12-30, ADR 0005, D14)* con compromisos externos vigentes, un plan:
    se ofrece exportar, se avisa a las contrapartes y después se borra. Para
    saberlo, el núcleo pregunta a cada gema «¿qué compromisos externos tienes
    vigentes?», una operación del contrato de pilar.
- **Provisional:** solo el **dueño** de la comunidad instala pilares y activa
  gemas, hasta que se diseñen los roles. El dueño es la cuenta que inicializa
  la comunidad en su servidor de comunidad. Normalmente es la misma que la
  registró en el directorio del hub, pero el software no lo garantiza.
- *(2027-01-01)* **El dueño pasa a ser `VillageSteward`, y el cargo es
  transferible** (decisión D38 de `docs/roadmap.md`). Es un cambio de
  diseño, no solo un renombre, aunque la nota de ADR 0006 en la cabecera
  diga «sin cambiar sus decisiones»: la cuenta que inicializa la village es
  el primer `VillageSteward`, y el cargo puede pasar a otra persona. Cómo se
  transfiere y quién lo decide se diseña con los roles, en la etapa 4. El
  papel provisional no cambia: hasta entonces, solo el `VillageSteward`
  instala pillars y activa gemstones.

### 6. No hay pilares de base

Todos los pilares son opcionales y se descargan. **Al inicializar una
comunidad se ofrece elegir qué pilares instalar.** La elección se puede
omitir, y los pilares se instalan después desde el panel. Gobernanza,
Comunicación y Organización viven en el repositorio de pilares libres, como
los demás.

Esto reemplaza la idea original de **pilares de base** desactivables, que
queda retirada. El servidor funciona sin ningún pilar, solo con el núcleo.

### 7. Costura con la gobernanza

Una gema pregunta al núcleo por valores de configuración y por autorización.
La autorización tiene **tres respuestas: permitido, denegado o requiere una
decisión**.

- El contrato **no supone** que existan administradores, votaciones ni
  fundadores: cada comunidad definirá su forma de gobierno.
- Cada gema declara sus **políticas gobernables** con un valor por defecto.
  Sin Gobernanza, rigen esos valores.
- Ninguna gema depende de Gobernanza, y Gobernanza no conoce gemas concretas.
  Ambas dependen del contrato del núcleo.
- *(2026-12-30, ADR 0005, D13)* **El valor por defecto de una política puede
  ser «requiere una decisión».** En ese caso, la política nombra también a un
  **encargado de decidir**, elegido entre los miembros de la comunidad, que
  decide mientras no haya Gobernanza. A futuro, quién decide se relaciona con
  Gobernanza y con Organización. Quién designa al encargado, y quién es al
  inicializar la comunidad, se decide con el diseño de roles
  (`docs/roadmap.md`).

### 8. Versiones y compatibilidad

El **contrato de pilar** tiene su propia versión. El servidor declara cuáles
soporta y el pilar, cuál necesita.

- Mientras el contrato sea 0.x, el servidor soporta solo la versión actual.
  Desde la 1.0, la versión mayor actual y la anterior.
- **El contrato 1.0 se declara** cuando los tres pilares del MVP
  (Comunicación, Gobernanza y Organización) cumplan el criterio de éxito
  (decisión 16).
- La matriz de compatibilidad se calcula a partir de los manifiestos; nadie
  la mantiene a mano.
- El protocolo entre hub y comunidad (ADR 0003) se versiona aparte: los
  pilares no hablan con el hub.
- Si un pilar instalado no es compatible, el servidor arranca sin él, conserva
  sus datos y lo avisa en el panel.
- **Archivo perdido.** El núcleo recuerda qué pilares y versiones hay
  instalados. Si falta un `.so` al arrancar, lo descarga de nuevo en esa misma
  versión; si no puede, arranca sin él y conserva los datos. El registro no
  elimina versiones publicadas.

### 9. Dependencias

- Se declaran entre gemas, con un rango de versiones del pilar que las
  contiene. Pueden ser requeridas u opcionales.
- Al desactivar una gema de la que otras dependen, el panel muestra todo lo
  que se apagará y pide una confirmación.
- Desinstalar sigue bloqueado mientras existan dependientes.
- Se prohíben los ciclos entre gemas y entre pilares. La CI los detecta antes
  de publicar.

### 10. Datos

En el servidor de comunidad: **una base por pilar, un esquema por gema**, y
una base para el núcleo, con un esquema por cada contexto del núcleo. En el
hub se mantiene una base por contexto (ADR 0001 y 0002).

*(2026-12-30, ADR 0005, D2)* **Un contexto del núcleo puede aislarse en su
propia base** cuando lo necesite, con sus razones documentadas en un ADR.
Witral es el primero: tiene base propia, para que el reparto de mensajes no
comparta base con el resto del núcleo.

**Excepción a PER-1.** PER-1 pide, por defecto, una base por contexto. Aquí
la regla se precisa en tres aspectos:

- la **propiedad** de los datos es siempre de la gema;
- el **motor** lo declara la gema;
- la **ubicación** la decide la plataforma.

Una gema es dueña de su esquema como un contexto es dueño de su base: PER-2
sigue entero (decisión 3). Esta precisión de PER-1 se propone a ai-harness
(ver `docs/roadmap.md`).

- El respaldo oficial es físico y de toda la comunidad. No se soporta
  restaurar un solo pilar.
- El servidor necesita permiso para crear bases.

**Almacenamiento.** Cada gema declara `del_pilar` (PostgreSQL, por defecto) o
`propio`. *(2026-12-31)* Con ADR 0006, los identificadores son
`pillar_database` y `own_database`, y las bases por pilar se llaman
`pillar_<nombre>`, con un esquema por gemstone (`pillar_economy`, esquema
`trade_agreements`):

| Responsabilidad | `del_pilar` | `propio` |
|---|---|---|
| Crear y migrar | Plataforma | Gema |
| Estado y mensajes salientes de forma atómica | SDK sobre PostgreSQL | Gema |
| Respaldar y restaurar | Respaldo físico común | Gema |
| Borrar al desinstalar | Plataforma | Gema |
| Exportar y borrar los datos de una persona | Gema | Gema |

*(2026-12-30, ADR 0005, D3)* **«Estado y mensajes salientes de forma
atómica».** Con `del_pilar`, el SDK ofrece `enviar(mensaje)`, que anota el
mensaje en el **buzón técnico** del esquema de la gema, dentro de su
transacción. El núcleo crea y migra el buzón; Witral lo lee y lo vacía. No es
una llamada por la frontera de ABI de C: ocurre dentro del pilar, con su
grupo de conexiones. Como el contrato no expone tipos de sqlx (decisión 3),
el SDK ofrece su propio tipo de transacción, y el esquema del buzón se
versiona con el contrato de pilar. Al recibir, la entrega marca el `id` como
procesado en el esquema de la gema, en la misma transacción. Con `propio`, la
gema ofrece un buzón equivalente: escribe el mensaje en la misma transacción
que su cambio, deja que Witral lo recoja por `id` y marca los recibidos como
procesados.

`propio` declara si es embebido o externo, exige su propio ADR y obliga a
pausar las escrituras durante el respaldo. El contrato lo contempla, pero el
servidor lo rechaza con un mensaje claro hasta que exista la primera gema que
lo use.

**Migraciones.** El núcleo ejecuta las de las gemas `del_pilar`; las `propio`
migran solas.

- Corren al instalar o actualizar, también para gemas inactivas.
- Solo avanzan, y dejan el esquema utilizable por la versión anterior. Si no
  es posible, el panel exige un respaldo antes.
- Si fallan, sigue el pilar anterior.

**Obligaciones de toda gema:** exportar sus datos en un formato documentado, y
borrar o anonimizar los datos de una persona. El MVP no promete importar.

### 11. Comunicación entre gemas

| Mensaje | Uso | Cómo viaja |
|---|---|---|
| Evento | Informar un hecho | Outbox |
| Consulta | Leer sin efectos | Llamada directa |
| Orden | Pedir una acción | Outbox; el resultado vuelve como evento |

- Las órdenes son asíncronas porque una acción puede «requerir una decisión»
  y tardar días.
- Transacción dentro de una gema; consistencia eventual entre gemas. Los
  receptores reconocen mensajes repetidos.
- El núcleo reparte los mensajes sobre PostgreSQL. No se agrega Redis ni otro
  broker en el servidor de comunidad.
- Toda **copia local** se puede reconstruir consultando a su dueño. Cubre la
  activación tardía y la reactivación.

*(2026-12-30)* **Con ADR 0005 (D1 a D3), el reparto lo hace Witral**, con el
mismo mecanismo que entre comunidades. Las tres clases se mantienen como
significado, y viajan así:

| Clase | Cómo viaja |
|---|---|
| Evento | Publicación, por el buzón técnico y el outbox general de Witral |
| Orden | Mensaje dirigido, por el mismo camino |
| Resultado de una orden | Respuesta correlacionada a quien ordenó. Si el hecho interesa a otras gemas, la gema que ejecutó publica además su evento. Esto precisa «el resultado vuelve como evento» |
| Consulta | Camino síncrono de Witral, sin buzón ni outbox. Solo local |

Cada gema define sus eventos y órdenes en un **contrato de comunicación**
versionado, distinto del contrato de pilar. Un contrato es interno por
defecto, y solo sale de la comunidad si la gema lo declara externo.

### 12. Interfaz

La interfaz vive en el núcleo. Cada gema **describe** lo que ofrece y el
núcleo lo dibuja. Los pilares no traen JavaScript.

- El catálogo es de componentes con significado (`conversación`, `votación`,
  `lista`, `detalle`, `formulario`), no de piezas primitivas. Se versiona con
  el contrato. *(2026-12-31)* Con ADR 0006: `conversation`, `vote`, `list`,
  `detail` y `form`.
- Cada gema expone páginas y menú, componentes con sus consultas, acciones
  enviadas como órdenes y su esquema de configuración. Gobernanza usará ese
  mismo esquema.
- No hay interfaz propia de las gemas. Si una no cabe en el catálogo, se
  amplía el catálogo.

### 13. Repositorios, catálogo y distribución

Tres repositorios desde el primer día:

| Repositorio | Contenido | PR externos |
|---|---|---|
| Principal | Hub, servidor de comunidad y SDK del contrato | No, hasta elegir la licencia |
| Pilares libres | Pilares gratuitos, incluidos Comunicación, Gobernanza y Organización | Sí, una vez elegida la licencia |
| Pilares privados | Pilares de pago | No |

- El hub publica un **índice**: nombre, versión, contrato necesario,
  dependencias, acceso y huella de cada archivo. Los archivos viven en un
  **registro** (GHCR).
- **Firma la CI, nunca el hub.** El servidor trae la llave pública en su
  imagen y verifica firma y huella antes de cargar. Así, un hub comprometido
  no puede ejecutar código en las comunidades.
- Si el hub o el registro fallan, no se puede instalar ni actualizar, pero lo
  instalado sigue funcionando.
- En desarrollo, el servidor carga pilares desde una carpeta local.

El **catálogo de pilares** es distinto del directorio de comunidades de ADR
0003: uno lista pilares, el otro comunidades.

### 14. Monetización, sin construirla

- Se vende el pilar. El índice tiene un campo de acceso: `libre` o
  `requiere_autorizacion`. Hoy todos son libres. *(2026-12-31)* Con ADR
  0006: `open` y `authorization_required`.
- La descarga pasa por un punto de autorización que hoy siempre permite.
- Un pilar instalado nunca se apaga por falta de pago ni por una caída del
  hub.
- No hay verificación de licencias dentro de los pilares.
- Las licencias de los tres repositorios y las condiciones de contribución se
  eligen juntas, con asesoría legal, antes del primer PR externo. **Punto por
  revisar:** un pilar privado corre en el mismo proceso que el servidor, y eso
  puede chocar con una licencia copyleft.

### 15. Preparativos para la comunicación entre comunidades

Sin construir nada más:

1. Los identificadores son únicos entre comunidades.
2. Todo mensaje lleva la comunidad de origen.
3. Los pilares nunca hablan con el exterior: lo hará el núcleo.
4. Lo que llegue de otra comunidad es una solicitud, nunca una autorización,
   y se evalúa localmente.

*(2026-12-30)* **Decidida en ADR 0005**, que entra al MVP. El núcleo que habla
con el exterior es Witral. El punto 4 sigue la regla de aislamiento de ADR
0005, D10. El contrato de pilar suma, para cada gema:

- **`enviar(mensaje)`**, con la garantía de la decisión 10 (el buzón técnico).
  *(2026-12-31)* Con ADR 0006, `send`, y el buzón técnico, `GemstoneOutbox`;
- **la declaración de sus contratos externos:** versión, campos con datos
  personales y nivel mínimo de relación (sin verificar o verificada);
- **«¿qué compromisos externos tienes vigentes?»**, que usa la desinstalación
  (decisión 5);
- **una entrada para lo externo**, distinta de la interna, y el origen en todo
  mensaje recibido.

### 16. MVP

**Criterio de éxito:** tres pilares interactúan sin que ninguno conozca a los
otros. Se prueba con dos condiciones:

1. **Gobernanza cambia cómo se comporta Comunicación.** Ejemplo: retirar una
   publicación requiere una decisión, la comunidad vota y la acción se
   ejecuta o se descarta.
2. **Gobernanza decide cómo se comporta Comunicación según las
   organizaciones que define Organización.** Por ejemplo, en un canal solo
   publican los miembros de un equipo, o retirar una publicación lo decide el
   equipo que la tiene a cargo. Pone a prueba la flexibilidad del contrato:
   una regla combina los tres pilares, y ninguno conoce a los otros. Lo que
   Organización ofrece llega por el contrato (eventos y consultas), nunca por
   sus tipos. El ejemplo concreto se define en la sesión de alcance de
   Organización.

| Etapa | Resultado |
|---|---|
| 1 | Lo que ADR 0003 pone primero (decisión 8): tokens asimétricos, eventos con outbox, frontera de datos y preparación para producción |
| 2 | Hub y servidor de comunidad: entrar y ser miembro |
| 3 | Contrato, SDK, cargador, catálogo firmado, elección de pilares al inicializar, y Comunicación con una gema básica |
| 4 | Diseño de roles y gobernanza; después, Gobernanza con una gema básica y, al final, Organización con una gema muy básica |

El alcance funcional de cada pilar se define en su propia sesión. Al no haber
pilares de base, el catálogo y la descarga firmada entran en el MVP.

*(2026-12-30)* **Con ADR 0005:**

| Etapa | Cambio |
|---|---|
| 2 | Suma la prueba corta de JOSE en Rust |
| 3 | El reparto de mensajes del núcleo es Witral interno: `enviar`, buzón técnico, outbox e inbox generales, y mensajes entre gemas locales |
| 5 (nueva) | Claves, relaciones e invitación por enlace; Rupu con mensajes dirigidos; publicaciones (anuncios a otras comunidades) |

Witral interno es el mecanismo que necesita el criterio de éxito, que se
cumple al final de la etapa 4. **Si hay que recortar, el MVP puede terminar
en la etapa 4, sin la etapa 5.** Economía y el canal general siguen fuera.

*(2027-01-01)* **Dos precisiones:**

- **Las «organizaciones» que define Organización son sus grupos.** Con ADR
  0006, el pillar se llama `organization`, y sus grupos internos no se
  llaman *organizations* (`docs/nombres.md`). Donde la condición 2 dice «las
  organizaciones», se lee «los grupos».
- **La prueba corta de JOSE pasa a la etapa 1** (decisión D41 de
  `docs/roadmap.md`), antes de elegir EdDSA o RS256 para los tokens, para no
  terminar con dos pilas de JOSE. Deja de estar en la etapa 2 de la tabla de
  arriba.

## Alternativas consideradas

| Decisión | Alternativa | A favor | En contra | Por qué no |
|---|---|---|---|---|
| 1 | Solo nosotros, sin PR | El menor costo y riesgo; libertad total con el contrato | Ninguna apertura a contribuciones | Los pilares libres ganan con contribuciones revisadas, a un costo bajo |
| 1 | Ecosistema abierto | Apertura total | Costo muy alto, riesgo alto con código en el proceso, el contrato casi no puede cambiar | No cabe en una o dos personas, y con D2 el código ajeno correría en el proceso |
| 2 | Compilado en el servidor | Un artefacto, bajo costo | Publicar un pilar obliga a actualizar el servidor | Ata cada pilar al ciclo de release del servidor |
| 2 | Servicios separados | Aislamiento alto | Un servicio por pilar que operar; costo alto; difícil para quien instala | Quien instala opera su servidor (ADR 0003, S5): cada servicio más pesa |
| 2 | Compilar en el servidor de quien instala | Ningún artefacto que publicar | Toolchain en cada instalación; difícil y sin aislamiento | Traslada el build a quien instala |
| 2 | Servicio que compila cada combinación | Fácil para quien instala | Un artefacto por combinación; costo alto | Las combinaciones crecen sin límite |
| 2 | `.so` con ABI de Rust | Sin capa de serialización | Muy frágil entre versiones del compilador; la prueba aborta con dos copias de tokio | La prueba mínima lo descarta |
| 2 | WASM | Aislamiento alto, un artefacto por pilar | Costo alto; su ventaja es aislar código ajeno | No habrá código de terceros (decisión 1) |
| 3 | Gemas de un mismo pilar que comparten tablas o transacción | Menos mensajes; transacciones simples dentro del pilar | Las gemas se acoplan: no se puede desactivar ni borrar una sola | Una gema es un contexto: PER-2 rige igual dentro del pilar |
| 4 | Un pilar es un módulo | Pocos artefactos y versiones | No se elige solo lo necesario | La comunidad activa partes de un ámbito, no todo |
| 4 | Pilar como categoría, cada módulo se distribuye | Se elige al instalar | Un artefacto y un grupo de conexiones por módulo; muchas versiones | Multiplica artefactos, conexiones y combinaciones |
| 4 | Pilar y partes se instalan por separado | Se elige al instalar | Versiones en dos niveles | La misma elección que activar, con el doble de versiones |
| 5 | Desinstalar sin borrar los datos | Nada se pierde por error | Datos sin dueño y sin quien cumpla la exportación y el borrado de una persona | Desactivar ya conserva los datos; desinstalar es la salida explícita |
| 5 | Diseñar los roles antes de instalar pilares | Sin regla provisional | Retrasa la etapa 3 hasta la etapa 4 | Los roles son de la etapa 4; la regla provisional tiene su tensión |
| 6 | Pilares de base desactivables (idea original) | Una comunidad funciona al instalar, sin descargar nada | Un caso especial en el cargador y en la imagen; la descarga firmada no se ejercita | Tratar todos los pilares igual prueba el contrato y deja el núcleo mínimo |
| 7 | Solo valores | El contrato más simple | No expresa quién puede ni que algo requiera una decisión | Agregarlo después cuesta caro |
| 7 | Valores y sí o no | Cubre «solo la tesorera emite» | No expresa «expulsar requiere una votación» | Agregar la tercera respuesta después cuesta caro |
| 8 | Todo con la misma versión | Disciplina baja | Publicar un pilar obliga a tocar el servidor | Rompe el sentido de publicar pilares aparte |
| 8 | Versión mínima del servidor | Disciplina media | Detecta la incompatibilidad a medias | No detecta un contrato que dejó de soportarse |
| 9 | Desactivar en cascada automática | Un solo paso | Apaga sin avisar | La comunidad tiene que ver lo que se apaga |
| 9 | Bloquear la desactivación si hay dependientes | Nada se apaga sin querer | Obliga a desactivar una por una | La confirmación con la lista da el mismo control en un paso |
| 10 | Base por gema | Separación fuerte | Desinstalar borra varias bases; un grupo de conexiones por gema | Multiplica las conexiones |
| 10 | Una base, esquema por gema | Una sola base que operar; respaldo lógico posible | Separación media entre pilares; desinstalar borra varios esquemas | Un pilar desinstalado debe salir entero, en una operación |
| 10 | Cada pilar migra lo suyo | El pilar es autónomo | Repite bloqueos y manejo de fallos en cada pilar | El núcleo lo hace una vez para todas las gemas `del_pilar` |
| 10 | Herramienta de migración aparte | Separa migrar de arrancar | Rompe la instalación desde el panel | Instalar desde el panel es requisito |
| 11 | Solo eventos | Desacople máximo | Leer un dato actual exige copiarlo; pedir una acción queda forzado | Falta pedir y leer sin copiar |
| 11 | Eventos y consultas | La menor complejidad | No se puede pedir a otra gema que haga algo | Gobernanza tiene que poder ordenar una acción decidida |
| 12 | Aplicación que conoce cada gema | Coherencia e interacción ricas | Publicar un pilar obliga a actualizar el servidor | Ata los pilares al release del servidor |
| 12 | HTML generado por el pilar | Se publica sin tocar el servidor | Coherencia media, interacción limitada | Cada pilar inventa su interfaz |
| 12 | Paquete web por pilar | Interacción rica | Coherencia media; JavaScript ajeno en la interfaz | Cada pilar trae su JavaScript |
| 13 | Un solo repositorio para todo | Un cambio del contrato se hace en un PR | Los pilares privados no pueden vivir en un repositorio abierto; la frontera del contrato no se cruza | Una frontera que no se cruza no está probada (ADR 0003) |
| 13 | El hub firma los pilares | Una sola pieza que publica | Un hub comprometido ejecuta código en todas las comunidades | La firma va en la CI, y la llave pública, en la imagen |
| 14 | Verificar licencias dentro de los pilares, o apagarlos sin pago | Protege el ingreso | Un pilar instalado depende del hub y del pago para seguir | Contradice la soberanía: lo instalado sigue funcionando |
| 15 | No preparar nada hasta decidir la comunicación entre comunidades | Cero trabajo hoy | Cambiar identificadores y mensajes después es caro | Los cuatro puntos cuestan poco ahora |
| 15 | Construirla ya | Se resuelve de una vez | Agranda un MVP ya amplio | Tiene su propia sesión de análisis. *(2026-12-30)* Esa sesión es ADR 0005, que la mete en el MVP como etapa 5, recortable |
| 16 | MVP con dos pilares, Comunicación y Gobernanza | Más corto | Solo prueba a Gobernanza frente a una gema: no prueba el intercambio de eventos, consultas y órdenes entre dos pilares que no son Gobernanza | Interactuar entre tres pilares es la prueba que el contrato necesita antes de la 1.0. Una regla de Gobernanza que depende de las organizaciones obliga al contrato a ser flexible sin acoplar pilares. Organización va al final de la etapa 4, para no alejar el recorte de la etapa 3 |
| 16 | MVP sin Gobernanza (solo hasta la etapa 3) | Más corto | No demuestra que una gema gobierne a otra sin conocerla | Es el criterio de éxito; si hay que recortar, la etapa 3 ya es utilizable |

### Criterios

**Decisión 1. Quién publica**

| Criterio | Solo nosotros, sin PR | Nosotros, con PR en los libres (elegida) | Ecosistema abierto |
|---|---|---|---|
| Costo para 1 o 2 personas | Bajo | Bajo a medio | Muy alto |
| Riesgo de seguridad | Bajo | Bajo, depende de la revisión | Alto |
| Libertad para cambiar el contrato | Total | Alta | Casi nula |
| Apertura a contribuciones | Nula | Parcial | Total |

**Decisión 2. Forma técnica**

| Criterio | Compilado en el servidor | Servicios separados | Compilar en el servidor de quien instala | Servicio que compila cada combinación | `.so` con ABI de Rust | `.so` con ABI de C y mensajes (elegida) | WASM |
|---|---|---|---|---|---|---|---|
| Publicar un pilar sin actualizar el servidor | No | Sí | Sí | Sí | Muy frágil | Sí | Sí |
| Facilidad para quien instala | Alta | Baja | Baja | Alta | Alta | Alta | Alta |
| Artefactos por publicar | Uno | Uno por servicio | Ninguno | Uno por combinación | Uno por pilar y arquitectura | Uno por pilar y arquitectura | Uno por pilar |
| Aislamiento ante fallos | Ninguno | Alto | Ninguno | Ninguno | Ninguno | Parcial: contiene `panic!`, no errores de memoria | Alto |
| Costo de construirlo | Bajo | Alto | Medio | Alto | Medio | Medio a alto | Alto |

**Decisión 4. Pilar y gema**

| Criterio | Un pilar es un módulo | Pilar como categoría, cada módulo se distribuye | Pilar se instala, gema se activa (elegida) | Pilar y partes se instalan por separado |
|---|---|---|---|---|
| Elegir solo lo necesario | No | Al instalar | Al activar | Al instalar |
| Artefactos y grupos de conexiones | Uno por pilar | Uno por módulo | Uno por pilar | Uno por parte, más el pilar |
| Versiones que combinar | Pocas | Muchas | Pocas | Muchas, en dos niveles |

«Módulo» aparece aquí solo como nombre de las alternativas descartadas.

**Decisión 7. Costura con la gobernanza**

| Criterio | Solo valores | Valores y sí o no | Tres respuestas (elegida) |
|---|---|---|---|
| «El tope es 100» | Sí | Sí | Sí |
| «Solo la tesorera emite» | No | Sí | Sí |
| «Expulsar requiere una votación» | No | No | Sí |
| Costo de agregarlo después | Alto | Alto | Ninguno |

**Decisión 8. Versiones**

| Criterio | Todo con la misma versión | Versión mínima del servidor | Contrato versionado (elegida) |
|---|---|---|---|
| Publicar un pilar sin tocar el servidor | No | Sí | Sí |
| Detectar incompatibilidad antes de instalar | No aplica | A medias | Sí |
| Disciplina que exige | Baja | Media | Alta |

**Decisión 10. Datos**

| Criterio | Base por gema | Base por pilar, esquema por gema (elegida) | Una base, esquema por gema |
|---|---|---|---|
| Desinstalar un pilar | Borrar varias bases | Borrar una base | Borrar varios esquemas |
| Separación entre pilares | Fuerte | Fuerte | Media |
| Grupos de conexiones | Uno por gema | Uno por pilar | Uno por pilar |
| Respaldo coherente | Físico | Físico | Físico o lógico |

**Decisión 11. Comunicación entre gemas**

| Criterio | Solo eventos | Eventos y consultas | Eventos, consultas y órdenes (elegida) |
|---|---|---|---|
| Leer un dato actual sin copiarlo | No | Sí | Sí |
| Pedir a otra gema que haga algo | Forzado | No | Sí |
| Complejidad | Media | Baja | Media a alta |

**Decisión 12. Interfaz**

| Criterio | Aplicación que conoce cada gema | HTML generado por el pilar | Paquete web por pilar | Descripción declarativa (elegida) |
|---|---|---|---|---|
| Publicar un pilar sin actualizar el servidor | No | Sí | Sí | Sí, si los componentes existen |
| Coherencia visual | Alta | Media | Media | Alta |
| Interacción rica | Sí | Limitada | Sí | Solo la que dé el catálogo de componentes |

## Tensiones

**T1. Un error de memoria en un pilar tumba el servidor completo.** El pilar
corre en el proceso: la frontera contiene `panic!`, no una escritura en
memoria inválida. Se acepta porque solo nosotros publicamos (decisión 1) y el
`unsafe` se limita al cargador y al SDK (S1). Lo vigila el disparador de
caídas por memoria.

**T2. La separación entre pilares evita errores, no ataques.** Comparten
proceso: un pilar malicioso podría leer la memoria y las credenciales de los
demás. Se acepta porque no habrá pilares de terceros. No tiene disparador
propio: depende de la decisión 1, que es cerrada. Si se reabriera, obliga a
revisar la decisión 2 (WASM vuelve a contar).

**T3. Con tres repositorios, cada cambio del contrato 0.x obliga a actualizar
los pilares.** Se acepta a cambio de probar la frontera desde el primer día.
Lo vigila el disparador de rupturas del contrato.

**T4. El catálogo de componentes puede volverse un cuello de botella.** Una
gema que necesite un componente nuevo espera una versión del servidor. Se
acepta por la coherencia visual y porque los pilares no traen JavaScript. Lo
vigila en parte el disparador de componentes de una sola gema: si el catálogo
crece por casos únicos, la descripción declarativa no está alcanzando.

**T5. La primera instalación de pilares depende del hub y del registro.** Lo
instalado sigue sin ellos, pero una comunidad nueva no puede instalar nada
mientras fallen. Se acepta: es la misma dependencia que los logins nuevos en
ADR 0003. Lo vigila su disparador de disponibilidad del hub.

**T6. El respaldo físico y el permiso para crear bases limitan qué
PostgreSQL administrados sirven.** Se acepta por la separación entre pilares y
porque desinstalar borra una base. Lo vigila el disparador de comunidades que
no pueden instalar.

**T7. Una base por pilar frente a PER-1 y ADR 0002.** Varias gemas, que son
contextos, comparten una base, la forma que ADR 0002 descartó para `iam` y
`communities`. Se acepta por las conexiones y por el borrado de un pilar en
una operación. La propiedad sigue siendo de cada gema (PER-2), y
`per_2_migrations_reference_only_their_own_tables` detecta una clave foránea
a la tabla de otra gema donde corra. Lo vigilan los disparadores de la
decisión 10.

**T8. El MVP es amplio para una o dos personas.** Suma contrato, SDK,
cargador, catálogo firmado y tres pilares a lo que ya pedía ADR 0003. Si hay
que recortar, la etapa 3 ya es utilizable. Lo vigila el disparador de
apertura del hub de ADR 0003 (2027-12-24).

**T9. La regla provisional permite al dueño desinstalar Gobernanza y borrar
las leyes de la comunidad.** Se acepta hasta diseñar los roles, al iniciar la
etapa 4 (`docs/roadmap.md`, «Decisiones diferidas»).

**T10. La segunda condición del criterio de éxito frente a la decisión 7.**
Gobernanza no conoce gemas concretas, pero tiene que decidir según las
organizaciones de Organización. El contrato necesita una forma genérica de
referirse a ellas, sin que Gobernanza dependa de Organización. Es justo lo
que el criterio pone a prueba. Se diseña con los roles y la gobernanza
(`docs/roadmap.md`, «Decisiones diferidas»). Si no se logra sin acoplar los
pilares, se revisa la decisión 7.

## Consecuencias

- **Lo que se gana:**
  - Cada comunidad instala solo lo que usa, y se publica un pilar sin
    actualizar el servidor.
  - Gobernanza puede cambiar el comportamiento de cualquier gema sin que
    ninguna conozca a la otra, y sin suponer una forma de gobierno.
  - Un hub comprometido no puede ejecutar código en las comunidades: firma la
    CI y verifica el servidor.
  - Lo instalado sigue funcionando sin el hub, sin el registro y sin pago.
  - La frontera del contrato se cruza desde el primer pilar, en otro
    repositorio.
- **Lo que cuesta:**
  - Un contrato versionado, un SDK y un cargador con `unsafe`, con su
    serialización en cada llamada.
  - Tres repositorios, con un artefacto por pilar y arquitectura, firma en la
    CI, índice en el hub y registro en GHCR.
  - Actualizar o desinstalar un pilar exige reiniciar el servidor para sacar
    su código de memoria.
  - La imagen no puede ser un binario estático con musl.
  - El servidor necesita permiso para crear bases, y cada pilar, un grupo de
    conexiones con límite.
  - El catálogo de componentes se mantiene en el núcleo y se versiona con el
    contrato.
  - El catálogo de pilares y la descarga firmada entran en el MVP.
- **Lo que queda obligado:**
  - El `unsafe` vive solo en el cargador y en la frontera del SDK. Ningún
    `panic!` cruza la frontera.
  - Las restricciones de la decisión 3: mensajes serializables y versionados,
    nada de tablas ni transacciones ajenas, capacidades declaradas, y un
    contrato sin tipos de axum ni de sqlx.
  - Sin ciclos entre gemas ni entre pilares, comprobado por la CI antes de
    publicar.
  - Cada gema exporta sus datos en un formato documentado y borra o anonimiza
    los de una persona.
  - Migraciones que solo avanzan y dejan el esquema utilizable por la versión
    anterior.
  - **Cómo se verifica.** Hoy, ningún test de `tools/architecture` lo cubre,
    salvo `per_2_migrations_reference_only_their_own_tables` para las claves
    foráneas. Lo vigilarán tests nuevos: una propuesta a ai-harness, o tests
    fuera de `tools/architecture` para no romper la copia fiel, como en ADR
    0003, decisión 7. Lo que un test estático no ve (una transacción
    compartida, una lectura de tablas ajenas sin clave foránea) queda a cargo
    de `architecture-reviewer`. Está en `docs/roadmap.md`.

## Disparadores de reevaluación

| Señal | Dónde se observa | Umbral | Qué se revisa |
|---|---|---|---|
| Caídas por memoria de un pilar (S1, T1) | Incidentes reportados por las comunidades, con el pilar que falló | 2 caídas en producción en 6 meses por un error de memoria de un pilar | Decisión 2: `.so` en proceso frente a WASM o servicios separados |
| PostgreSQL sin permiso para crear bases (S2, T6) | Issues y fallos de instalación de las comunidades | 2 comunidades no pueden instalar porque su PostgreSQL no permite crear bases | Decisión 10: una base por pilar frente a un esquema por gema en una sola base |
| Conexiones de los pilares (S3) | `pg_stat_activity` por usuario de pilar en una instalación | Los pilares usan más del 80 % de las conexiones de una instalación | Decisión 10: el límite por pilar, o un grupo compartido |
| Componentes del catálogo de una sola gema (S4, T4) | El catálogo de componentes frente a los manifiestos: qué gemas usa cada componente | 3 componentes del catálogo sirven a una sola gema | Decisión 12: la descripción declarativa frente a interfaz propia de las gemas |
| Rupturas del contrato (S5, T3) | Historial de versiones del contrato y de los pilares | 3 rupturas del contrato en 3 meses, después de tener los tres pilares del MVP | Decisión 13: los repositorios separados |
