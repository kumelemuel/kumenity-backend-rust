# Visión de producto de Meseret

Qué es Meseret, para quién es y qué no es. Se escribió el 2026-12-28, se
amplió el 2026-12-30 con la comunicación entre villages y se actualizó el
2026-12-31 con los nombres de ADR 0006. La arquitectura sale de ADR 0003
([arquitectura federada](adr/0003-arquitectura-federada.md)), de ADR 0004
([pilares y gemas](adr/0004-pilares-y-gemas.md)), de ADR 0005
([comunicación entre comunidades](adr/0005-comunicacion-entre-comunidades.md))
y de ADR 0006 ([nombres](adr/0006-nombres.md)). El estado del trabajo está en
[`docs/roadmap.md`](roadmap.md). Una instantánea del código en `d6329bf`,
válida para el código pero no para el producto, está en
[`docs/project-overview.md`](project-overview.md).

Este documento no toma decisiones nuevas. Si choca con un ADR, manda el ADR.

**Nombres.** Cada pieza se llama por su nombre en inglés, el de
[`docs/nombres.md`](nombres.md), que es la fuente de verdad. «Comunidad»
nombra aquí solo al grupo de personas; lo que instala y opera ese grupo es su
`village`. Desde R4b, el código usa los nombres nuevos, salvo los de R5: el
repositorio, las imágenes y los textos que todavía dicen «Kumenity».

---

## 1. Propósito

**Que cada comunidad sea dueña de sus datos, de sus reglas y de su forma de
gobierno, sin quedar aislada de las demás.**

Cada comunidad instala y opera su propia `village`, y ahí viven su
membresía, su contenido y sus reglas. Lo que comparten todas es una cuenta:
una persona usa la misma `Account` para entrar a todas sus villages, y cada
village recibe solo los datos que esa persona consintió.

## 2. El problema

Las comunidades que se organizan en plataformas centralizadas dependen de un
operador ajeno. Ese operador guarda sus datos y decide sus reglas, y puede
cambiarlas o cerrar.

Las alternativas autoalojadas dan independencia, pero aíslan. Cada comunidad
queda sola, con identidades y herramientas sueltas: una cuenta por servidor y
nada que las conecte.

## 3. Para quién

Comunidades organizadas que quieren autogobierno y control de sus datos:

- colectivos;
- cooperativas;
- comunidades culturales o espirituales;
- organizaciones vecinales;
- comunidades de práctica.

**En el MVP, solo comunidades que instalan y operan su propia `village`.**
Operarla pide un dominio propio con TLS, un servidor SMTP para
`LocalSignIn`, una base y sus respaldos (supuesto S5 de ADR 0003). Que haya
comunidades dispuestas a hacerlo es una apuesta sin evidencia todavía
(supuesto S1). La vigila el disparador de instancias externas activas.

## 4. Principios

- **Soberanía.** Los datos, el contenido y las reglas de una comunidad viven
  en su `village`. La membresía vive en la village (`ochre`). El `oasis`
  guarda solo el vínculo de cada persona con sus villages (`footpath`), como
  una declaración de la village que no otorga nada fuera de ella (ADR 0006).
- **Autogobierno.** Cada comunidad define su forma de gobierno. El software
  no supone administradores, votaciones ni fundadores dentro de una
  village. Los dos roles que nombra ADR 0003 son de operación, no de
  gobierno: quien opera la village y el `Registrant`, la cuenta que inscribió
  la village en el directorio. El `VillageSteward` tiene un papel
  provisional (ver el glosario).
- **Lo mínimo necesario.** El `oasis` entrega a cada village solo los datos
  que la persona consintió (en el MVP, el email), y cada village expone solo
  lo que decide.
- **Una cuenta, sin dependencia total.** Una `Account` sirve para todas las
  villages. Si el `oasis` cae, una village sigue funcionando para sus
  miembros, con su `VillageSession` y con `LocalSignIn`, el login propio de
  la village, que está siempre disponible. Las membresías nuevas y los
  registros esperan a que el `oasis` vuelva: nadie crea una cuenta en una
  village sin pasar por el `oasis`.
- **Honestidad técnica.** El software no puede limitar a quien controla la
  máquina, y la documentación lo dice. Por ejemplo, `LocalSignIn` protege a
  una persona frente a otras, pero no frente a una village maliciosa, que
  puede abrir sesiones a voluntad en su propio servidor (ADR 0003, decisión
  5). Tampoco el `oasis` puede comprobar que una village borre los datos que
  recibió: solo registra que le notificó la baja.
- **Código abierto, con los `private pillars` como excepción declarada.** La
  monetización y las licencias siguen abiertas (sección 8), y el MVP no tiene
  ingresos (ADR 0003). Un pillar instalado nunca se apaga por falta de pago
  ni por una caída del `oasis` (ADR 0004, decisión 14).

## 5. Lo que Meseret no es

- Una red social de masas con un feed algorítmico.
- Un negocio de publicidad o de venta de datos.
- Una plataforma donde terceros publican pillars. Solo nosotros publicamos
  pillars, y los `open pillars` aceptan contribuciones por PR. Es una
  decisión cerrada (ADR 0004, decisión 1).
- Un servicio que aloja villages: no lo hace en el MVP. El alojamiento como
  servicio queda fuera del MVP, con su disparador en ADR 0003.

## 6. Modelo del producto

Dos productos, el `oasis` y la `village`, unidos por un protocolo
versionado, el `oasis-protocol`. Es el modelo M2 de ADR 0003, un hub con
satélites. Las decisiones, las alternativas descartadas y sus disparadores
están en [ADR 0003](adr/0003-arquitectura-federada.md).

### El `oasis`

Lo operamos nosotros. Es un sistema con varios servicios:

- **`bizmoune`: cuentas, login y consentimientos.** El único proveedor de
  identidad, un proveedor OpenID Connect construido sobre las cuentas de hoy.
  Usa solo el flujo de código de autorización con PKCE, firma los tokens con
  una clave asimétrica con `kid`, y cada token lleva como `Audience` la
  village para la que se emitió. Antes de abrirse a villages de terceros,
  aprueba la suite de conformidad de la OpenID Foundation (ADR 0003,
  decisión 1). Tiene su propia sesión, la `OasisSession`. Guarda los
  `Consent`: cuando una persona pide entrar a una village, el `oasis` le
  muestra qué datos recibe esa village y para qué, con un enlace a su
  política de privacidad. Con el consentimiento propaga a la village los
  cambios de contacto y las bajas, y le muestra a la persona a quién entregó
  sus datos (decisión 4).
- **`amenope`: el directorio de villages.** Cada village se registra con su
  dominio verificado, la URL de su política de privacidad, sus claves y su
  `DeliveryAddress`. El contexto `amenope` de hoy (antes `communities`,
  decisión 7) solo tiene el alta; la reestructuración le suma el resto.
- **`footpath`: las villages de cada persona.** La lista, las solicitudes de
  membresía y el estado de cada vínculo (solicitada, activa o terminada),
  que informa la village. Se coordina con `bizmoune` por eventos: retirar el
  consentimiento cierra el sendero, y si se contradicen, manda `bizmoune`
  (ADR 0006).
- **`quarry`: el catálogo de pillars.** El `SignedIndex` de los pillars que
  se pueden instalar, con los archivos en el `pillar-registry`. Es distinto
  del directorio (ADR 0004, decisión 13).
- **`agadir`: el puente.** Guarda y entrega los sobres cifrados entre
  villages, sin leerlos. Es un servicio aparte, con despliegue propio,
  aislado de `bizmoune` (ADR 0005).
- **`baobab`, en el futuro:** el canal común a todas las villages, en un
  servicio aislado (ADR 0005, D20).

El `oasis` trata cada village como un cliente que puede ser hostil. Sigue la
regla de aislamiento (ADR 0005, D10): nada que emita una village otorga
identidad, sesión ni permisos fuera de ella, y sus mensajes firmados y lo que
informa a `footpath` se aceptan solo como declaraciones atribuibles a ella.
Le entrega solo los datos consentidos. Es un punto de falla para las
membresías nuevas.

### La `village`

La instala y la opera cada comunidad. En el MVP, una instalación sirve a una
sola village (supuesto S4). Su `foundation`, la parte que siempre está
presente, tiene:

- **`gatehouse`: la entrada.** Comprueba quién eres y si eres miembro
  activo; no decide permisos. Tiene dos entradas:
  - **`OasisSignIn`**, el paso automático desde el `oasis`: con un clic, la
    village le pide al `oasis` que confirme la identidad, sin que ningún
    token viaje en la redirección. Su `OidcClient` acepta como `Issuer` solo
    al `oasis` (decisión 2) y rechaza un token cuya `Audience` no es la suya;
  - **`LocalSignIn`**, la entrada propia y permanente de la village: la
    village envía un código por email al dato de contacto que recibió con la
    membresía. Solo sirve a quien ya es miembro, y cada village puede
    desactivarla con su gobernanza.

  Después del login, la village crea su `VillageSession`, que no depende del
  `oasis` y sobrevive a su caída (decisión 5).
- **`ochre`: la membresía.** Con los `ContactDetails` recibidos con el
  consentimiento y el `LastKnownAccountStatus` de cada cuenta. Si el miembro
  deja la village o revoca el consentimiento, la village borra sus datos
  (decisión 4).
- **`crossroads`: los mensajes.** Recibe, autoriza, entrega y registra todo
  mensaje, interno o externo (ADR 0005).
- **`mosaic`**, la interfaz, y **`mason`**, el cargador de pillars (ADR
  0004).

Todo lo demás llega con los pillars.

### Pillars y gemstones

Lo que una comunidad hace en su village (conversar, gobernarse, organizarse,
administrar su economía o cuidar su bienestar) llega en **pillars**. Las
decisiones, las alternativas y sus disparadores están en
[ADR 0004](adr/0004-pilares-y-gemas.md).

- **Un pillar se instala; una gemstone se activa.** Un pillar agrupa las
  gemstones de un ámbito, y es lo que se descarga, se versiona y se instala.
  Una gemstone es una función que la village activa o desactiva dentro de un
  pillar instalado. Cada gemstone es exactamente un contexto delimitado
  (decisión 4).
- **Ningún pillar es obligatorio.** Al inicializar una village se ofrece
  elegir qué pillars instalar, y la elección se puede omitir. La village
  funciona solo con `foundation`. `communication`, `governance` y
  `organization` son pillars como los demás (decisión 6).
- **`deactivate` conserva los datos; `uninstall` los borra.** Antes de
  borrar, la gemstone se desactiva, se ofrece una exportación y un aviso
  exacto. No se borra lo que otra gemstone instalada necesita (decisiones 5
  y 9).
- **Cada village gobierna sus pillars a su manera.** Una gemstone pregunta a
  `foundation` si una `GovernableAction` está permitida, denegada o es
  `DecisionRequired`, y declara sus `GovernablePolicy` con un valor por
  defecto. `governance` las cambia sin conocer las gemstones, y sin ella
  rigen los valores por defecto. Si el valor por defecto es
  `DecisionRequired`, la política nombra a un `DecisionMaker` entre los
  miembros. El `pillar-contract` no supone administradores, votaciones ni
  fundadores (decisión 7, y ADR 0005, D13).
- **Las gemstones no se conocen por dentro.** Se comunican con
  `EventMessage`, `LocalQuery` y `CommandMessage`, nunca leyendo los datos de
  otra, y todos pasan por `crossroads` (decisiones 3 y 11, y ADR 0005, D1).
- **Los datos son de la village.** Cada gemstone guarda los suyos en la
  village, los exporta en un formato documentado y borra o anonimiza los de
  una persona que lo pida (decisión 10).
- **Una sola interfaz.** Cada gemstone describe lo que ofrece y `mosaic` lo
  dibuja con el `component-catalog`. Los pillars no traen su propia interfaz
  (decisión 12).
- **Solo nosotros publicamos pillars**, firmados en la CI. `mason` verifica
  la firma antes de cargar uno, y lo instalado sigue funcionando si el
  `oasis` cae (decisiones 1 y 13).
- **Mientras no se diseñen los roles,** solo el `VillageSteward` instala
  pillars y activa gemstones (decisión 5).

**Criterio de éxito del MVP:** tres pillars, `communication`, `governance` y
`organization`, interactúan sin que ninguno conozca a los otros (decisión
16). `governance` cambia cómo se comporta `communication`: por ejemplo,
retirar una publicación es `DecisionRequired`, la village vota, y la acción
se ejecuta o se descarta. Y `governance` decide cómo se comporta
`communication` según los grupos que define `organization`: por ejemplo, en
un canal solo publican los miembros de un equipo.

### Comunicación entre villages

Las decisiones, las alternativas y sus disparadores están en
[ADR 0005](adr/0005-comunicacion-entre-comunidades.md).

- **Por qué es vital.** Una village soberana no debería quedar aislada. Las
  gemstones de cualquier pillar tienen que poder hablar con otras villages
  que tengan la misma característica, también para usos que todavía no se
  imaginan.
- **Dos ejemplos guía, casi opuestos.** Un **acuerdo comercial**
  (`trade-agreements`) es uno a uno, tiene estado y es confidencial. Un
  `Announcement` va de una village a todas sus suscritas. El mecanismo sirve
  para los dos con solo dos primitivas: el `DirectedMessage` y la
  `Publication`.
- **`crossroads` y `agadir`.** En cada village, `crossroads` recibe,
  autoriza, entrega y registra todo mensaje, de dentro o de fuera: es el
  cruce de los caminos de adentro y de afuera. Entre villages, todo pasa por
  `agadir`, el granero del `oasis`: guarda los sobres hasta que la village
  los recoge, así que sirve a una village doméstica que se apaga o está
  detrás de un router.
- **Qué ve el `oasis` y qué no.** `agadir` no lee el contenido: va cifrado
  entre villages. Sí ve quién habla con quién, cuándo y cuánto, y los
  bloqueos, y la política de privacidad del `oasis` lo declara. El cifrado es
  entre villages, no entre personas: quien opera una village puede leer lo
  que recibe. Por este canal no viajan datos de contacto.
- **Quién decide con quién se habla.** Cada village, con su gobernanza:
  aprueba sus `Relationship`, habilita qué `message-contract` expone a cada
  una y puede bloquear sin avisar. Nada interno sale si una gemstone no lo
  declara. Un mensaje de otra village solo es una declaración firmada por
  ella, nunca una identidad ni un permiso.
- **Lo que queda para el futuro.** `baobab` (el canal común), los
  intercambios económicos, los mensajes entre personas, ActivityPub para lo
  público y la `DirectDelivery` entre villages, cada uno con su disparador.

## 7. Horizonte

Este documento dice hacia dónde va Meseret, no en qué orden ni cuándo. Lo
hecho, lo pendiente en orden y las decisiones técnicas abiertas están en
[`docs/roadmap.md`](roadmap.md), que se actualiza con cada PR de
funcionalidad o de infraestructura.

## 8. Decisiones de producto abiertas

- ~~**El nombre del hub.**~~ *(2026-12-31)* **Cerrado por ADR 0006:** es el
  `oasis`, y el producto se llama Meseret.
- **La revisión formal de marcas y de dominio de Meseret.** La hace el
  usuario (ADR 0006).
- **El prefijo de los paquetes npm de los frontends.** En npm ya existe un
  paquete `meseret` (ADR 0006).
- **La comunicación entre villages.** Decidida en ADR 0005: entra al MVP
  como su etapa 5, que se puede recortar. `economy` y `baobab` quedan fuera
  del MVP, con sus disparadores en ADR 0005. La primera gemstone después del
  MVP es `trade-agreements`, sin movimiento de valor.
- **El alcance funcional de cada pillar.** Se define en una sesión propia
  por pillar (ADR 0004, decisión 16): el de `communication`, antes de
  construir su gemstone; el de `governance`, después de diseñar los roles;
  el de `organization`, muy básico, después de `governance`.
- **Los roles, los permisos y las formas de gobierno** dentro de una
  village, y los poderes iniciales del `VillageSteward`. Se diseñan al
  iniciar la etapa 4 del MVP, antes de construir `governance`.
- **La monetización.** El MVP no tiene ingresos. ADR 0003 ve la
  monetización de M2 como indirecta y fuera del MVP (modo alojado). ADR 0004
  deja preparada la venta de pillars sin construirla: el `SignedIndex` tiene
  un campo de acceso (`open` o `authorization_required`) y la descarga pasa
  por `download-authorization`, que hoy siempre permite (decisión 14).
- **Las licencias.** Incluye cómo se declaran los `private pillars` como
  excepción al código abierto. Las de los tres repositorios y las
  condiciones de contribución se eligen juntas, con asesoría legal, antes
  del primer PR externo (ADR 0004, decisión 14).

Las decisiones técnicas abiertas (por ejemplo, cómo se verifica el
dominio) están en «Decisiones abiertas» de
[`docs/roadmap.md`](roadmap.md).

## 9. Glosario del lenguaje ubicuo

Explica los términos del dominio. La lista completa de nombres, con los
componentes y los identificadores, está en [`docs/nombres.md`](nombres.md).
«Equivalente funcional» es lo que la pieza hace o cómo se llamaba antes.
«En el código» es la forma que tiene o tendrá en el código; mientras no se
haga su renombre, el código usa el nombre anterior, que va entre paréntesis.

| Término | Significado | Equivalente funcional | En el código |
|---|---|---|---|
| `Account` | La cuenta de una persona en el `oasis`: username, email, contraseña y estado, con los estados `Registered` (espera el código de verificación) y `Active`. Una sola para todas las villages. Todavía no hay suspensión ni baja | Cuenta | `Account`, en `bizmoune` |
| `activate` / `deactivate` | Encender o apagar una gemstone de un pillar instalado. Son operaciones de la gemstone, no del pillar. Desactivar conserva los datos. «Desactivar un pillar» apaga todas sus gemstones. Si otras dependen de ella, `pillar-management` muestra todo lo que se apagará y pide confirmación (ADR 0004, decisiones 5 y 9) | Activar / desactivar | `activate` / `deactivate` |
| `agadir` | El puente del `oasis` por el que pasan todos los sobres entre villages. Acepta, guarda hasta 30 días, entrega, borra con el acuse y caduca, sin leer el contenido. Tiene binario, contenedor, base y subdominio (`envelopes`) propios, y está aislado de `bizmoune` (ADR 0005, D4 a D6) | Rupu, el puente cifrado | `agadir`, en `apps/agadir` (hoy no hay código) |
| `amenope` | El directorio de villages del `oasis`: cada `VillageEntry`, con su dominio verificado, la URL de su política de privacidad, el registro de su `OidcClient` (con `private_key_jwt`), sus claves públicas y su `DeliveryAddress` (ADR 0005, D4 y D9). No es `quarry`, que lista pillars | Directorio de comunidades; `directory` | `amenope-*` |
| `Announcement` | Un mensaje de una village a todas sus suscritas. Viaja como `Publication` | Anuncio | `Announcement` |
| `Audience` | Destinatario de un token, en el claim `aud`: el `client_id` de la village para la que se emitió. Un token emitido para una village no sirve en otra. ~~El token de hoy (HS256) no la lleva~~ *(2027-01-01)* El token de hoy (RS256, D47 de `docs/roadmap.md`) la lleva, con la URL del `oasis` mientras las villages no sean clientes OIDC | Audiencia | `Audience` |
| `baobab` | El servicio aislado del `oasis` que alojará el canal común a todas las villages, separado de `agadir` y de `bizmoune`. Lee el contenido porque participa. Fuera del MVP (ADR 0005, D20) | Canal general | Sin código; su binario no se llama solo `baobab` |
| `bizmoune` | El contexto del `oasis` con las cuentas, la verificación, el login, la `OasisSession`, los tokens y los `Consent`. Será el único proveedor OIDC | Identidad; `iam` | `bizmoune-*` |
| `Block` | Corte unilateral de una `Relationship`, con efecto inmediato y sin aviso. `agadir` acepta y descarta en silencio, y el emisor recibe «no entregable» al caducar, como con cualquier mensaje caducado. La gobernanza lo ratifica o lo revierte después (ADR 0005, D12 y D13) | Bloqueo | `Block` |
| `CapabilityUnavailable` | Lo que responde `crossroads` cuando la gemstone destinataria está inactiva o el contrato no está soportado (ADR 0005, D16) | Capacidad no disponible | `CapabilityUnavailable` |
| `CommandMessage` | Mensaje con el que una gemstone pide a otra una acción. Viaja como `DirectedMessage`, y el resultado vuelve como respuesta correlacionada; si el hecho interesa a otras gemstones, la que ejecutó publica además su `EventMessage`. Es asíncrono porque la acción puede ser `DecisionRequired` y tardar días (ADR 0004, decisión 11; ADR 0005, D1). No es un comando de CQRS | Orden | `CommandMessage` |
| `CompatibilityMatrix` | Qué versiones de pillars sirven con qué versiones del `pillar-contract`. Se calcula de los `pillar-manifest`; nadie la mantiene a mano (ADR 0004, decisión 8) | Matriz de compatibilidad | `CompatibilityMatrix` |
| `component-catalog` | Los componentes de interfaz con significado (`conversation`, `vote`, `list`, `detail`, `form`) con que `mosaic` dibuja lo que describe cada gemstone. Se versiona con el `pillar-contract` (ADR 0004, decisión 12) | Catálogo de componentes | `component-catalog` |
| `Consent` | Autorización que da una persona en el `oasis`, al pedir entrar a una village, para que esa village reciba sus `ContactDetails`. Nombra la village, los datos y su finalidad, con un enlace a la política de privacidad. Lo guarda `bizmoune`. Si la persona lo retira, la village borra sus datos y `footpath` cierra el sendero | Consentimiento | `Consent`, en `bizmoune` |
| `ContactDetails` | Los datos que una village recibe del `oasis` con el `Consent`. En el MVP, solo el email. La village los usa para `LocalSignIn` | Datos de contacto | `ContactDetails`, en `ochre` |
| `Correspondence` | Serie de `DirectedMessage` entre dos villages dentro de la cual se garantiza el orden, con un número de secuencia que revela huecos. Fuera de una correspondencia no hay orden garantizado (ADR 0005, D16) | Conversación | `Correspondence` (`conversation` es un componente de interfaz) |
| `CounterpartyWithdrawn` | Lo que ve una village cuando la otra parte de un `ExternalCommitment` desinstaló la gemstone: avisó, ofreció exportar y borró. El compromiso no se extingue: cada parte conserva su copia firmada (ADR 0005, D14) | Contraparte retirada | `CounterpartyWithdrawn` |
| `crossroads` | Contexto de `foundation`, con su propia base. Recibe todo mensaje interno o externo, consulta el permiso, decide el destino, lo entrega y lo registra, sin interpretar su contenido. Tiene el `CrossroadsOutbox`, el `CrossroadsInbox`, las `Relationship`, el cifrado, los reintentos y la `Quarantine` (ADR 0005, D2) | Witral; reparto de mensajes del núcleo | `crossroads` (hoy no hay código) |
| `CrossroadsInbox` | Bandeja de `crossroads` donde se guarda todo mensaje recibido, local o externo, antes de entregarlo a la gemstone. Cuando `crossroads` lo guarda, envía el acuse a `agadir`. La entrega a la gemstone marca el `id` como procesado en su esquema (ADR 0005, D3 y D16) | Inbox general | `CrossroadsInbox` |
| `CrossroadsOutbox` | Bandeja de `crossroads`, en su propia base, donde pasa todo mensaje saliente desde los `GemstoneOutbox`, de forma idempotente por `id`, hacia un destino local o hacia `agadir`. No es el `OasisOutbox` (ADR 0005, D3) | Outbox general | `CrossroadsOutbox` |
| `DecisionMaker` | Miembro de la village al que nombra una `GovernablePolicy` cuyo valor por defecto es `DecisionRequired`. Decide mientras no haya `governance`. Quién lo designa se decide con el diseño de roles (ADR 0005, D13) | Encargado de decidir | `DecisionMaker` |
| `DecisionRequired` | Tercera respuesta posible de `foundation` a una `GovernableAction`, además de permitido y denegado. La acción espera a que la village decida, según su forma de gobierno, y después se ejecuta o se descarta. Sin `governance` decide el `DecisionMaker` que nombra la política (ADR 0004, decisión 7; ADR 0005, D13) | «Requiere una decisión» | `DecisionRequired` |
| `DeclaredCapabilities` | Las capacidades que una gemstone declara usar. Son informativas: se muestran al instalar y no se imponen en ejecución (ADR 0004, decisión 3) | Capacidades de una gema | `DeclaredCapabilities` |
| `DeliveryAddress` | Dato de `amenope` que dice por dónde se entregan los sobres de una village. En el MVP solo admite `agadir`, y deja preparada la `DirectDelivery` sin cambiar el protocolo (ADR 0005, D4) | Dirección de entrega | `DeliveryAddress` |
| `DirectDelivery` | Entrega de sobres entre villages sin pasar por `agadir`. Fuera del MVP, con su disparador (ADR 0005, D4) | Entrega directa | `DirectDelivery` |
| `DirectedMessage` | Primitiva de `crossroads`: un mensaje de uno a uno, asíncrono, con respuesta correlacionada. Un `CommandMessage` viaja así, y un proceso con estado, como un acuerdo, se compone con mensajes dirigidos (ADR 0005, D1). No es un chat privado | Mensaje dirigido | `DirectedMessage` |
| `download-authorization` | Decide si se puede descargar un pillar. Hoy siempre permite (ADR 0004, decisión 14). No son los permisos de la village | Punto de autorización | `download-authorization` |
| `Envelope` | Unidad que entrega `crossroads` sin interpretar su contenido: firmado con JWS y cifrado con JWE. `agadir` ve el id, el emisor, el destinatario y la caducidad; el contrato, el tipo, la correlación, la secuencia, el cuerpo y la firma van cifrados (ADR 0005, D1, D7 y D8) | Sobre | `Envelope` |
| `EventMessage` | Mensaje con el que una gemstone informa un hecho a las demás. Viaja como `Publication` por `crossroads` (`GemstoneOutbox` y `CrossroadsOutbox`), y quien lo recibe reconoce los repetidos (ADR 0004, decisión 11; ADR 0005, D1). No es un `DomainEvent` | Evento | `EventMessage` |
| `ExternalCommitment` | Un compromiso vigente de una gemstone con otra village, como un acuerdo. `foundation` pregunta a cada gemstone cuáles tiene antes de desinstalar (ADR 0005, D14) | Compromiso externo | `ExternalCommitment` |
| `ExternalContract` | Un `message-contract` que una gemstone declara externo, con su versión, sus campos con datos personales y su nivel mínimo de `Relationship`. Solo eso sale de la village (ADR 0005, D2 y D17) | Contrato externo | `ExternalContract` |
| `footpath` | Contexto del `oasis` con las villages de cada persona: la lista, las solicitudes de membresía y el estado de cada vínculo (solicitada, activa o terminada), que informa la village. La village sigue siendo la autoridad: lo que informa es una declaración suya. Se coordina con `bizmoune` por eventos, y si se contradicen, manda `bizmoune` (ADR 0006) | Las villages de una persona | `footpath` (hoy no hay código) |
| `foundation` | Parte de la `village` que siempre está presente: `gatehouse`, `ochre`, `crossroads`, `mosaic` y `mason`. No se desactiva (ADR 0004). No es Meseret, que nombra el producto entero | Núcleo | Base `foundation`, con un esquema por contexto |
| `gatehouse` | Contexto de `foundation` con la entrada a la village: el `OidcClient`, sus dos entradas (`OasisSignIn` y `LocalSignIn`) y la `VillageSession`. Comprueba quién eres y si eres miembro activo; **no decide permisos**. No es el crate de Rust del mismo nombre, dedicado a autorización | Acceso; `access` | `gatehouse` (hoy no hay código) |
| `GemstoneOutbox` | Tabla de `foundation` en el esquema de cada gemstone donde `send` anota el mensaje, dentro de la transacción de la gemstone. La crea y la migra `foundation`, y la lee y la vacía `crossroads`; la gemstone no la conoce. No es el `CrossroadsOutbox` (ADR 0005, D3) | Buzón técnico | `GemstoneOutbox` |
| `gemstone` | Unidad de activación dentro de un pillar. Es exactamente un contexto delimitado, con su crate y su esquema. No equivale a una *gem* de Ruby: lo que se distribuye es el pillar. Se nombra con un sustantivo en plural, en minúsculas y con guiones (ADR 0004, decisión 4) | Gema | Un esquema por gemstone, como `trade_agreements` |
| `GovernableAction` | Acción de una gemstone que, antes de ejecutarse, pide autorización a `foundation`. La respuesta es permitido, denegado o `DecisionRequired`. Por ejemplo, retirar una publicación (ADR 0004, decisión 7) | Acción gobernable | `GovernableAction` |
| `GovernablePolicy` | Valor de configuración que una gemstone declara con un valor por defecto, como «el tope es 100». Sin `governance` rige el valor por defecto. Si es `DecisionRequired`, la política nombra también a un `DecisionMaker` (ADR 0004, decisión 7; ADR 0005, D13) | Política gobernable | `GovernablePolicy` |
| `HostedChannel` / `ChannelHost` | Un canal es un `message-contract` con anfitrión: las villages le envían `DirectedMessage`, y el anfitrión los ordena, los modera y los publica a las suscritas. Lee el contenido porque participa. El del canal común es `baobab` (ADR 0005, D20) | Canal / anfitrión | `HostedChannel` / `ChannelHost` |
| `install` / `uninstall` | Operaciones del pillar. Instalar es descargarlo del `pillar-registry`, verificarlo, crear su base y migrar sus gemstones; se ofrece al inicializar la village y después desde `pillar-management`. Desinstalar borra permanentemente los datos de todas sus gemstones, con aviso y después de ofrecer una exportación; está bloqueado mientras otra gemstone instalada dependa de él, y el código sale de memoria al reiniciar (ADR 0004, decisiones 2, 5 y 6) | Instalar / desinstalar | `install` / `uninstall` |
| `Issuer` | Quien emite y firma un token, en el claim `iss`. La village solo acepta al `oasis`, y no se configura otro | Emisor | `Issuer` |
| `LastKnownAccountStatus` | El estado de una cuenta que la village guardó en el último login o en la última propagación del `oasis`. Una suspensión reciente puede no llegar durante una caída del `oasis` (riesgo aceptado en ADR 0003). Una cuenta suspendida en su último estado conocido no entra por `LocalSignIn` (ADR 0003, decisión 5; D37 del roadmap) | Último estado conocido | `LastKnownAccountStatus`, en `ochre` |
| `LocalCopy` | Dato de otra gemstone que una gemstone guarda para no consultarlo cada vez, alimentado por eventos. Siempre se puede reconstruir consultando a su dueño, por ejemplo al activar una gemstone tarde o al reactivarla (ADR 0004, decisión 11) | Copia local | `LocalCopy` |
| `LocalQuery` | Mensaje con el que una gemstone lee datos de otra sin efectos. Es síncrono, pasa por `crossroads` sin `GemstoneOutbox` ni `CrossroadsOutbox`, y solo existe dentro de una village (ADR 0004, decisión 11; ADR 0005, D1). No es una query de CQRS | Consulta | `LocalQuery` |
| `LocalSignIn` | La entrada propia y permanente de la village, en `gatehouse`: la village envía un código por email a los `ContactDetails` del miembro. El código se guarda con HMAC-SHA256 y una clave propia de la village, vence y admite un número limitado de intentos. Solo para quien ya es miembro, y cada village puede desactivarla con su gobernanza (ADR 0003, decisión 5, y ADR 0006) | Acceso de emergencia | `LocalSignIn` |
| `mason` | Verifica la firma de un pillar, lo carga, ejecuta sus migraciones y maneja su ciclo de vida. Rechaza un pillar incompatible y arranca sin él (ADR 0004, decisiones 2, 8 y 13) | Cargador | `mason` |
| `Membership` / `Member` | La relación entre una `Account` y una village, y la cuenta que la tiene. Vive en `ochre`, con los `ContactDetails` y el `LastKnownAccountStatus`. La village identifica al miembro por el `sub` del `oasis`, distinto en cada village (ADR 0005) | Membresía / miembro | `Membership` / `Member`, en `ochre` |
| Meseret | El nombre del producto entero: el `oasis`, las villages y los pillars. No es `foundation` (ver la sección 10) | kumenity | `meseret` (hoy el repositorio es `kumenity-backend-rust`) |
| `message-contract` | Conjunto versionado de mensajes que define una gemstone, por ejemplo `trade-agreements/1`. Un mensaje se dirige a un contrato, no a la implementación de una gemstone. Es interno por defecto, y solo sale de la village como `ExternalContract`. No es el `pillar-contract` (ADR 0005, D1, D2 y D17) | Contrato de comunicación | `message-contract` |
| `MessageOrigin` | El origen que lleva todo mensaje recibido. Lo externo entra a la gemstone por una entrada distinta de la interna (ADR 0005, D2) | Origen | `MessageOrigin` |
| `mosaic` | La interfaz de la village: dibuja con un aspecto común lo que describe cada gemstone, con el `component-catalog` (ADR 0004, decisión 12) | Interfaz del núcleo | `mosaic` |
| `oasis` | El servicio central que operamos nosotros: `bizmoune`, `amenope`, `footpath`, `quarry` y `agadir`, y en el futuro `baobab`. Es un sistema con varios servicios: `agadir` corre aislado de `bizmoune`. No guarda la membresía; guarda el vínculo de cada persona con sus villages en `footpath` | Hub | `apps/oasis`, paquete `oasis` |
| `oasis-protocol` | Contrato entre el `oasis` y las villages: OIDC, el registro en `amenope`, la propagación de los cambios de contacto y de las bajas, y, con ADR 0005, los sobres, las claves, las relaciones y las versiones. Versionado desde el inicio y compatible hacia atrás. Es distinto del `pillar-contract`, y los dos se versionan por separado: los pillars no hablan con el `oasis` (ADR 0004, decisión 8) | Protocolo (hub y servidor de comunidad) | `oasis-protocol` (dónde vive sigue abierto) |
| `OasisOutbox` | El outbox de eventos de los contextos del `oasis` (ADR 0003, decisión 8). No es el `CrossroadsOutbox` | Outbox de eventos del hub | `OasisOutbox` |
| `OasisSession` | La sesión propia del `oasis`, en `bizmoune`. La necesitan el login del `oasis` y el paso automático a la village. Su modelo sigue abierto | Sesión de SSO del hub | `OasisSession` |
| `OasisSignIn` | La entrada a la village desde el `oasis`, en `gatehouse`: con un clic, la village le pide al `oasis` que confirme la identidad. Es el flujo de código de autorización con PKCE de ADR 0003 (decisión 1): si hay una `OasisSession` abierta, el `oasis` responde sin pedir credenciales (autenticación silenciosa), y en la redirección viaja el código, no un token (ADR 0006; D35 del roadmap) | Paso automático desde el hub | `OasisSignIn` |
| `ochre` | Contexto de `foundation` con la membresía: `Membership`, `ContactDetails` y `LastKnownAccountStatus`. Si el miembro deja la village o retira el consentimiento, la village borra sus datos. Se escribe *ochre*, no *ocher* | Membresía; `membership` | `ochre` (hoy no hay código) |
| `OidcClient` | El cliente OIDC de la village, en `gatehouse`. Acepta como `Issuer` solo al `oasis`, rechaza un token cuya `Audience` no es la suya y se autentica con `private_key_jwt` | Cliente OIDC | `OidcClient` |
| `open pillars` / `private pillars` | Los pillars gratuitos, que aceptan contribuciones por PR, y los de pago, que solo crea el dueño del proyecto. Viven en `meseret-open-pillars` y `meseret-private-pillars` (ADR 0004, decisiones 1 y 13) | Pilares libres / pilares privados | `meseret-open-pillars` / `meseret-private-pillars` |
| `pillar` | Unidad de distribución, versión e instalación. Agrupa gemstones de un mismo ámbito: `communication`, `economy`, `wellbeing`, `organization`, `governance`. Es una biblioteca nativa que `mason` carga y que solo publicamos nosotros. Ninguno es obligatorio: no hay «pilares de base» (ADR 0004) | Pilar | Base `pillar_<nombre>`, como `pillar_economy` |
| `pillar_database` / `own_database` | Las dos formas de almacenamiento de una gemstone. `pillar_database`, la que rige por defecto, es un esquema de PostgreSQL dentro de la base de su pillar, que la plataforma crea, migra, respalda y borra. `own_database` usa otro motor, embebido o externo, lo gestiona la gemstone y exige su propio ADR; la village lo rechaza hasta que exista la primera gemstone que lo use (ADR 0004, decisión 10) | Almacenamiento `del_pilar` / `propio` | `pillar_database` / `own_database` |
| `pillar-contract` | Lo que `foundation` ofrece y exige a los pillars, incluidas las operaciones con que una gemstone usa `crossroads` (`send`, sus `ExternalContract` y sus `ExternalCommitment`): la frontera de ABI de C, los mensajes, la autorización, la configuración y el `component-catalog`. Tiene su propia versión, distinta de la del `oasis-protocol`, y es 0.x hasta que los tres pillars del MVP cumplan el criterio de éxito. No es un `message-contract` (ADR 0004, decisión 8) | Contrato de pilar | `pillar-contract` |
| `pillar-management` | La pantalla de la village para instalar, activar y actualizar pillars | Panel | `pillar-management` |
| `pillar-manifest` | Lo que declara un pillar sobre sí mismo: sus gemstones, la versión del `pillar-contract` que necesita, las dependencias entre gemstones, las `DeclaredCapabilities`, el almacenamiento de cada gemstone y sus `GovernablePolicy`. De los manifiestos se calcula la `CompatibilityMatrix` (ADR 0004, decisión 8) | Manifiesto | `pillar-manifest` |
| `pillar-registry` | Donde viven los archivos de los pillars (GHCR). El `SignedIndex` apunta a ellos. No elimina versiones publicadas. No es el registro de una village en `amenope` (ADR 0004, decisión 13) | Registro de pilares | `pillar-registry` |
| `pillar-sdk` | Biblioteca con la que se escribe un pillar para hablar con `foundation`: implementa su lado de la frontera, la serialización de los mensajes y `send`, que anota el mensaje en el `GemstoneOutbox` dentro de la transacción de la gemstone, con su propio tipo de transacción. Vive en el repositorio principal (ADR 0004, decisión 13) | SDK del contrato | `pillar-sdk` |
| `Publication` | Primitiva de `crossroads`: un mensaje de uno a N suscriptores. Un `EventMessage` viaja así, y un `Announcement` a otras villages también: se sube una sola vez y `agadir` lo reparte, entregando a cada suscriptor solo su entrada (ADR 0005, D1 y D6). No es el contenido de `communication` | Publicación | `Publication` |
| `Quarantine` | Estado de un mensaje que falla repetidamente al entregarse. `crossroads` lo aparta y lo muestra en `pillar-management` (ADR 0005, D16) | Cuarentena | `Quarantine` |
| `quarry` | El catálogo de pillars del `oasis`: lista los que se pueden instalar, con el `SignedIndex`. No guarda los archivos, que están en el `pillar-registry`. No es `amenope`, que lista villages (ADR 0004, decisión 13) | Catálogo de pilares | `quarry` |
| `Registrant` | La cuenta que inscribió la village en `amenope`. No es el `VillageSteward` | Dueño de la entrada del directorio | `Registrant`, `RegistrantId` |
| `Relationship` | Vínculo entre dos villages. Es uno solo, y dentro cada parte habilita `message-contract`. Cada lado guarda su estado: `Requested`, `Active`, `Suspended` o `Ended`. Un desconocido solo puede enviar una `RelationshipRequest`. Es `Unverified` si se llegó por el directorio sin comprobar la huella de la clave (sirve para anuncios y primer contacto; un `oasis` comprometido podría suplantar a la otra parte), y `Verified` si la huella se comprobó por una `RelationshipInvitation` o por un código comparado por otro medio; lo delicado la exige, y si una clave se pierde, vuelve a `Unverified` (ADR 0005, D9 y D12) | Relación | `Relationship` |
| `RelationshipInvitation` | Enlace o QR con la huella de la clave de una village, que lleva a una `Relationship` `Verified`. Es la forma de verificar que entra en el MVP (ADR 0005, D9) | Invitación | `RelationshipInvitation` |
| `send` | La operación del `pillar-sdk` con que una gemstone envía un mensaje: lo anota en su `GemstoneOutbox`, dentro de su transacción (ADR 0005, D3) | `enviar` | `send` |
| `SignedIndex` | Lista que publica `quarry` con cada pillar: nombre, versión, contrato que necesita, dependencias, acceso (`open` o `authorization_required`) y huella de cada archivo. Firma la CI, nunca el `oasis`, y `mason` verifica firma y huella antes de cargar (ADR 0004, decisión 13) | Índice firmado | `SignedIndex` |
| `village` | El producto que instala y opera cada comunidad: su `foundation`, siempre presente, y los pillars que instala. En el MVP, una instalación sirve a una sola village. En el código y la documentación técnica, la comunidad es la `Village`; «comunidad» queda para los textos al público | Servidor de comunidad; comunidad | `apps/village` (hoy no hay código); `Village` |
| `VillageEntry` | La entrada de una village en `amenope`: slug único, nombre, visibilidad y `Registrant`, más los datos del directorio. Reemplaza al agregado `Community` | Entrada del directorio; `Community` | `VillageEntry` |
| `VillageSession` | La sesión que crea la village después del login, en `gatehouse`. No depende del `oasis`, sobrevive a su caída y solo vale en esa village | Sesión local | `VillageSession` |
| `VillageSteward` | La cuenta que cuida la village en nombre de los demás. Normalmente es la que la inicializó, y el cargo puede pasar a otra persona. No es necesariamente el `Registrant`. **Papel provisional:** hasta que se diseñen los roles, es el único que instala pillars y activa gemstones. No es un rol de gobierno. Que el cargo sea transferible es un cambio de diseño respecto de ADR 0004, que lo ataba a la cuenta que inicializó la village (ADR 0004, decisión 5, con su nota; D38 del roadmap) | Dueño de la comunidad | `VillageSteward` |

**Términos retirados.** No se usan en código ni en documentos nuevos; solo
quedan en la historia de los ADR, en las tablas de equivalencias y donde se
describe código que todavía no se renombra.

| Término | Motivo | Reemplazo |
|---|---|---|
| «módulo» (para una gema) | ADR 0004 | `gemstone` |
| «Sphere» | ADR 0004 | — |
| «pilar de base» | ADR 0004: no hay pillars obligatorios | — |
| modo emergencia | ADR 0006: el login de la village es permanente | `LocalSignIn` |
| camino síncrono | ADR 0006: `LocalQuery` ya lo explica | `LocalQuery` |
| identidad global | ADR 0006: `Account` ya es una sola | `Account` |
| `Community` como agregado | ADR 0006 | `VillageEntry` |
| hub, servidor de comunidad, núcleo, pilar, gema | ADR 0006 | `oasis`, `village`, `foundation`, `pillar`, `gemstone` |
| Witral, Rupu (`witral`, `rupu`) | ADR 0006: se descartaron los nombres en mapudungun | `crossroads`, `agadir` |
| `iam`, `directory`, `membership`, `access` | ADR 0006 | `bizmoune`, `amenope`, `ochre`, `gatehouse` |

## 10. El mundo *Origins* y el origen de los nombres

Las piezas grandes de Meseret llevan metáforas de un solo mundo, ***Origins***:
el origen de la humanidad, con África como su lugar. Dentro de cada pieza,
todo es literal, y los contratos públicos (rutas, códigos de error,
variables, OIDC) nombran su función. Los principios y las alternativas
descartadas están en [ADR 0006](adr/0006-nombres.md).

**Meseret** (መሠረት) significa «fundamento» en ge'ez y amárico. Se pronuncia
«me-se-ret». Es una palabra etíope cotidiana, y también un nombre de persona
común en Etiopía: no es una palabra inventada ni la reclamamos como propia.
Nombra el producto entero; la parte de la village que siempre está presente
es `foundation`.

| Nombre | De dónde viene | Pronunciación |
|---|---|---|
| `bizmoune` | Una cueva de Marruecos con cuentas de concha de las más antiguas conocidas, posible señal de identidad | «bizmún» |
| `amenope` | El Onomasticon de Amenope, un catálogo egipcio con una sección de poblaciones | — |
| `footpath` | El sendero que lleva a cada village | — |
| `agadir` | Un granero colectivo fortificado, a cargo de un guardián. Lengua: amazigh | — |
| `baobab` | El árbol de reunión, sin imágenes de rituales | — |
| `ochre` | El pigmento que los investigadores vinculan con la identidad de grupo. Se escribe *ochre*, no *ocher*, por decisión propia | — |
| `gatehouse` | La caseta de entrada | — |
| `crossroads` | El cruce de los caminos de adentro y de afuera | — |
| `quarry` | La cantera de donde sale la piedra | — |
| `mason` | El albañil que revisa cada piedra y la levanta | — |

`oasis`, `village`, `foundation`, `mosaic` y los demás nombres del registro
no tienen un origen anotado todavía.

**Términos culturales.** Los compartidos son libres. Los de un pueblo
concreto van solo en piezas internas, con el significado verificado en más
de una fuente y la lengua anotada; si van a ser visibles para usuarios, se
revisan caso por caso. Nada sagrado ni ceremonial, y nada se registra como
marca.
