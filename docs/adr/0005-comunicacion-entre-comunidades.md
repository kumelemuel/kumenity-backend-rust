# ADR 0005: las comunidades se comunican con sobres cifrados que pasan por Rupu, el puente del hub, y los entrega Witral, el núcleo de cada servidor

| Campo | Valor |
|---|---|
| Estado | Aceptado |
| Fecha | 2026-12-30 |
| Tema | integración |
| Contextos | `witral`, `rupu`, `directory`, `iam` |
| Reemplaza | ninguno |
| Reemplazado por | ninguno |

> *(2026-12-31)* **ADR 0006 ([nombres](0006-nombres.md)) renombra las piezas
> de este ADR, sin cambiar sus decisiones.** El texto conserva los nombres de
> su fecha. `witral` pasa a `crossroads`, y `rupu`, a `agadir`, con su
> aplicación en `apps/agadir`. El canal general se llama `baobab`. Donde este
> ADR habla de «identidad» como servicio del hub (D5, D11, D15, D20 y
> Consecuencias), es `bizmoune`; el directorio es `amenope`; el hub, el
> `oasis`; el servidor de comunidad, la `village`; el núcleo, `foundation`.
> Los conceptos internos pasan a inglés (`Envelope`, `DirectedMessage`,
> `Publication`, `Relationship`, `Correspondence`, `GemstoneOutbox`,
> `CrossroadsOutbox`, `CrossroadsInbox`, `LocalQuery` y los demás). La lista
> completa está en [`docs/nombres.md`](../nombres.md). La tabla «Nombres» de
> abajo se conserva como historia.

## Contexto

ADR 0003 ([arquitectura federada](0003-arquitectura-federada.md)) divide
kumenity en un hub y servidores de comunidad independientes. ADR 0004
([pilares y gemas](0004-pilares-y-gemas.md)) extiende cada servidor con
pilares y gemas, y su decisión 15 deja preparada la comunicación entre
comunidades sin construirla. Este ADR decide cómo se comunican las
comunidades entre sí, y cómo se comunican las gemas dentro de una misma
comunidad, porque es el mismo mecanismo. Es documentación: el orden del
trabajo está en [`docs/roadmap.md`](../roadmap.md).

### Nombres

| Nombre | Qué es | Origen |
|---|---|---|
| **Witral** | Contexto delimitado del núcleo del servidor de comunidad, donde convergen los mensajes interiores y exteriores | El *witral* es el telar mapuche. Como en un telar, los hilos de cada pilar se cruzan en una sola trama |
| **Rupu** | El puente del hub. Los mensajes pasan por él sin que los lea | De *rüpü* o *rupu*, «camino» en mapudungun |

En el código se escriben `witral` y `rupu`. Los conceptos internos conservan
nombres descriptivos: sobre, contrato, relación, conversación, entrega. Los
términos están en el glosario de [`docs/vision.md`](../vision.md).

*(2026-12-31)* **Esta tabla la reemplaza ADR 0006** y se conserva como
historia. Los nombres vigentes son `crossroads` (antes Witral: el cruce de
los caminos de adentro y de afuera) y `agadir` (antes Rupu: granero
colectivo fortificado, a cargo de un guardián, en lengua amazigh). Se
descartaron los nombres en mapudungun para no complicar el producto. Los
conceptos internos ya no conservan nombres en español: pasan a inglés,
literales (ver [`docs/nombres.md`](../nombres.md)).

**Dos contratos distintos.** El *contrato de pilar* (ADR 0004, decisión 8)
es lo que el núcleo ofrece y exige a los pilares. Un *contrato de
comunicación* (D1) es el conjunto versionado de mensajes que define una gema,
por ejemplo `comercio.acuerdos/1`. El contrato de pilar incluye las
operaciones con que una gema usa Witral; los contratos de comunicación viajan
dentro de los sobres.

### Hechos

- **La comunicación entre comunidades es vital para el producto** y tiene que
  poder crecer hacia usos que todavía no se imaginan. Las gemas de cualquier
  pilar tienen que poder hablar con otras comunidades que tengan habilitada
  la misma característica.
- **Dos ejemplos guía, casi opuestos:** los **acuerdos comerciales** (uno a
  uno, con estado y confidenciales) y los **anuncios** (de una comunidad a
  todas sus suscritas).
- **Las comunidades son autoalojadas**, muchas en máquinas domésticas que se
  apagan y están detrás de un router. Preocupa la carga para quien autoaloja.
- **El hub no necesita ver, atestiguar ni arbitrar** lo que se dicen dos
  comunidades.
- **El MVP lleva los pilares de Gobernanza, Organización y Comunicación.**
  Economía queda fuera.
- **Equipo.** Hoy lo desarrolla una sola persona, con agentes (ADR 0003, S2).
- **Lo que hay en el código.** `iam` usa `jsonwebtoken` 9 con HS256, que
  firma (JWS) y no cifra (JWE). *(2027-01-01)* Desde los tokens asimétricos
  (D47 de `docs/roadmap.md`), `bizmoune` usa `jsonwebtoken` 12 con `RS256`
  sobre aws-lc-rs. OIDC todavía no está construido (ADR 0003,
  decisión 1). No hay código de pilares, de gemas ni de su frontera de ABI de
  C (ADR 0004).
- **Estándares, comprobados el 2026-12-30:**
  - ActivityPub 1.1 publicó su primer borrador el 2026-12-10, y su último
    estado es un borrador de trabajo del 2026-12-18
    ([historial en el W3C](https://www.w3.org/standards/history/activitypub11/)).
  - ActivityPub deja la autenticación entre servidores «largely
    unspecified»: en la práctica se usan firmas HTTP
    ([informe del Social Web Incubator CG](https://www.w3.org/community/reports/socialcg/CG-FINAL-apsig-20240607/),
    no normativo).
  - HPKE en JOSE y COSE depende de la revisión de RFC 9180
    (`draft-ietf-hpke-hpke-06`, «Obsoletes: 9180 (if approved)»), que no está
    publicada como RFC: espera al RFC Editor
    ([datatracker](https://datatracker.ietf.org/doc/draft-ietf-hpke-hpke/)).

### Supuestos

- **S1. Volumen inicial de las publicaciones** (estimado, no medido): 1.000
  comunidades, 10 anuncios diarios por comunidad, 100 suscriptores de media y
  un cuerpo medio de 4 KB, solo texto. De ahí sale el costo de la tensión T9.
- **S2. Dos primitivas alcanzan** (D1): un proceso con estado se compone con
  mensajes dirigidos, y un canal, con mensajes dirigidos y publicaciones
  (D20).
- **S3. Rupu tiene una disponibilidad suficiente** para que los mensajes
  esperen en el outbox general mientras está caído, sin entrega directa entre
  servidores (D4).

## Decisión

Las comunidades se comunican con **sobres** firmados y cifrados que define el
núcleo y cuyo contenido define cada gema en un **contrato de comunicación**
versionado. En cada servidor, **Witral**, un contexto del núcleo con su propia
base, recibe, autoriza, entrega y registra todo mensaje, interno o externo.
Entre servidores, todo pasa por **Rupu**, un puente del hub aislado de la
identidad, que guarda y entrega sin leer. Cada comunidad decide, con su
gobernanza, con quién habla y qué expone.

### D1. Sobre genérico en el núcleo, contratos en las gemas

Witral entrega el sobre sin interpretar su contenido. Cada gema define sus
mensajes en un **contrato de comunicación versionado** (por ejemplo
`comercio.acuerdos/1`). Un mensaje se dirige a un contrato, no a la
implementación de una gema. *(2026-12-31)* Con ADR 0006, el contrato de
comunicación es `message-contract`, y el ejemplo se escribe
`trade-agreements/1`: la gemstone y la versión, sin el pillar.

Solo hay dos primitivas:

- **Mensaje dirigido:** uno a uno, asíncrono, con respuesta correlacionada.
- **Publicación:** de uno a N suscriptores.

Un proceso con estado, como un acuerdo, lo compone la gema con mensajes
dirigidos. **Solo se añade una primitiva cuando una gema real no pueda
expresarse con estas dos.** Quedan fuera las consultas síncronas entre
servidores y el estado compartido entre varios.

**Con las clases de mensaje de ADR 0004 (decisión 11).** Las clases dicen qué
significa un mensaje; las primitivas, cómo viaja:

| Clase (ADR 0004) | Cómo viaja | Alcance |
|---|---|---|
| Evento | Publicación | Local, o externo si la gema lo declara (D2) |
| Orden | Mensaje dirigido | Local, o externo si la gema lo declara |
| Resultado de una orden | Respuesta correlacionada a quien ordenó. Si el hecho interesa a otras gemas, la gema que ejecutó publica además su evento | Como la orden |
| Consulta | Camino síncrono de Witral, sin buzón ni outbox | **Solo local** |

La consulta pasa por Witral para que el permiso, el registro y la respuesta
«capacidad no disponible» estén en un solo punto. No usa el buzón ni el
outbox: es una lectura sin efectos y su respuesta hace falta en el momento,
por ejemplo para que Gobernanza responda una autorización según los equipos
de Organización, o para dibujar un componente de la interfaz (ADR 0004,
decisión 12). Entre servidores no hay consultas.

**Motivo:** una gema nueva no toca el núcleo, la seguridad es uniforme y la
gobernanza controla en un punto.

### D2. Witral, contexto delimitado del núcleo

**Hace:** recibe todo mensaje interno o externo, consulta el permiso, decide
el destino, lo entrega y lo registra. Gestiona las relaciones con otras
comunidades, el outbox y el inbox generales, el cifrado, el orden, los
reintentos y la cuarentena, y el camino síncrono de las consultas locales
(D1). Tiene su propia base de datos (ver «Lo que cambia en ADR 0003 y 0004»).

**No hace:** interpretar contenido ni aplicar reglas de negocio de las gemas.

**Dos reglas:**

1. **Nada interno sale por defecto.** Solo sale lo que una gema declara en un
   contrato externo.
2. **Todo mensaje lleva su origen,** y la gema recibe lo externo por una
   entrada distinta de la interna.

**Motivo:** un único punto para el permiso, el registro y la seguridad, sin
que el núcleo aprenda el negocio de las gemas (HEX-8 aplicado al núcleo: lo
compartido no tiene modelo de negocio).

*(2027-01-01)* **ADR 0006 reabrió una parte:** si las relaciones entre
villages merecen un contexto propio, fuera de `crossroads` (ADR 0006,
«Pendientes»). Mientras no se decida, rige lo de arriba: las gestiona
`crossroads`. La pregunta está en «Decisiones abiertas» de
`docs/roadmap.md`.

### D3. Outbox general en Witral, con resguardo en la base del pilar

La gema solo llama a `enviar(mensaje)`. Dentro de la transacción de la gema,
esa llamada anota el mensaje en un **buzón técnico**, en el esquema de la
gema dentro de la base del pilar. Witral lo recoge y lo pasa a su **outbox
general**, de forma idempotente por `id`.

```text
Base del pilar (esquema de la gema):  cambio de la gema + buzón técnico   (una transacción)
Base de Witral:                       buzón -> OUTBOX GENERAL -> destino local o Rupu
```

- **Un buzón por esquema de gema.** Lo crea y lo migra el núcleo, como las
  demás migraciones `del_pilar` (ADR 0004, decisión 10). Lo lee y lo vacía
  Witral. La gema no lo conoce: solo llama a `enviar`.
- **`enviar` es una operación del SDK, no una llamada por la frontera de ABI
  de C.** Cada pilar tiene su runtime y su grupo de conexiones (ADR 0004,
  decisiones 2 y 10), así que la escritura en el buzón ocurre dentro del
  pilar, en la transacción de la gema. El contrato no expone tipos de sqlx
  (ADR 0004, decisión 3): el SDK ofrece su propio tipo de transacción. El
  esquema del buzón se versiona con el contrato de pilar.
- **La recepción es simétrica:** hay un **inbox general**, y la entrega a la
  gema ocurre en una transacción que marca el `id` como procesado en el
  esquema de la gema.
- **El mismo mecanismo sirve para los mensajes entre gemas locales.** Solo
  cambia el destino.
- **Una gema con almacenamiento `propio`** (ADR 0004, decisión 10) tiene que
  ofrecer un buzón equivalente: escribir el mensaje en la misma transacción
  que su cambio, dejar que Witral lo recoja por `id` y marcar los recibidos
  como procesados.

**Motivo:** el pilar y Witral tienen bases distintas. Con dos escrituras
separadas, una caída entre ambas pierde el mensaje, o envía uno cuyo cambio
nunca se guardó. La base del pilar debe conservar un rastro, porque es la
única que sabe si el cambio ocurrió. Para la gema, el buzón es su outbox, en
la base del contexto que emite, consumido de forma idempotente, como pide
PER-2.

### D4. Topología: todo pasa por Rupu, el puente cifrado del hub

Los sobres viajan de Witral a Rupu y de Rupu a Witral. **En el MVP no hay
entrega directa entre servidores.**

**Motivo:** las instalaciones domésticas e intermitentes, y la carga para
quien autoaloja.

**Salida preparada:** el directorio incluye una **dirección de entrega** por
comunidad. En el MVP solo admite Rupu, pero permite activar la entrega
directa sin cambiar el protocolo. Las gemas no conocen la topología.

### D5. Rupu aislado de la identidad

Mismo hub y mismo monorepo, con binario, contenedor, base PostgreSQL y
subdominio propios, y límites de CPU y memoria. **Rupu nunca consulta a
identidad para procesar un mensaje:** autentica a cada comunidad por su
firma, con una copia local de las claves del directorio.

- Si cae identidad, los mensajes siguen fluyendo.
- Si cae Rupu, siguen el inicio de sesión y la vida interna de cada
  comunidad, y los mensajes esperan en el outbox general.

**Motivo:** un pico o un fallo de la mensajería no afecta al login, y se
despliega por separado, a un costo de operación medio.

### D6. La comunidad recoge sus mensajes

La comunidad abre una conexión saliente con espera larga (*long polling*).
Funciona detrás de un router sin abrir puertos.

Rupu solo acepta, guarda, entrega, borra con el acuse y caduca. **Retención
máxima: 30 días.** Al caducar avisa al emisor.

**Publicaciones.** Una publicación se sube una sola vez, y Rupu la reparte a
los suscriptores. Rupu guarda **el cuerpo cifrado una vez y las entradas por
destinatario por separado**, y entrega a cada suscriptor un **JWE aplanado
con solo su entrada** (D8).

**Motivo:** la alternativa, que Rupu llame a cada servidor, exige
exponerlos. Entregar solo la entrada propia baja el tráfico de unos 30 GB a
unos 8 GB al día con S1 (ver T9), y ningún suscriptor ve los identificadores
de clave de los demás.

### D7. Cifrado del contenido entre servidores desde la versión 1

- **Visible para Rupu:** id, emisor, destinatario (o canal) y caducidad. En
  cada entrada por destinatario, además, la cabecera por destinatario de D8
  (`kid`, `epk`, `alg`). *(2027-01-01)* Por D44 de `docs/roadmap.md`, la
  cabecera por destinatario lleva solo `kid` y `epk`; `alg` y `enc` van en
  la protegida, también visible (ver la nota de D8).
- **Cifrado:** contrato, tipo, correlación, secuencia, cuerpo y firma.

Es cifrado **entre servidores, no entre personas**: quien administra una
comunidad puede leer lo que recibe.

**Motivo:** el hub no necesita ver lo que se dicen dos comunidades
(«Hechos»).

### D8. Formato JOSE

Se firma con **JWS** y después se cifra con **JWE** para uno o varios
destinatarios. Lo firmado incluye el destinatario o el canal, para que nadie
reenvíe un mensaje como si fuera para otro. **Cada versión del protocolo fija
un único juego de algoritmos, sin negociación.**

- **Cabecera por destinatario.** `kid`, `epk` y `alg` van en la cabecera de
  cada destinatario, no en la protegida, que es común a todos. Así Rupu separa
  las entradas (D6) sin romper la integridad: lo autenticado es la cabecera
  protegida común, que no cambia.
- **Quien recibe rechaza cualquier `alg` o `enc` fuera del juego fijo** de la
  versión. La cabecera por destinatario no está protegida, y sin esta regla
  Rupu podría cambiar el algoritmo de una entrada.
- **Con varios destinatarios hace falta envolver la clave** (por ejemplo,
  ECDH-ES con envoltura de clave): el acuerdo directo con ECDH-ES admite un
  solo destinatario. El juego concreto sale de la prueba.

Para autenticarse ante Rupu, la comunidad usa un **JWT de corta duración
firmado con su clave**. No se usan firmas HTTP (RFC 9421), porque prueban
quién hizo la petición, no quién escribió el mensaje.

**Queda condicionado a una prueba corta en Rust:** firmar, cifrar para
varios destinatarios, separar una entrada, y descifrarla en formato
aplanado. HPKE se descarta por ahora: su integración con JOSE y COSE depende
de una revisión de RFC 9180 que no está publicada («Hechos»).

*(2027-01-01)* **La prueba se hizo** ([`docs/spikes/jose.md`](../spikes/jose.md),
#118), **y fija el juego y la forma** (decisiones D43, D44 y D46 de
`docs/roadmap.md`):

- **Juego de la versión 1:** `EdDSA` (Ed25519) en el JWS; `ECDH-ES+A256KW`
  con X25519 y un `epk` efímero por destinatario, y `A256GCM`, en el JWE.
  Sin `zip` y sin cabecera compartida no protegida.
- **`alg` y `enc` van en la cabecera protegida común, no en la de cada
  destinatario.** Con un juego fijo son iguales para todos, y así quedan
  autenticados. Por destinatario solo van `kid` y `epk`. Sustituye la
  primera viñeta de esta decisión en lo que toca a `alg`, y en D7 lo
  visible para Rupu de cada entrada es `kid` y `epk`: `alg` sigue visible,
  en la cabecera protegida.
- **Quien recibe comprueba el juego completo antes de descifrar, incluido
  el `enc`,** porque el descifrador de josekit fija el `alg` pero no el
  `enc`. Lo verifica la batería de contrato del sobre.
- **Bibliotecas:** josekit para los sobres y `jsonwebtoken` para los JWT,
  las dos sobre aws-lc-rs. Rupu separa las entradas con JSON, sin
  biblioteca JOSE ni claves.
- La prueba midió 29,0 KB por publicación y 8,1 KB por JWE aplanado (100
  destinatarios, cuerpo de 4 KB): T9 se confirma.
- *(2027-01-01)* La imagen Docker ya se construye y arranca con aws-lc-sys
  desde los tokens asimétricos (decisión D47 de `docs/roadmap.md`), que
  pasaron `jsonwebtoken` a la 12 con `aws_lc_rs`.

### D9. Claves y confianza

- Cada servidor genera **dos pares de claves: firma y cifrado.** El
  administrador no las gestiona a mano.
- **La clave de cifrado se publica firmada por la de firma,** para que el hub
  no pueda sustituirla por separado. Para suplantar a una comunidad tendría
  que sustituir las dos, y eso solo funciona en una relación sin verificar,
  donde nadie comprobó la huella. La clave de firma es la raíz de la
  relación.
- El directorio reparte las claves públicas. **Al crear una relación, la
  clave queda fijada,** y una nueva solo se acepta si la firma la anterior.
- **Si una clave se pierde,** la relación vuelve a «sin verificar» y la otra
  parte debe aceptarla de nuevo.
- **El respaldo de la comunidad incluye sus claves.**

**Dos niveles de relación:**

| Nivel | Cómo se llega | Uso |
|---|---|---|
| Sin verificar | Contacto desde el directorio | Anuncios y primer contacto |
| Verificada | Invitación por enlace o QR con la huella de la clave, o código comparado por otro medio | Lo delicado, como acuerdos comerciales |

Cada contrato de comunicación declara el **nivel mínimo** que exige, y la
gobernanza puede exigir más. La interfaz muestra siempre el nivel. En el MVP
se construye la invitación por enlace; comparar códigos queda diferido con
su disparador.

**Motivo:** proteger el primer contacto sin ningún trámite al instalar. El
DNS se descartó como requisito por el trámite que impone.

*(2027-01-01)* **La clave de firma también autentica al cliente OIDC**
(decisión D36 de `docs/roadmap.md`). El `private_key_jwt` de la village ante
el `oasis` (ADR 0003, decisión 1) usa esta misma clave de firma, sin una
tercera. Cada uso lleva su propio `typ` y su propia `aud`, y quien verifica
exige los de su uso, así que un JWT firmado para un uso no sirve en otro.
Como el login OIDC es de la etapa 2, **la generación de las claves de la
village sube a la etapa 2**. Con ADR 0006, quien «no las gestiona a mano» es
quien opera la village, un papel que todavía no tiene nombre (decisión D40
de `docs/roadmap.md`: los documentos vigentes no dicen «administrador»).

### D10. Regla de aislamiento, nueva redacción

> Nada que emita una comunidad otorga identidad, sesión ni permisos fuera de
> ella. Sus mensajes firmados se aceptan solo como declaraciones atribuibles
> a ella.

Sustituye la redacción de ADR 0003, decisión 3. Lo que firma una comunidad y
otros aceptan (la autenticación de su cliente OIDC con `private_key_jwt`, su
JWT ante Rupu y sus sobres) prueba que lo emitió ella, y nada más.

**Motivo:** la redacción anterior («nada que emita una comunidad es aceptado
por el hub ni por otra comunidad») impide que Rupu autentique a una comunidad
por su firma y que otra comunidad acepte un sobre firmado. Lo que la regla
protegía, que una comunidad no pueda abrir sesiones ni dar permisos fuera de
ella, se conserva.

### D11. Firma la comunidad, no la persona

La comunidad firma y declara quién actuó. Por defecto envía el **cargo, no
el nombre.** Conserva el registro interno de quién autorizó cada mensaje.
**El autor declarado nunca da permisos en el destino.**

**Motivo:** responde la comunidad ante la otra parte, funciona si cae
identidad y no le pide nada a la persona.

### D12. Relaciones aprobadas, con permisos por contrato

- La relación entre dos comunidades es **una sola**, y dentro cada parte
  habilita contratos de comunicación.
- Un desconocido solo puede enviar una **solicitud de relación**, con texto
  corto y un límite diario.
- Una comunidad puede **aceptar automáticamente** ciertas solicitudes, como
  suscripciones a sus anuncios.
- **Cada lado guarda su propio estado:** solicitada, activa, suspendida o
  terminada. No hay consenso distribuido.
- **El bloqueo es unilateral y no se avisa.** Rupu acepta y descarta en
  silencio, y el emisor recibe «no entregable» al caducar, igual que con
  cualquier mensaje caducado. Para eso, Rupu conoce la lista de bloqueos.

**Motivo:** poco spam y control fino de lo expuesto, con una fricción media
que reduce la aceptación automática.

### D13. Decide la gobernanza de cada comunidad

Witral consulta la autorización (permitido, denegado o «requiere una
decisión», ADR 0004, decisión 7) en cuatro momentos:

1. solicitar o aceptar una relación;
2. habilitar un contrato de comunicación;
3. enviar en nombre de la comunidad;
4. suspender, terminar o bloquear.

Son políticas gobernables de Witral. **Sin la gema de Gobernanza rige su
valor por defecto,** que puede ser «requiere una decisión». En ese caso, la
política nombra a un **encargado de decidir**, elegido entre los miembros de
la comunidad (ver «Lo que cambia en ADR 0004»). A futuro, quién decide se
relaciona con Gobernanza y con Organización.

**Excepción:** el bloqueo tiene efecto inmediato, y la gobernanza (o el
encargado) lo ratifica o lo revierte después.

**Motivo:** cada comunidad define su forma de gobierno (ADR 0004, decisión
7). Un bloqueo que esperara una decisión dejaría pasar el abuso mientras
tanto.

### D14. Romper una relación no extingue un compromiso

Cada parte conserva su copia firmada. Terminar la relación no termina los
acuerdos.

**Al desinstalar con compromisos vigentes,** el panel muestra un plan, ofrece
exportar, avisa a las contrapartes y después borra. La otra parte ve
**«contraparte retirada»**. Para saberlo, Witral pregunta a cada gema qué
compromisos externos tiene vigentes (ver «Lo que cambia en ADR 0004»).

**Motivo:** ni la otra parte queda esperando ni la comunidad queda atrapada.

### D15. Abuso: el hub interviene por causas tasadas

Las causas son tres: **volumen abusivo, suplantación en el directorio y
denuncias comprobadas de contenido ilegal.** Como el mensaje va firmado,
quien lo recibe puede revelarlo en una denuncia y el hub puede comprobar su
autenticidad.

La sanción suspende Rupu y el directorio, **no el inicio de sesión.** Se
comunica el motivo y se puede apelar por correo.

**Motivo:** el puente no lee contenido, así que solo puede actuar sobre lo
que se le muestra y sobre el volumen, y la identidad de las personas no se
castiga por lo que hizo su comunidad.

### D16. Entrega

- **Al menos una vez,** con descarte de repetidos por `id`.
- **El acuse a Rupu se envía cuando Witral guarda el mensaje,** no cuando la
  gema lo procesa.
- **El orden se garantiza solo dentro de una conversación:** el emisor no
  envía el siguiente mensaje hasta que Rupu acepta el anterior, y un número
  de secuencia revela huecos.
- Con Rupu caído, **reintentos con espera creciente** hasta la caducidad.
- Gema inactiva o contrato no soportado: Witral responde **«capacidad no
  disponible».**
- Un mensaje que falla repetidamente pasa a **cuarentena,** visible en el
  panel.

**Motivo:** Rupu puede borrar en cuanto el mensaje está a salvo en la base
de Witral, aunque la gema tarde o esté inactiva.

### D17. Versiones

El sobre y cada contrato de comunicación tienen **versiones independientes.**
Dentro de una versión mayor solo se añaden campos opcionales, y los
desconocidos se ignoran. **Se soportan dos versiones mayores.** Al crear la
relación, y cuando cambien, cada parte comunica sus contratos y versiones; se
usa la más alta en común.

**Motivo:** una gema evoluciona su contrato sin tocar el sobre, y una
comunidad que no se actualizó sigue hablando con las demás.

### D18. ActivityPub, como traducción futura

No se adopta ni se alinea el formato ahora. En el futuro, un adaptador
traducirá lo público, como los anuncios.

**Motivo:** ActivityPub 1.1 publicó su primer borrador en diciembre de 2026,
y el estándar no define cómo se autentican los servidores («Hechos»).

### D19. Privacidad y experiencia

- Rupu borra el sobre con el acuse. **Los registros técnicos duran 7 días,**
  y después solo quedan totales por comunidad.
- **Por este canal no viajan datos de contacto.** Siguen pasando solo por los
  consentimientos del hub (ADR 0003, decisión 4).
- Cada contrato de comunicación declara **qué campos son datos personales.**
- Si alguien pide borrar sus datos, su comunidad **avisa a las que los
  recibieron.** No puede obligarlas técnicamente, y la interfaz lo dice. Se
  construye con el primer contrato que lleve datos personales.
- **No hay directorio de personas ni avisos centralizados en el hub.** Cada
  comunidad avisa a los suyos.
- **Todo lo externo muestra comunidad, dominio y nivel de verificación.**

**Motivo:** el hub no guarda membresías (ADR 0003, decisión 4), y cada
comunidad responde por lo que recibe.

*(2027-01-01)* **Con ADR 0006 (cambio 5) y la decisión D34 de
`docs/roadmap.md`:** el `oasis` guarda, en `footpath`, las villages de cada
persona, así que el motivo ya no es «el hub no guarda membresías». La
decisión no cambia. `footpath` es un índice privado de cada persona: sus
villages, sus solicitudes y el estado de cada vínculo, que solo ve ella. No
es un directorio de personas, porque nadie más lo consulta ni lo recorre, y
no es una copia de la membresía, que sigue en `ochre`, en la village. La
alternativa descartada («el hub tendría que conocer membresías») se lee
igual: un directorio o un aviso centralizado obligaría a exponer ese índice
a terceros.

### D20. Canal general: diseñado, fuera del MVP

Un **canal** es un contrato de comunicación con **anfitrión**: las
comunidades le envían mensajes dirigidos, y él los ordena, los modera y los
publica a las suscritas. Usa las dos primitivas de D1.

El canal general lo aloja el hub en un **servicio aislado, separado de Rupu y
de identidad.** Ese servicio lee el contenido porque participa en el canal;
Rupu sigue sin leerlo. Al principio solo hablan comunidades, no personas.

*(2026-12-31)* Con ADR 0006, ese servicio se llama `baobab`, aislado de
`agadir` y de `bizmoune`. El canal es `HostedChannel`, y el anfitrión,
`ChannelHost`. Su binario no puede llamarse solo `baobab`, y su nombre sigue
pendiente.

**Motivo:** se participa desde la propia comunidad, con las dos primitivas,
el mismo orden e historial para todos, y sirve para otros canales.

### D21. Intercambios económicos: diferidos

Economía está fuera del MVP. Quedan fijados dos principios: **no hay saldo
compartido** (cada comunidad lleva su registro) y un intercambio es una
**saga de la gema** (reservar, confirmar, compensar). Witral solo transporta
los mensajes.

**Motivo:** un saldo compartido exige un consenso distribuido, que D12
excluye.

### Lo que cambia en ADR 0003 y 0004

Los dos ADR siguen aceptados. Cada cambio lleva una nota fechada
(2026-12-30) en su lugar. La plantilla del harness solo contempla reemplazar
un ADR entero; la propuesta de un reemplazo parcial a ai-harness está en
`docs/roadmap.md`.

| ADR | Parte | Qué cambia |
|---|---|---|
| 0003 | Decisión 1 | El `sub` es **distinto por comunidad** (*pairwise*). Se decide ahora porque cambiarlo después rompe las cuentas. No impide cruzar listas si ambas comunidades tienen el email |
| 0003 | Decisión 3 | La regla de aislamiento se sustituye por la de D10 |
| 0003 | Decisión 4 | Los datos de contacto no viajan por el canal entre comunidades (D19). La política de privacidad del hub declara los metadatos que ve Rupu (T2) |
| 0003 | Decisión 5 | La continuidad suma la caída de Rupu (D5) |
| 0003 | Decisión 6 | La comunicación entre comunidades entra al MVP. El canal general sigue fuera, con el disparador de este ADR, y también ActivityPub. El protocolo suma sobres, claves, relaciones y versiones. El hub pasa a tener varios servicios |
| 0003 | Decisión 7 | El directorio suma las claves públicas por servidor y la dirección de entrega. El cliente OIDC se autentica con `private_key_jwt`. `rupu` es un contexto del hub con despliegue propio |
| 0003 | «Lo que este ADR deja abierto» | Se cierra la autenticación del servidor de comunidad ante el hub: `private_key_jwt`, sin secretos compartidos. Autentica a la comunidad como cliente y no da identidad a ninguna persona |
| 0003 | Consecuencias | Los respaldos de cada comunidad incluyen sus claves. La obligación «ningún endpoint del hub acepta credenciales emitidas por una comunidad» se redacta según D10 |
| 0004 | Decisión 3 y 11 | Los mensajes entre gemas pasan por Witral, con la correspondencia de D1. El resultado de una orden vuelve como respuesta correlacionada, y el evento es opcional |
| 0004 | Decisión 7 | Un valor por defecto «requiere una decisión» nombra a un encargado de decidir, elegido entre los miembros |
| 0004 | Decisión 10 | Witral tiene base propia: un contexto del núcleo puede aislarse en su propia base si lo documenta con sus razones. El buzón técnico va en el esquema de cada gema. Lo que debe cumplir una gema `propio` |
| 0004 | Decisión 5 y contrato de pilar | El contrato suma `enviar`, la declaración de contratos externos y «¿qué compromisos externos tienes vigentes?», conectada con la desinstalación |
| 0004 | Decisión 15 | Witral es el núcleo que habla con el exterior. Lo recibido lleva su origen y entra por una entrada separada. La alternativa «construirla ya» se adopta ahora |
| 0004 | Decisión 16 | El MVP suma una etapa 5 (comunicación con otras comunidades) y Witral interno en la etapa 3 |

## Alternativas consideradas

| Decisión | Alternativa | A favor | En contra | Por qué no |
|---|---|---|---|---|
| D1 | Cada gema por su cuenta | Gema nueva sin tocar el núcleo; costo inicial bajo | Seguridad desigual; sin un punto de control; el costo se repite por gema | La gobernanza no controla en un punto |
| D1 | Catálogo fijo de mensajes en el núcleo | Seguridad uniforme; costo bajo | Cada gema nueva obliga a tocar el núcleo | Ata las gemas al release del servidor |
| D1 | ActivityPub como base | Interopera con el fediverso | Encaja mal con acuerdos bilaterales; costo alto; seguridad parcial | Ver D18 |
| D2 | Witral interpreta el contenido o aplica reglas de las gemas | Validaciones en un solo lugar | El núcleo aprende el negocio de cada gema | Witral acabaría siendo un bus que lo sabe todo (T8) |
| D2 | Lo interno sale salvo que se marque privado | Menos declaraciones | Un olvido expone datos | Nada interno sale por defecto |
| D3 | Outbox gestionado por la gema | No pierde mensajes | La gema no habla solo con el núcleo; trabajo en cada gema | Repite el outbox en cada gema |
| D3 | Llamada directa sin protección | Ningún trabajo | Una caída pierde mensajes o envía uno sin cambio | Pierde mensajes |
| D3 | Reserva y confirmación | No pierde mensajes | Trabajo alto en cada gema | Su costo no aporta frente al resguardo |
| D3 | El núcleo como fuente de verdad | No pierde mensajes | Trabajo alto en cada gema | La base del pilar es la única que sabe si el cambio ocurrió |
| D3 | Una sola base para pilar y Witral | Una transacción | Rompe una base por pilar | Contradice ADR 0004, decisión 10 |
| D4 | Entrega directa entre servidores | Funciona si cae el puente; el hub no ve metadatos | Mayor carga para quien autoaloja; el emisor reintenta contra destinos apagados; corte por abuso disperso | Instalaciones domésticas e intermitentes |
| D4 | Directa con entrega delegable | Elegible | Comportamiento mixto según el destino | Queda preparada con la dirección de entrega, con su disparador |
| D5 | Rupu en el mismo proceso que identidad | Costo de operación bajo | Un pico afecta al login; un fallo lo tumba | La mensajería no debe tumbar el login |
| D5 | Infraestructura separada | Resiste la caída de la máquina | Costo de operación alto | No cabe en el costo de hoy |
| D6 | Rupu llama a cada servidor | Entrega inmediata | Exige exponer cada servidor y abrir puertos | Las instalaciones están detrás de un router |
| D6 | Entregar a cada suscriptor el JWE completo | Rupu no separa entradas | ~30 GB al día en vez de ~8 GB; cada suscriptor ve los `kid` de los demás | Tráfico y privacidad |
| D7 | Contenido en claro para Rupu | Moderación y depuración simples | El hub vería lo que no necesita ver | Contradice el contexto |
| D7 | Cifrado entre personas | El administrador no lee | Claves por persona; la persona no firma (D11) | Complejidad alta para la persona |
| D8 | JSON con esquema propio | Fácil de depurar | No es estándar; cifrar para muchos es diseño propio | Criptografía propia |
| D8 | COSE | Estándar; tamaño pequeño | No está en el proyecto; difícil de depurar | JOSE ya está a medias (JWS) |
| D8 | Firmas HTTP (RFC 9421) | Las usa el fediverso | Prueban quién hizo la petición, no quién escribió el mensaje | No atribuyen el mensaje |
| D8 | HPKE | Moderno | Depende de un borrador sin publicar | Ver «Hechos» |
| D9 | Solo directorio | Ningún trámite; sirve con desconocidos | No protege el primer contacto | Un hub comprometido suplanta sin que nadie lo note |
| D9 | Directorio + DNS | Protege el primer contacto | Registro DNS al instalar | El trámite |
| D10 | Mantener la redacción anterior | Ninguna excepción que explicar | Impide autenticar a una comunidad por su firma | Rupu y `private_key_jwt` la contradicen |
| D11 | Firma la persona | El destino comprueba quién actuó | Complejidad alta para la persona | Ver la tabla |
| D11 | El hub certifica a la persona | El destino comprueba quién actuó | No funciona si cae identidad | Ata la mensajería a identidad (D5) |
| D12 | Abierto salvo bloqueo | Ninguna fricción | Spam alto; control bajo | Spam |
| D12 | Aprobado, todo permitido | Spam bajo | Todo o nada | Control grueso |
| D13 | Sin gobernanza, decide siempre el dueño | Simple | Supone una forma de gobierno | El contrato no supone administradores (ADR 0004, decisión 7) |
| D13 | El bloqueo espera la decisión | Uniforme | Deja pasar el abuso mientras se decide | Efecto inmediato y ratificación después |
| D14 | Borrar sin avisar | Simple | La otra parte queda esperando | — |
| D14 | Impedir la desinstalación | Protege los compromisos | La comunidad queda atrapada si la otra no responde | — |
| D15 | No intervenir nunca | Neutralidad total | Sin respuesta al abuso ni a la suplantación | — |
| D15 | Moderar cualquier queja | Respuesta amplia | El hub arbitra contenido que no lee | Contradice que el hub no arbitre |
| D18 | Adoptarlo ya | Interopera | Encaja mal con cifrado y puente; costo alto | Ver la tabla |
| D18 | Alinear el formato | Acerca la traducción | No interopera por sí solo; costo medio | Ver la tabla |
| D19 | Avisos centralizados en el hub o directorio de personas | Un solo lugar | El hub tendría que conocer membresías | El hub no guarda membresías. *(2027-01-01)* Con ADR 0006 guarda el índice privado de `footpath`: ver la nota de D19 |
| D20 | Foro en el hub | Mismo orden e historial | No se participa desde la propia comunidad; no usa las primitivas | Ver la tabla |
| D20 | Sin anfitrión, todas a todas | Sin servicio central | Sin orden ni historial común | Ver la tabla |
| D21 | Saldo compartido | Una sola cifra | Consenso distribuido | D12 lo excluye |

D16 y D17 no tuvieron alternativas evaluadas en el análisis. Se anotan sin
inventarlas.

### Criterios

**D1. Sobre y contratos**

| Criterio | Cada gema por su cuenta | Catálogo fijo en el núcleo | Sobre genérico + contrato (elegida) | ActivityPub como base |
|---|---|---|---|---|
| Gema nueva sin tocar el núcleo | Sí | No | Sí | En parte |
| Seguridad uniforme | No | Sí | Sí | Parcial |
| Gobernanza controla en un punto | No | Sí | Sí | Sí |
| Encaja con acuerdos bilaterales | Sí | Sí | Sí | Mal |
| Costo inicial | Bajo, repetido por gema | Bajo | Medio | Alto |

**D3. Outbox**

| Criterio | Outbox gestionado por la gema | Llamada directa sin protección | Llamada con resguardo (elegida) | Reserva y confirmación | Núcleo como fuente de verdad | Una sola base |
|---|---|---|---|---|---|---|
| La gema solo habla con el núcleo | No | Sí | Sí | En parte | Sí | Sí |
| No pierde mensajes | Sí | No | Sí | Sí | Sí | Sí |
| Trabajo en cada gema | Medio | Ninguno | Ninguno | Alto | Alto | Ninguno |
| Respeta una base por pilar | Sí | Sí | Sí | Sí | Sí | No |

**D4. Topología**

| Criterio | Puente obligatorio cifrado (elegida) | Directa entre servidores | Directa con entrega delegable |
|---|---|---|---|
| Carga para quien autoaloja | Mínima | Mayor | Elegible |
| Destino apagado | Lo guarda el puente | Reintenta el emisor | Según el destino |
| Funciona si cae el puente | No, espera en el outbox | Sí | Según el destino |
| Quién paga tráfico y almacenamiento | El hub | Cada comunidad | El hub, por quien lo use |
| Metadatos visibles para el hub | Siempre | Nunca | Solo de quien lo use |
| Corte por abuso | Inmediato | Depende de cada comunidad | Mixto |

**D5. Aislamiento de Rupu**

| Criterio | Mismo proceso | Otro proceso y base (elegida) | Infraestructura separada |
|---|---|---|---|
| Un pico afecta al login | Sí | Muy poco | No |
| Un fallo tumba el login | Sí | No | No |
| Despliegue independiente | No | Sí | Sí |
| Resiste la caída de la máquina | No | No | Sí |
| Costo de operación | Bajo | Medio | Alto |

**D8. Formato**

| Criterio | JSON con esquema propio | COSE | JOSE (elegida) |
|---|---|---|---|
| Estándar | No | Sí | Sí |
| Ya presente en el proyecto | No | No | JWS sí (`jsonwebtoken`, y OIDC lo usará); JWE no |
| Cifrar una vez para muchos | Diseño propio | Sí | Sí |
| Fácil de depurar | Sí | No | Sí |
| Tamaño | Medio | Pequeño | Grande |

**D9. Confianza en el primer contacto**

| Criterio | Solo directorio | Directorio + DNS | Invitación con huella (elegida) | Comparar código (elegida, diferida) |
|---|---|---|---|---|
| Trámite al instalar | Ninguno | Registro DNS | Ninguno | Ninguno |
| Protege el primer contacto | No | Sí | Sí | Si se compara |
| Sirve con desconocidos | Sí | Sí | No | Sí |

**D11. Quién firma**

| Criterio | Firma la comunidad (elegida) | Firma la persona | El hub certifica a la persona |
|---|---|---|---|
| Responde ante la otra parte | La comunidad | La persona | La persona, según el hub |
| El destino comprueba quién actuó | No | Sí | Sí |
| Funciona si cae identidad | Sí | Sí | No |
| Complejidad para la persona | Ninguna | Alta | Baja |

**D12. Relaciones**

| Criterio | Abierto salvo bloqueo | Aprobado, todo permitido | Aprobado, con permisos por contrato (elegida) |
|---|---|---|---|
| Spam | Alto | Bajo | Bajo |
| Control de lo expuesto | Bajo | Todo o nada | Fino |
| Fricción | Ninguna | Media | Media, reducible |

**D18. ActivityPub**

| Criterio | Adoptarlo ya | Alinear el formato | Traducir después (elegida) |
|---|---|---|---|
| Interoperar con el fediverso | Sí | No, por sí solo | Sí, para lo público |
| Encaja con cifrado y puente | Mal | Regular | Bien |
| Costo ahora | Alto | Medio | Ninguno |

**D20. Canal general**

| Criterio | Foro en el hub | Sin anfitrión, todas a todas | Canal con anfitrión (elegida) |
|---|---|---|---|
| Se participa desde la propia comunidad | No | Sí | Sí |
| Usa las dos primitivas | No | A medias | Sí |
| Mismo orden e historial | Sí | No | Sí |
| Sirve para otros canales | No | Sí | Sí |

## Tensiones

**T1. Punto único.** Rupu concentra la comunicación. Una caída la retrasa,
pero no la pierde mientras no venza la caducidad. Se acepta por la carga de
quien autoaloja (D4). Lo vigila el disparador de indisponibilidad de Rupu.

**T2. Metadatos.** El hub ve siempre quién habla con quién, cuándo y cuánto,
además de los bloqueos y, en cada entrada, la cabecera por destinatario. Se
acepta a cambio del puente. La política de privacidad del hub lo declara, y
los registros técnicos duran 7 días (D19). No tiene disparador propio: si se
activa la entrega directa (T1), deja de verlos para quien la use.

**T3. Un puente ciego no modera** contenido, solo limita o corta a un emisor.
Se acepta: el contenido lo modera cada comunidad, y el hub actúa por las
causas tasadas de D15. El canal general sí lee, porque participa (D20).

**T4. Relación sin verificar.** Un hub comprometido podría suplantar a la
otra parte hasta que alguien compare el código o use una invitación. Se
acepta para anuncios y primer contacto, y lo delicado exige una relación
verificada (D9). Lo vigila el disparador de comparar códigos.

**T5. Software malicioso.** Nada de esto protege frente a un servidor o una
gema maliciosos publicados por nosotros. Eso depende de la firma del
catálogo (ADR 0004, decisión 13).

**T6. Copia local de claves en Rupu.** Una suspensión o una rotación tarda en
propagarse lo que tarde en actualizarse esa copia. Se acepta a cambio de que
Rupu no dependa de identidad (D5). Cada cuánto se actualiza queda abierto.

**T7. Alcance.** El MVP crece con un solo desarrollador. Por eso existe el
corte: si el tiempo aprieta, el MVP termina en la etapa 4, con Witral
interno, sin la etapa 5 (`docs/roadmap.md`). Lo vigila el disparador de
apertura del hub de ADR 0003 (2027-12-24).

**T8. Generalidad.** Witral puede acabar siendo un bus que lo sabe todo.
Lleva además el camino síncrono de las consultas locales (D1), que lo acerca
a ese riesgo. Lo evitan los límites de D2 y la regla de no añadir primitivas
sin una gema real. No tiene disparador medible todavía: lo revisa
`architecture-reviewer` en cada cambio de Witral.

**T9. Costo del hub sin ingresos.** El MVP no tiene ingresos (ADR 0003), y el
hub paga el tráfico y el almacenamiento de Rupu (D4).

Con S1 (1.000 comunidades × 10 anuncios = 10.000 publicaciones al día; 100
suscriptores de media = 1.000.000 de entregas al día; cuerpo medio de 4 KB).
La estimación anterior suponía 100 B por destinatario, en binario y sin
JOSE: (4 KB + 100 × 100 B) × 10.000 = 140 MB al día. Solo medía lo que Rupu
recibe y almacena, sin la bajada.

Con JOSE, condicional al juego de algoritmos (D8). *(2027-01-01)* Medido
con el juego de D43: 29,0 KB por publicación y 8,1 KB por JWE aplanado
([`docs/spikes/jose.md`](../spikes/jose.md)):

- JWS: 4.096 B × 4/3, más cabecera y firma: ~5,7 KB.
- JWE: 5,7 KB × 4/3, más cabecera, iv y tag: ~7,8 KB.
- Entradas: 100 × ~225 B = ~22,5 KB (con 150 a 250 B por entrada, 15 a 25
  KB).
- Por publicación: ~30 KB (23 a 33 KB).

| Concepto | Sin JOSE | Con JOSE |
|---|---|---|
| Subida y almacenamiento al día | 140 MB | ~300 MB (230 a 330 MB) |
| Peor caso, 30 días sin acuses | ~4 GB | ~9 GB (7 a 10 GB) |
| Bajada al día, JWE completo a cada uno | No se calculó | ~30 GB |
| Bajada al día, solo la entrada propia (D6) | No se calculó | ~8 GB |

No incluye índices, HTTP ni TLS. Con la entrega aplanada, cada suscriptor
baja unos 8 KB, pero el total sigue multiplicándose por 100, porque todos
bajan el cuerpo: se evita multiplicar las entradas, no el cuerpo. El umbral
de costo que obliga a revisar está en «Preguntas abiertas».

## Consecuencias

- **Lo que se gana:**
  - Cualquier gema habla con otras comunidades sin tocar el núcleo, con
    seguridad uniforme y control de la gobernanza en un punto.
  - El hub no lee el contenido, y un hub comprometido no puede sustituir
    claves en una relación verificada.
  - Una comunidad doméstica, detrás de un router y apagada a ratos, recibe
    sus mensajes sin abrir puertos.
  - La mensajería no tumba el login, y el login no tumba la mensajería.
  - Las gemas locales usan el mismo mecanismo, así que la frontera se ejercita
    desde el MVP, antes de salir a otras comunidades.
- **Lo que cuesta:**
  - Witral, un contexto del núcleo con base propia, outbox e inbox generales,
    cifrado, reintentos, cuarentena y un camino síncrono para consultas.
  - Un buzón técnico en cada esquema de gema, migrado por el núcleo y
    versionado con el contrato de pilar.
  - Rupu: un servicio más del hub, con su binario, contenedor, base y
    subdominio, y su ADR de persistencia antes del primer crate con driver
    (PER-1). Witral necesita también el suyo.
  - El tráfico y el almacenamiento de T9, pagados por el hub.
  - Una prueba de JOSE en Rust antes de fijar el formato.
  - Gestión de claves en cada servidor, incluidas en el respaldo.
- **Lo que queda obligado:**
  - Ningún pilar habla con el exterior: solo Witral (ADR 0004, decisión 15).
    Lo vigilarán tests de las reglas de pilares (`docs/roadmap.md`, punto 10)
    y `architecture-reviewer`.
  - Nada interno sale sin un contrato externo declarado, y lo externo entra
    por una entrada distinta (D2). Lo verificarán tests de Witral.
  - `enviar` escribe en el buzón dentro de la transacción de la gema (D3). Lo
    verificará una batería de contrato del SDK: un cambio revertido no deja
    mensaje, y un mensaje repetido se descarta por `id`.
  - Rupu nunca llama a identidad para procesar un mensaje (D5). Lo verificará
    un test de dependencias de `apps` cuando exista Rupu; hasta entonces,
    `architecture-reviewer`.
  - Quien recibe rechaza un `alg` o `enc` fuera del juego fijo de la versión
    (D8). Lo verificará la batería de contrato del sobre. *(2027-01-01)*
    Comprueba el juego completo antes de descifrar, incluido el `enc`
    (D44 de `docs/roadmap.md`).
  - Nada que firme una comunidad da identidad, sesión ni permisos fuera de
    ella (D10). Lo verificarán tests HTTP del hub y de Rupu.
  - Cada contrato de comunicación declara su versión, sus campos con datos
    personales y su nivel mínimo de relación. Lo verificará el cargador al
    leer el manifiesto.
  - Verificar lo que no es estático sigue VER-1: lo que no se verifica se
    erosiona. Mientras no haya tests, lo revisa `architecture-reviewer`.

## Disparadores de reevaluación

| Señal | Dónde se observa | Umbral | Qué se revisa |
|---|---|---|---|
| Indisponibilidad de Rupu (S3, T1) | Monitoreo de Rupu. Hoy no hay métricas (`docs/roadmap.md`, punto 7) | Más del 1 % de indisponibilidad mensual | D4: activar la entrega directa por la dirección de entrega |
| Comunidades activas en Rupu | Totales por comunidad de Rupu (D19) | 10 comunidades con actividad en el último mes | D20: construir el canal general |
| Adjuntos | Contratos de comunicación de las gemas | Una gema necesita adjuntos en sus publicaciones | D6: adjuntos en publicaciones |
| Relación verificada exigida (T4) | Nivel mínimo que declaran los contratos | La primera gema que exija relación verificada | D9: construir la comparación de códigos |
| Comunidades activas en Rupu | Totales por comunidad de Rupu | 50 comunidades activas | D12: listas de bloqueo compartidas |
| ActivityPub | [Historial de ActivityPub 1.1](https://www.w3.org/standards/history/activitypub11/) y pedidos de comunidades | La versión 1.1 es recomendación del W3C, o tres comunidades piden publicar hacia el fediverso | D18: el adaptador de traducción |
| Actuar en nombre propio | Contratos de comunicación de las gemas | Una gema necesita que alguien actúe en nombre propio ante otra comunidad | D11: mensajes entre personas, directorio voluntario por comunidad y prueba de autoría personal |
| Movimiento de valor | Pilar Economía y pedidos de comunidades | Economía funciona dentro de una comunidad, y dos comunidades con un acuerdo piden ejecutarlo. Si hay dinero real, antes se revisan las obligaciones legales | D21: intercambios económicos |
| Comunidades bajo un dominio nuestro | Directorio del hub | Se alojan comunidades bajo un dominio nuestro | D9: registro auditable de claves |
| Datos personales en un contrato | Campos de datos personales que declaran los contratos | El primer contrato que lleve datos personales | D19: construir el aviso de borrado a las comunidades receptoras |
| Costo del hub (S1, T9) | Totales de Rupu: bytes recibidos, almacenados y entregados al día | Por definir («Preguntas abiertas») | D6 y D8: retención, tamaño del sobre y algoritmos |
| Primitivas que no alcanzan (S2) | Diseño de cada gema nueva | Una gema real no puede expresarse con mensajes dirigidos y publicaciones | D1: añadir una primitiva |

## Preguntas abiertas

No se responden aquí. Están también en «Decisiones abiertas» de
`docs/roadmap.md`.

- Límites por comunidad en Rupu, límite diario de solicitudes de relación y
  largo máximo de su texto.
- Tamaño máximo del sobre y número de intentos antes de la cuarentena.
- ~~Juego concreto de algoritmos JOSE, según el resultado de la prueba.~~
  *(2027-01-01)* **Cerrada por D43 y D44 de `docs/roadmap.md`** (ver D8).
- Si quien entra por el acceso de emergencia (ADR 0003, decisión 5) puede
  enviar en nombre de la comunidad. *(2026-12-31)* Con ADR 0006, el acceso
  de emergencia es `LocalSignIn`, el login permanente de la village: la
  pregunta es si quien entra por él puede enviar en nombre de la village.
- Quién designa al encargado de decidir de una política sin Gobernanza (D13),
  y quién es al inicializar la comunidad. Va con el diseño de roles.
- Qué registra Witral de una consulta local, para que el registro no pese
  (D1, T8).
- Cada cuánto se actualiza la copia local de claves de Rupu (T6).
- El umbral de costo del hub que obliga a revisar D6 y D8 (T9).
- Dónde viven en el monorepo el binario de Rupu y el servicio del canal
  general (ADR 0003, decisión 7). *(2026-12-31)* **Cerrado en parte por ADR
  0006:** el binario de Rupu es `agadir`, en `apps/agadir`. Sigue abierto el
  del canal general (`baobab`), con su nombre de binario.
