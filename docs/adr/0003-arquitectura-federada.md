# ADR 0003: kumenity se divide en un hub de identidad y servidores de comunidad independientes

| Campo | Valor |
|---|---|
| Estado | Aceptado |
| Fecha | 2026-12-24 |
| Tema | arquitectura |
| Contextos | `iam`, `communities`, `directory`, `membership` |
| Reemplaza | ninguno |
| Reemplazado por | ninguno |

> *(2026-12-28)* **ADR 0004 ([pilares y gemas](0004-pilares-y-gemas.md))
> amplía este ADR.** El modelo M2 se mantiene. Cambian el alcance del MVP del
> servidor de comunidad y del hub, la continuidad ante la caída del hub y la
> forma del monorepo; se precisan la regla de aislamiento y el protocolo, que
> se distingue del contrato de pilares. Cada parte lleva su nota.
>
> *(2026-12-30)* **ADR 0005 ([comunicación entre
> comunidades](0005-comunicacion-entre-comunidades.md)) cambia partes de este
> ADR.** Sustituye la regla de aislamiento (decisión 3), fija el `sub` por
> comunidad, la autenticación del cliente OIDC con `private_key_jwt` y las
> claves y la dirección de entrega del directorio, mete la comunicación entre
> comunidades en el MVP y suma Rupu al hub. Cada parte lleva su nota, y la
> lista completa está en «Lo que cambia en ADR 0003 y 0004», en ADR 0005.
>
> *(2026-12-31)* **ADR 0006 ([nombres](0006-nombres.md)) renombra las piezas
> de este ADR y cambia partes de su diseño.** El producto kumenity pasa a
> llamarse Meseret, el hub es el `oasis` y el servidor de comunidad, la
> `village`. `iam` pasa a `bizmoune`; `communities` y `directory`, a
> `amenope`; `membership`, a `ochre`; `access`, a `gatehouse`. El texto de
> este ADR conserva los nombres de su fecha, y la equivalencia completa está
> en [`docs/nombres.md`](../nombres.md). Cambian el login (dos entradas y
> paso automático, decisión 1), la membresía (el `oasis` guarda el vínculo
> con cada village en `footpath`, decisión 4), la continuidad (se elimina el
> modo emergencia, decisión 5) y el reparto de contextos y aplicaciones
> (decisión 7). Cada parte lleva su nota, y la lista completa está en
> «Cambios de arquitectura», en ADR 0006.

## Contexto

La visión del producto se inspira en el fediverso. Hay un servicio central,
el **hub**, con la identidad global y el directorio de comunidades. Cada
comunidad instala su propio **servidor de comunidad**, independiente del hub.
El código de hoy es un solo servidor con dos contextos, y no está preparado
para eso. Este ADR elige el modelo y fija las decisiones que hacen falta
antes de reestructurar el código. La reestructuración se hace después, en
trabajos aparte (ver `docs/roadmap.md`).

### Hechos

Salen de `docs/project-overview.md` (escrito sobre `d6329bf`) y del código.

- **Un solo binario, dos contextos.** `iam` (cuentas, verificación por
  código, login en dos pasos y emisión del token) y `communities` (solo el
  alta de una comunidad con slug único). Cada uno tiene su propia base de
  PostgreSQL (ADR 0001 y 0002).
- **El token es un JWT HS256 con un secreto compartido** (`JWT_SECRET`). Sus
  claims son `sub` y `exp`, sin `iss`, `aud`, `iat`, `jti` ni `kid`. Rotar el
  secreto invalida todas las sesiones a la vez. Quien puede verificar el
  token también puede emitirlo, así que no se le puede dar a un tercero.
- **No hay eventos de dominio ni outbox.** `DomainEvent` existe en el kernel,
  pero ningún tipo lo implementa. La desviación de D32 (el handler del alta
  reporta el fallo de SMTP) espera el outbox como disparador.
- **`Membership` está prevista en `communities`** (ADR 0002) y no tiene
  código.
- **`AccountStatus` solo tiene `Registered` y `Active`** (D19). No hay
  suspensión ni baja.
- **Prioridades del dueño del producto (2026-12-24):**
  - construir la arquitectura definitiva como caso de estudio pesa más que
    validar la demanda;
  - el MVP no tiene ingresos;
  - el MVP solo admite comunidades instaladas por terceros: kumenity no aloja
    comunidades.
- **Equipo.** Hoy hay una persona y se suma otra. El desarrollo se hace con
  agentes.

### Supuestos

Ninguno sale del código. Cada uno tiene un disparador abajo.

- **S1. Hay comunidades que quieren operar su propio servidor.** Es una
  apuesta del dueño, sin evidencia todavía.
- **S2. Con desarrollo asistido por agentes, una o dos personas pueden
  sostener dos productos versionados y un protocolo entre ellos.**
- **S3. Las caídas del hub son raras y cortas.** La sesión local y el acceso
  de emergencia (decisión 5) alcanzan para cubrirlas. *(2027-01-01)* Con
  ADR 0006, el acceso de emergencia es `LocalSignIn`, que está siempre
  disponible y no solo durante una caída (ver la nota de la decisión 5).
- **S4. En el MVP, una instalación del servidor de comunidad sirve a una
  sola comunidad.** Alojar varias en una instalación es parte del modo
  alojado, que queda fuera del MVP.
- **S5. Quien instala un servidor de comunidad puede operarlo:** dominio
  propio con TLS, un servidor SMTP para el acceso de emergencia, su base y
  sus respaldos. *(2027-01-01)* Con ADR 0006, el SMTP es para `LocalSignIn`.

### Objetivos que no vienen del dominio

- **O1. Caso de estudio de la arquitectura definitiva.** El dueño quiere
  construir y aprender la arquitectura final, con identidad federada,
  servidores de terceros y un protocolo versionado, en lugar de una
  aproximación que se separe más adelante. Pesa más que validar la demanda.
  Lo vigilan los disparadores de S1 y de S2.

## Decisión

kumenity adopta **M2, un hub con satélites**. El hub es el único proveedor de
identidad (OIDC) y lleva el directorio de comunidades. Cada comunidad corre
su propio servidor de comunidad, que guarda su membresía y sus datos.

### Por qué M2 y no M5

M5 (centralizado, con fronteras listas para separarse) gana en casi todos los
criterios de corto plazo: llega antes al primer usuario, cuesta menos operar,
lo sostiene una persona y es la opción más reversible (ver la tabla de
criterios). Si la prioridad fuera validar la demanda, sería la elección. Las
prioridades declaradas lo dejan atrás por cuatro motivos:

1. **El caso de estudio es lo que M5 pospone.** El proveedor OIDC, los
   servidores no confiables y el protocolo versionado son justamente la
   arquitectura que el dueño quiere construir (O1). M5 los deja para «cuando
   haya evidencia», y la evidencia no es la prioridad.
2. **El MVP solo admite comunidades instaladas por terceros.** La primera
   fase de M5 aloja las comunidades en el servidor de kumenity, que es lo
   contrario de lo que pide el MVP.
3. **Una frontera que no se cruza no está probada.** En M5, las fronteras
   «listas para separarse» no tienen un consumidor real hasta el día en que
   se separan. Nada detecta antes un acoplamiento por la base, por la sesión
   o por una llamada en proceso. En M2, la frontera es una red y un
   protocolo desde el primer día.
4. **Las ventajas de M5 en monetización no cuentan todavía.** El MVP no
   tiene ingresos.

Lo que se acepta a cambio: si S1 falla, M2 habrá costado más que M5 sin
beneficio de producto. Lo vigila el disparador de instancias externas activas.
Agregar después un modo alojado (alojamiento como servicio) sigue siendo
posible, y M2 se acerca así a M5 sin rehacer la identidad.

### 1. Identidad: el hub es el único proveedor de identidad

El hub es un **proveedor OpenID Connect** construido sobre el `iam` actual:
las cuentas, la verificación por código, el login en dos pasos y los límites
de frecuencia se conservan. Condiciones:

- **Solo el flujo de código de autorización con PKCE** (`S256`). No hay
  flujo implícito ni de contraseña (*resource owner password credentials*).
- **Firma asimétrica** (EdDSA o RS256), con `kid` en cada token, el JWKS
  publicado en `jwks_uri` y rotación sin cortar sesiones: la clave nueva se
  publica antes de usarse, y la vieja sigue en el JWKS hasta que vence el
  último token que firmó.
- **Audiencia por comunidad** en cada token (`aud` igual al `client_id` de
  la comunidad). Un token emitido para una comunidad no sirve en otra.
- **Bibliotecas criptográficas establecidas, sin criptografía propia.** La
  firma, la verificación, los JWK, el hash de PKCE y los aleatorios vienen
  de crates mantenidos y revisados (por ejemplo `jsonwebtoken`, que `iam` ya
  usa y que admite EdDSA y RS256). La lógica del protocolo (endpoints,
  validación de `redirect_uri`, `state` y `nonce`, un solo uso del código)
  es propia, y por eso se valida con la suite de conformidad.
- **Suite de conformidad de la OpenID Foundation aprobada** (perfil del
  proveedor con código de autorización) antes de abrir el hub a comunidades
  de terceros.

Reemplaza al JWT HS256 con secreto compartido: `JWT_SECRET` desaparece.

*(2026-12-30)* **Con ADR 0005:**

- **El `sub` es distinto por comunidad** (*pairwise*): la misma cuenta tiene
  un identificador distinto en cada comunidad. Se decide ahora porque
  cambiarlo después rompe las cuentas de los miembros. No impide que dos
  comunidades crucen sus listas si ambas tienen el email.
- **El servidor de comunidad se autentica ante el hub con `private_key_jwt`**,
  sin secretos compartidos. Autentica a la comunidad como cliente OIDC y no
  da identidad a ninguna persona (ADR 0005, D10).

*(2026-12-31)* **Con ADR 0006 (cambios 1 y 2): dos logins.**

- **El login del `oasis`** lista las villages de la persona y permite buscar
  otras y pedir membresía. El `oasis` necesita sesión propia
  (`OasisSession`, en `bizmoune`).
- **Paso automático a la village.** Desde el `oasis` se entra a una village
  con un clic (`OasisSignIn`, en `gatehouse`): la village le pide al `oasis`
  que confirme la identidad. Ningún token viaja en la redirección.
- **El login de cada village** (`LocalSignIn`, en `gatehouse`) es
  independiente y está siempre disponible (ver la decisión 5).

*(2027-01-01)* **Cómo funcionan `OasisSignIn` y `private_key_jwt`
(decisiones D35 y D36 de `docs/roadmap.md`):**

- **`OasisSignIn` es el flujo de código de autorización con PKCE** de esta
  decisión, sin un mecanismo propio. Si la persona tiene una `OasisSession`
  abierta, el `oasis` responde sin pedir credenciales (autenticación
  silenciosa) y redirige con el código: «ningún token viaja en la
  redirección» quiere decir eso. Sin `OasisSession`, el `oasis` pide el
  login antes de responder.
- **`private_key_jwt` usa la clave de firma de la village** de ADR 0005, D9,
  sin una tercera clave. Cada uso de esa clave lleva su propio `typ` y su
  propia `aud`. Por eso la generación de las claves de la village sube a la
  etapa 2, con el login OIDC.

*(2027-01-01)* **Algoritmos de firma (decisión D45 de `docs/roadmap.md`,
después de la prueba de JOSE, [`docs/spikes/jose.md`](../spikes/jose.md)):**

- **Lo que firma el `oasis` va en `RS256`:** los ID tokens, porque OpenID
  Connect Core 1.0, §15.1, obliga al proveedor a soportarlo y Discovery
  1.0, §3, exige que `id_token_signing_alg_values_supported` lo incluya; y
  los tokens de acceso, con el perfil JWT de RFC 9068 (§2.1 exige `RS256`).
  Sustituye «EdDSA o RS256» de la segunda condición. La clave RSA tiene al
  menos 2048 bits (RFC 7518, §3.3).
- **Lo que firma la village va en `EdDSA`:** el `private_key_jwt` y los
  sobres, con la clave de firma de ADR 0005, D9.
- `jsonwebtoken`, el crate que ya cita la cuarta condición, firmará y
  verificará los dos. Los tokens asimétricos lo actualizan de la 9, sobre
  ring, a una versión con el backend `aws_lc_rs` (D46).

*(2027-01-01)* **Tokens asimétricos sobre el login actual (decisión D47 de
`docs/roadmap.md`), hechos:**

- Las claves privadas RSA del `oasis`, de 2048 bits o más, son los `.pem`
  de `OASIS_SIGNING_KEYS_DIR`; el `kid` es la huella de RFC 7638, y
  `OASIS_ACTIVE_SIGNING_KEY_ID` dice cuál firma. El JWKS, con todas, está
  en `GET /.well-known/jwks.json`, que será el `jwks_uri` del proveedor.
- El token de acceso sigue RFC 9068: `typ` `at+jwt`, con `iss`, `exp`,
  `aud`, `sub`, `client_id`, `iat` y `jti`. Mientras las villages no sean
  clientes OIDC, `iss`, `aud` y `client_id` son `OASIS_ISSUER_URL`; la
  audiencia por village de la tercera condición llega con el login OIDC.
- La rotación de la segunda condición funciona así: la clave vieja sigue en
  el directorio, y verifica, hasta que vence el último token que firmó.
  `JWT_SECRET` desapareció.

### 2. Emisor fijo

El servidor de comunidad solo acepta como emisor (`iss`) al hub de kumenity.
No se configura otro proveedor de identidad.
**Disparador de reevaluación:** comunidades que pidan otro proveedor de
identidad (ver la tabla).

### 3. Regla de aislamiento

*(2026-12-30)* **Sustituida por ADR 0005, D10.** La regla vigente es:

> Nada que emita una comunidad otorga identidad, sesión ni permisos fuera de
> ella. Sus mensajes firmados se aceptan solo como declaraciones atribuibles
> a ella.

En la práctica:

- lo que una comunidad firma y el hub u otra comunidad aceptan (la
  autenticación de su cliente OIDC con `private_key_jwt`, su JWT ante Rupu y
  sus sobres) prueba que lo emitió ella, y nada más;
- la identidad y las sesiones del hub solo las emite el hub, firmadas con sus
  claves;
- una comunidad rechaza un token cuyo `aud` no es el suyo;
- la sesión local, el código de emergencia y cualquier token de una
  comunidad solo valen en esa comunidad, y ningún endpoint del hub los acepta
  como identidad ni como sesión.

*(2026-12-28)* **Se precisa con ADR 0004, decisión 15:** lo que llegue de
otra comunidad es una solicitud, nunca una autorización, y se evalúa
localmente. Los pilares nunca hablan con el exterior: lo hace el núcleo del
servidor de comunidad. *(2026-12-30)* Ese núcleo es Witral (ADR 0005, D2).

**Redacción anterior, sustituida** (se conserva como historia; no rige):
«Nada que emita una comunidad (sesiones, tokens, códigos) es aceptado por el
hub ni por otra comunidad». Impedía que Rupu autenticara a una comunidad por
su firma y que otra comunidad aceptara un sobre firmado.

### 4. Membresía y datos personales

- **La membresía vive en el servidor de comunidad.** El hub no guarda
  membresías.
- **Consentimiento.** Cuando un usuario pide entrar a una comunidad, el hub
  le muestra un consentimiento que nombra la comunidad, los datos que recibe
  y su finalidad, con un enlace a su política de privacidad. Solo con ese
  consentimiento la comunidad recibe los datos de contacto. En el MVP, el
  único dato de contacto es el email.
- **El hub guarda los consentimientos**, no las membresías. Los usa para:
  - propagar a la comunidad los cambios de contacto y las bajas de la
    cuenta;
  - mostrarle al usuario a quién entregó sus datos.
- **Borrado.** Si el usuario deja la comunidad o revoca el consentimiento,
  la comunidad borra sus datos.
- **Registro en el directorio.** Exige la URL de la política de privacidad
  de la comunidad.
- **Responsabilidad.** Cada comunidad es responsable de los datos que
  recibe. El hub no puede comprobar que una comunidad los borre: solo
  registra que le notificó la baja o la revocación.
- *(2026-12-30)* **Con ADR 0005 (D19 y T2):** por el canal entre comunidades
  no viajan datos de contacto; siguen pasando solo por los consentimientos.
  La política de privacidad del hub declara los metadatos que ve Rupu: quién
  habla con quién, cuándo y cuánto, y los bloqueos.
- *(2026-12-31)* **Con ADR 0006 (cambios 5, 6 y 8): el `oasis` guarda el
  vínculo con cada village.** Esto cambia «el hub no guarda membresías»:
  - `footpath`, un contexto nuevo del `oasis`, guarda la lista de villages de
    cada persona, sus solicitudes y el estado de cada vínculo (solicitada,
    activa o terminada), que informa la village;
  - la village sigue siendo la autoridad sobre la membresía (`ochre`). Lo que
    informa es una declaración suya, que no otorga identidad, sesión ni
    permisos fuera de ella (ADR 0005, D10);
  - **solicitud de membresía:** la búsqueda y el consentimiento ocurren en el
    `oasis`; la solicitud se completa en la village, con sus reglas;
  - **`bizmoune` y `footpath` se coordinan con eventos.** Retirar el
    consentimiento cierra el sendero, y terminar la membresía detiene la
    entrega de datos nuevos. Si se contradicen, manda `bizmoune`: ningún dato
    sale sin consentimiento vigente.

### 5. Continuidad ante la caída del hub

- **Sesión local.** Después del login OIDC, la comunidad crea su propia
  sesión, que no depende del hub y sobrevive a su caída. La comunidad guarda
  en caché las claves públicas del hub (el JWKS).
- **Acceso de emergencia.** Para entrar durante una caída, la comunidad
  envía un código por email al contacto que recibió con la membresía. Reglas:
  - solo para miembros;
  - solo en modo emergencia, es decir, cuando la comunidad no puede
    contactar al hub o cuando su administrador lo activa;
  - respeta el último estado conocido de la cuenta: una cuenta que estaba
    suspendida en su último login no entra. Hoy no existe la suspensión
    (D19). Cuando exista, el hub la comunica en el login y por la
    propagación de la decisión 4, y la comunidad guarda el estado;
  - con los mismos patrones que D24 y D25: el código se guarda como
    HMAC-SHA256 con una clave propia de la comunidad, vence y admite un
    número limitado de intentos.
- **Riesgo aceptado:** una suspensión reciente puede no llegar a la
  comunidad durante la caída.
- *(2026-12-28)* **Pilares, con ADR 0004 (decisión 13):** con el hub o el
  registro caídos no se instalan ni se actualizan pilares. Lo instalado sigue
  funcionando, y un pilar nunca se apaga por una caída del hub.
- *(2026-12-30)* **Caída de Rupu, con ADR 0005 (D5):** siguen el inicio de
  sesión y la vida interna de cada comunidad, y los mensajes a otras
  comunidades esperan en el outbox general de Witral, con reintentos, hasta
  su caducidad. Si cae identidad, los mensajes entre comunidades siguen
  fluyendo: Rupu no consulta a identidad.
- **Lo que protege y lo que no.** El código no protege contra una comunidad
  maliciosa, que controla su propio servidor y puede abrir sesiones a
  voluntad. Protege al usuario frente a otros usuarios mientras el hub está
  caído.
- *(2026-12-31)* **Con ADR 0006 (cambios 3 y 4): se elimina el modo
  emergencia.** El acceso de emergencia pasa a ser `LocalSignIn`, el login
  propio de la village, en `gatehouse`, y está siempre disponible, no solo
  durante una caída del `oasis`. Conserva el mecanismo de arriba (código por
  email, guardado con HMAC-SHA256, con vencimiento e intentos limitados); lo
  que desaparece es la condición «solo en modo emergencia». Sus límites:
  - solo sirve a quien ya es miembro;
  - cada village puede desactivarlo con su gobernanza;
  - nadie crea una cuenta en una village sin pasar por el `oasis`.

  Ya no hay que detectar si el `oasis` está caído: se cierra esa pregunta
  abierta (ver «Lo que este ADR deja abierto»). Queda abierto cómo usa
  `LocalSignIn` el `LastKnownAccountStatus`, ahora que el login es
  permanente (ADR 0006, «Pendientes»).
- *(2027-01-01)* **Se mantiene la regla del último estado conocido**
  (decisión D37 de `docs/roadmap.md`): una cuenta que estaba suspendida en
  su `LastKnownAccountStatus` no entra por `LocalSignIn`. Se cierra la
  pregunta de la nota anterior. El riesgo aceptado sigue igual: una
  suspensión reciente puede no haber llegado a la village.

### 6. Alcance del MVP

| Pieza | Dentro del MVP |
|---|---|
| Hub | Identidad (proveedor OIDC), consentimientos y directorio de comunidades: registro, verificación del dominio y política de privacidad |
| Servidor de comunidad | Cliente OIDC, sesión local, membresía y acceso de emergencia. *(2027-01-01)* Con ADR 0006, el acceso de emergencia es `LocalSignIn`, permanente, y no hay modo emergencia (ver la nota debajo de la tabla) |
| Protocolo | OIDC, más el registro en el directorio y la propagación de cambios de la decisión 4. Versionado desde el inicio y compatible hacia atrás: un servidor de comunidad de una versión anterior sigue funcionando con el hub nuevo |

*(2026-12-28)* **Ampliado por ADR 0004 (decisiones 6, 12, 13 y 16):**

- **Servidor de comunidad:** suma el contrato de pilares, el cargador, la
  elección inicial de pilares, y los pilares Comunicación, Gobernanza y
  Organización, cada uno con una gema básica. Tiene interfaz: vive en su núcleo y dibuja lo que
  describe cada gema (decisión 12).
- **Hub:** suma el catálogo de pilares (el índice firmado), distinto del
  directorio de comunidades.
- **Protocolo:** no incluye el contrato de pilares. Los dos se versionan por
  separado, y los pilares no hablan con el hub (decisión 8).
- **Páginas web del hub** (login y consentimiento): este ADR no las define, y
  siguen pendientes («Decisiones abiertas» de `docs/roadmap.md`).

*(2026-12-30)* **Ampliado por ADR 0005:**

- **La comunicación entre comunidades entra al MVP**, en la etapa 5 de
  `docs/roadmap.md`: claves, relaciones, invitación por enlace, Rupu con
  mensajes dirigidos y publicaciones. El canal general sigue fuera.
- **Hub:** pasa a ser un sistema con varios servicios. Suma **Rupu**, el
  puente cifrado, con binario, contenedor, base y subdominio propios, aislado
  de identidad (D5).
- **Servidor de comunidad:** suma **Witral**, el contexto del núcleo que
  recibe y entrega todo mensaje (D2).
- **Protocolo:** además de OIDC, el registro en el directorio y la
  propagación, incluye los sobres, las claves, las relaciones y las versiones
  de ADR 0005 (D7, D8, D9, D12 y D17).
- **Abuso del directorio:** sigue pendiente («Decisiones abiertas» de
  `docs/roadmap.md`). ADR 0005, D15, aporta las causas tasadas por las que
  interviene el hub, entre ellas la suplantación en el directorio, sin
  cerrarlo.

*(2026-12-31)* **Con ADR 0006:** el acceso de emergencia de la tabla es
`LocalSignIn`, permanente (decisión 5). El `oasis` suma `footpath` y su
propia sesión (`OasisSession`), y la village separa `gatehouse` (cliente
OIDC, `OasisSignIn`, `LocalSignIn` y `VillageSession`) de `ochre` (la
membresía).

Fuera del MVP, cada uno con su disparador:

| Fuera del MVP | Disparador |
|---|---|
| Canal general entre comunidades | *(2026-12-30)* El de ADR 0005: 10 comunidades con actividad en el último mes. Antes: «comunidades que pidan conversar entre ellas o anunciar en un espacio común» |
| ActivityPub | *(2026-12-30)* El de ADR 0005: la versión 1.1 es recomendación del W3C, o tres comunidades piden publicar hacia el fediverso |
| Perfiles públicos federados | Usuarios que pidan un perfil visible fuera de sus comunidades |
| Teléfono como medio de contacto | Comunidades que lo pidan para el acceso de emergencia o para la membresía |
| Alojamiento como servicio | Necesidad de un modo alojado (ver la tabla) |

### 7. Reparto de contextos y forma del monorepo

| Producto | Contextos | Notas |
|---|---|---|
| Hub | `iam` y `directory` | `directory` reemplaza a `communities`: la entrada del directorio (slug, nombre, visibilidad y dueño, como el `Community` de hoy) suma el dominio verificado, la URL de la política de privacidad y el registro del cliente OIDC. Los consentimientos son de `iam`, o de un contexto propio si se separan al desglosar. *(2026-12-30)* Con ADR 0005, la entrada suma las claves públicas del servidor (firma y cifrado, D9) y la dirección de entrega (D4), y el cliente OIDC se registra con `private_key_jwt`. El hub suma `rupu`, con despliegue propio (D5) |
| Servidor de comunidad | Los contextos propios de la comunidad, empezando por `membership` | La membresía, los datos de contacto recibidos con el consentimiento y el último estado conocido de cada cuenta. El cliente OIDC, la sesión local y el acceso de emergencia van en `membership` o en un contexto `access` aparte. Se decide al desglosar |

Propuesta de monorepo, sin implementar:

```text
kernel/                      compartido
edge/http/                   compartido (Problem Details, limitador)
infrastructure/*             compartido (reloj, UUID, stderr)
contexts/iam/                hub
contexts/directory/          hub (reemplaza a contexts/communities/)
contexts/membership/         servidor de comunidad
protocol/                    contrato versionado hub ↔ comunidad: tipos y versiones, sin lógica de dominio
apps/hub/                    composition root del hub (hoy apps/server)
apps/community/              composition root del servidor de comunidad
tools/architecture/          copia fiel del harness
```

- **Los contextos siguen planos** (`contexts/<ctx>/<capa>`). Así lo esperan
  el glob del workspace y los tests del harness. Agruparlos por producto
  (`contexts/hub/iam`) rompería la copia fiel de `tools/architecture`.
- **El producto lo define la app.** Cada app compone solo sus contextos:
  `apps/hub` nunca depende de `membership`, y `apps/community` nunca depende
  de `iam` ni de `directory`. `apps/*` ya admite varias apps. Exigirlo con un
  test es nuevo, y un test nuevo en `tools/architecture` rompe la copia fiel.
  Por eso va primero como propuesta a ai-harness, o como test fuera de
  `tools/architecture`.
- **`protocol/` no tiene lugar en el harness.** Se resuelve igual al
  desglosar: propuesta a ai-harness, o los tipos del protocolo dentro del
  `api` de cada lado, con una batería de contrato compartida.
- **Dos imágenes.** `publish.yml` (D28) publica la del hub y la del servidor
  de comunidad.
- *(2026-12-30)* **Con ADR 0005,** Rupu tiene binario y contenedor propios, y
  `apps/hub` no lo compone. Dónde vive en el monorepo queda abierto
  («Preguntas abiertas» de ADR 0005).
- *(2026-12-28)* **Con ADR 0004 (decisión 13),** este repositorio suma el SDK
  del contrato de pilares. Los pilares viven en dos repositorios aparte
  (libres y privados). En el servidor de comunidad, `membership` y la sesión
  son del núcleo; las gemas son contextos de los pilares.
- *(2026-12-31)* **Con ADR 0006 (cambios 7 y 9):**
  - **Contextos del `oasis`:** `bizmoune` (hoy `iam`, con los
    consentimientos), `amenope` (el `directory` de arriba, que reemplaza a
    `communities`) y `footpath`, nuevo. `agadir` (antes `rupu`) tiene
    despliegue propio.
  - **Contextos de la village:** `ochre` (la membresía, el `membership` de
    arriba) y `gatehouse` (el acceso, que se separa de la membresía: cliente
    OIDC, los dos logins y la sesión local). Los dos son de `foundation`, con
    `crossroads` (antes `witral`).
  - **Aplicaciones:** `apps/hub` pasa a `apps/oasis` (hoy `apps/server`, con
    el paquete `app`) y `apps/community`, a `apps/village`. `agadir` vive en
    `apps/agadir`. La prohibición se mantiene con los nombres nuevos:
    `apps/oasis` nunca depende de `ochre` ni de `gatehouse`, y `apps/village`
    nunca depende de `bizmoune`, `amenope` ni `footpath`.
  - **`protocol/`** se llama `oasis-protocol`. Dónde vive en el harness sigue
    abierto.
  - **Imágenes:** `meseret-oasis`, `meseret-village` y `meseret-agadir`, con
    el renombre del producto (`docs/roadmap.md`).

### 8. Lo que sirve en cualquier escenario, a implementar primero

Estas decisiones valen con M1, M2 o M5, y se hacen antes de la
reestructuración:

1. **Tokens asimétricos con `kid` y audiencia**, sobre el login actual.
2. **Eventos de dominio y outbox**, en la misma transacción que el agregado
   (ADR 0001 y 0002 ya lo prevén). *(2027-01-01)* **Primer uso hecho con D48**
   (`docs/roadmap.md`, #TBD): el outbox de `bizmoune` en su propia base, con
   un despachador dentro del `oasis` que entrega al menos una vez, y la
   entrega del código de verificación como primer suscriptor. Quedan el
   `OasisOutbox` hacia las villages y los eventos hacia `footpath`.
3. **La comunidad como frontera explícita de los datos.** Todo dato que
   pertenece a una comunidad se guarda bajo su identificador y fuera de
   `iam`, y ninguna consulta cruza comunidades.
4. **Los pendientes de preparación para producción del roadmap** (sus
   puntos 2 y 4).

### Lo que este ADR deja abierto

Se decide al desglosar la reestructuración, y está en «Decisiones abiertas»
de `docs/roadmap.md`:

- ~~EdDSA o RS256~~. *(2027-01-01)* **Cerrado por D45 de
  `docs/roadmap.md`:** `RS256` para lo que firma el `oasis` y `EdDSA` para
  lo que firma la village (ver la decisión 1);
- ~~cómo se autentica el servidor de comunidad ante el hub (`private_key_jwt`
  o secreto de cliente)~~. *(2026-12-30)* **Cerrado por ADR 0005:**
  `private_key_jwt` (ver la decisión 1). PKCE sigue obligatorio;
- cómo se verifica el dominio (registro DNS TXT o un archivo en
  `/.well-known/`);
- cómo se versiona el protocolo y cuánto dura la compatibilidad hacia atrás.
  *(2026-12-28)* El contrato de pilares se versiona aparte (ADR 0004,
  decisión 8). *(2026-12-30)* Los sobres y los contratos de comunicación
  siguen ADR 0005, D17;
- ~~cómo detecta la comunidad que el hub está caído para entrar en modo
  emergencia~~. *(2026-12-31)* **Cerrado por ADR 0006:** el modo emergencia
  se elimina, y el login de la village es permanente (ver la decisión 5);
- el modelo de sesión del propio hub (la sesión de SSO). *(2026-12-31)* Se
  llama `OasisSession` y vive en `bizmoune` (ADR 0006); su modelo sigue
  abierto;
- ~~si los consentimientos y el cliente OIDC van en contextos propios~~.
  *(2026-12-31)* **Cerrado por ADR 0006:** los consentimientos quedan en
  `bizmoune`, y el cliente OIDC, en `gatehouse`;
- los ADR de persistencia de `directory` y de `membership`. *(2026-12-31)*
  Con ADR 0006, los de `amenope` y de `ochre`.

## Alternativas consideradas

| Alternativa | A favor | En contra | Por qué no |
|---|---|---|---|
| M1. Plataforma centralizada, con las comunidades como inquilinos | Es el código de hoy más la membresía. La mejor experiencia: una sola app. Lo sostiene una persona. Monetización directa | Las comunidades no tienen sus datos ni independencia del operador. Contradice el MVP (solo comunidades instaladas por terceros). Separarlo después exige migrar los datos de comunidades ya alojadas | Contradice la visión y el alcance del MVP |
| **M2. Hub con satélites (elegida)** | Una cuenta para todas las comunidades. Cada comunidad guarda su contenido y su membresía. kumenity solo opera el hub. Estándar maduro (OIDC) en el único punto de contacto | Dos productos versionados y un protocolo desde el MVP. Servidores de terceros no confiables. El hub es un punto de falla para los logins nuevos. Más tiempo hasta el primer usuario | — |
| M3. Federación completa (ActivityPub) | La máxima independencia. Interopera con el fediverso existente | Una cuenta por instancia, sin identidad global. ActivityPub, la moderación entre instancias y la compatibilidad con implementaciones ajenas son el mayor riesgo técnico. Inviable para una o dos personas | El riesgo y el costo no caben en el equipo. ActivityPub queda fuera del MVP con su disparador |
| M4. Federación con identidad portable | La identidad también es del usuario: no depende de ningún operador | Identidad descentralizada sin un estándar maduro para este uso. La recuperación de cuentas y la gestión de claves recaen en el usuario. El riesgo técnico más alto | Es investigación, no un MVP |
| M5. Por fases: centralizado, con fronteras listas para separarse | Llega antes al primer usuario, opera barato, lo sostiene una persona. Es la opción más reversible: separa cuando haya evidencia | Pospone justo lo que es el caso de estudio. Su primera fase aloja comunidades, contra el MVP. Las fronteras no se prueban hasta separarlas | Las prioridades declaradas (O1 y el alcance del MVP) pesan más que sus ventajas. Ver «Por qué M2 y no M5» |

### Criterios

| Criterio | M1 | M2 | M3 | M4 | M5 |
|---|---|---|---|---|---|
| Tiempo hasta el primer usuario | Corto | Largo: proveedor OIDC con conformidad, cliente, directorio y la instalación de un tercero | Muy largo | El más largo | Corto |
| Costo de operación para kumenity | Medio: los datos y la carga de todas las comunidades | Bajo: solo el hub. Cada comunidad paga su servidor | Bajo: una instancia más, sin hub | Bajo, más la infraestructura de identidad | Medio, como M1, hasta separar |
| Experiencia | La mejor: una app, una cuenta | Buena: una cuenta para todas, login con redirección, cada comunidad en su dominio | Fragmentada: una cuenta por instancia y hay que elegir servidor | Buena en teoría. En la práctica, claves y recuperación a cargo del usuario | Como M1 |
| Independencia de los datos | Ninguna | Alta: contenido y membresía en la comunidad. El hub guarda la identidad y los consentimientos | Total | Total, también la identidad | Ninguna al principio |
| Dependencia del operador | Total | Parcial: los logins nuevos y el directorio. La sesión local y el acceso de emergencia la mitigan | Ninguna | Mínima | Total hasta separar |
| Monetización | Directa (planes) | Indirecta y fuera del MVP (modo alojado) | Difícil | Difícil | Directa, como M1 |
| Riesgo técnico | Bajo | Medio-alto: proveedor OIDC, servidores no confiables, protocolo versionado | Alto | Muy alto | Bajo al principio. El riesgo de M2 se pospone, y se suma el de una frontera que no se ejercita |
| Viabilidad para una persona | Alta | Media: dos productos. Los agentes la compensan en parte (S2) | Baja | Muy baja | Alta |
| Reversibilidad | Media: separar después obliga a migrar los datos de las comunidades | Media: el protocolo publicado y los servidores de terceros fijan compromisos. Agregar un modo alojado sigue siendo posible | Baja: manda un protocolo ajeno | Baja | Alta |

## Tensiones

**T1. Caso de estudio frente a validación de la demanda.** M2 paga el costo
de la federación antes de saber si alguien instalará un servidor (S1). Se
acepta porque el caso de estudio pesa más (O1). Se pierde tiempo hasta el
primer usuario. Lo vigilan los disparadores de instancias externas y de
apertura del hub.

**T2. Continuidad frente a frescura del estado de la cuenta.** La sesión
local y el acceso de emergencia mantienen la comunidad abierta durante una
caída, pero con el último estado conocido de la cuenta: una suspensión
reciente puede no llegar. Se acepta. Lo vigila el disparador de incidentes
en modo emergencia. *(2027-01-01)* Con ADR 0006 no hay modo emergencia: la
tensión sigue con `LocalSignIn`, que está siempre disponible y respeta el
último estado conocido (decisión D37 de `docs/roadmap.md`). La vigila la
primera parte de ese disparador (ver su nota).

**T3. Obligaciones sobre los datos frente a servidores no confiables.** El
hub entrega datos personales a servidores que no controla, y no puede
verificar que los borren. Se acepta: el hub limita lo que entrega
(consentimiento y datos mínimos), registra a quién y lo notifica, y cada
comunidad responde por lo que recibe. Lo vigila el disparador de reclamos.

**T4. Independencia frente a emisor fijo.** Las comunidades controlan sus
datos, pero no su identidad: dependen del hub de kumenity (decisión 2). Se
acepta para el MVP. Lo vigila el disparador de la decisión 2.

**T5. Protocolo compatible hacia atrás frente a velocidad de cambio.** Cada
cambio del protocolo tiene que convivir con servidores de comunidad que no
se actualizaron. Eso frena los cambios del hub. Se acepta a cambio de no
romper instalaciones de terceros. Lo vigila el disparador de versiones
antiguas.

## Consecuencias

- **Lo que se gana:**
  - Una identidad global con un estándar (OIDC), que se puede verificar con
    la suite de conformidad.
  - Comunidades dueñas de su membresía y de su contenido, sin que kumenity
    aloje sus datos.
  - Fronteras probadas desde el primer día: entre el hub y las comunidades
    hay una red y un protocolo, no una llamada en proceso.
  - Tokens asimétricos: rotar la clave ya no corta las sesiones, y un
    tercero puede verificar un token sin poder emitirlo.
- **Lo que cuesta:**
  - **Dos productos versionados desde el MVP**, el hub y el servidor de
    comunidad, con dos imágenes, dos ciclos de release y un protocolo con
    compatibilidad hacia atrás.
  - **El hub es un punto de falla para los logins nuevos.** Si cae, nadie
    entra por primera vez a una comunidad ni se registra. La sesión local y
    el acceso de emergencia lo mitigan para quien ya es miembro.
  - **Servidores de terceros no confiables desde el primer usuario.** El hub
    trata cada servidor de comunidad como un cliente hostil posible: valida
    `redirect_uri` contra el dominio verificado, no acepta nada que emita
    una comunidad como identidad ni como sesión (decisión 3, redactada según
    ADR 0005, D10) y le entrega solo los datos consentidos.
  - **El outbox deja de ser opcional.** La propagación de cambios de
    contacto y de bajas (decisión 4) tiene que llegar aunque la comunidad
    esté caída en ese momento: se registra en la misma transacción que el
    cambio y se reintenta. Con eso **se activa el disparador de D32**: la
    entrega del código de verificación pasa a un suscriptor del outbox, y el
    handler del alta deja de reportar el fallo.
  - Un proveedor OIDC que aprobar con la suite de conformidad antes de abrir
    el hub a terceros.
  - Documentación de instalación y operación para quien instala un servidor
    de comunidad (S5), con su propio SMTP para el acceso de emergencia.
    *(2026-12-30)* El respaldo de cada comunidad incluye sus claves de firma
    y de cifrado (ADR 0005, D9).
  - Datos personales con obligaciones nuevas: los consentimientos se
    conservan, y las comunidades borran ante una baja o una revocación. Esto
    activa el disparador de obligaciones legales de ADR 0001.
- **Lo que queda obligado:**
  - Cada token del hub lleva `iss`, `aud` (la comunidad), `kid` y `exp`, y
    está firmado con una clave asimétrica. Lo verifican la batería de
    contrato del servicio de tokens y la suite de conformidad.
  - *(2026-12-30, redactada según ADR 0005, D10)* Ningún endpoint del hub
    acepta como identidad ni como sesión nada que emita una comunidad: lo
    que ella firma (`private_key_jwt`, el JWT ante Rupu) solo la autentica a
    ella. Lo verifican tests HTTP del hub y de Rupu.
  - `apps/hub` y `apps/community` no comparten contextos, solo el kernel, el
    borde y la infraestructura compartida. Hasta que haya un test (ver la
    decisión 7), lo revisa `craft-backend:architecture-reviewer`.
    *(2026-12-31)* Con ADR 0006, son `apps/oasis` y `apps/village`.
  - Cada cambio del protocolo sube su versión y conserva la anterior. Lo
    verifica una batería de contrato del protocolo que corre contra la
    versión actual y la anterior.

### Lo que cambia en ADR 0001 y 0002

Las dos decisiones de persistencia siguen vigentes mientras existan sus
crates: PER-1 exige un ADR de persistencia vigente para cada crate con
driver. Por eso sus cabeceras siguen con «Reemplazado por: ninguno», y cada
uno lleva notas fechadas que apuntan a este ADR.

| ADR | Parte | Qué pasa |
|---|---|---|
| 0001 | La decisión (`iam` en PostgreSQL, en su propia base) | Se mantiene: `iam` es del hub |
| 0001 | Sesiones o tokens de refresco como agregados de `iam` (T1) | **Necesita revisión.** Con OIDC, `iam` suma códigos de autorización (de un solo uso y vida corta), consentimientos, claves de firma y la sesión del hub. Las sesiones de una comunidad viven en el servidor de comunidad, no en `iam` |
| 0001 | Hechos: «no hay consideraciones legales de retención ni de borrado» | **Desactualizado.** La decisión 4 crea obligaciones sobre los consentimientos y el borrado. Se activa su disparador de obligaciones legales |
| 0001 | PER-2: «`communities` solo guarda el `account_id` como `OwnerId`» | **Necesita revisión.** En el hub, `directory` guarda el dueño de la entrada. El servidor de comunidad guarda el `sub` del hub como identidad del miembro |
| 0002 | Todo el contexto `communities` | **Se reemplaza con la reestructuración.** En el hub pasa a ser `directory`. Cuando la reestructuración borre `contexts/communities`, se escriben los ADR de persistencia de `directory` y de `membership`, y 0002 pasa a «Reemplazado» |
| 0002 | `Membership` como tabla de `communities` (clave `(community_id, member_id)`) | **Reemplazado.** La membresía vive en el servidor de comunidad, en su propia base (S4: una comunidad por instalación) |
| 0002 | T1, el descubrimiento de comunidades públicas | Pasa a `directory` |
| 0002 | T2, el contador de miembros; DR3, DR4 y DR7 | Pasan al servidor de comunidad. El hub no conoce las membresías |
| 0002 | S2, membresías en una sola base | **Reemplazado.** Las membresías se reparten entre los servidores de comunidad |
| 0002 | Lo que cruza contextos (baja de la cuenta dueña, nombre del dueño) | **Necesita revisión.** Entre el hub y una comunidad lo lleva el protocolo, con la propagación de la decisión 4, no un evento interno |

## Disparadores de reevaluación

| Señal | Dónde se observa | Umbral | Qué se revisa |
|---|---|---|---|
| Instancias externas activas (S1, O1, T1) | Directorio del hub: servidores registrados por terceros con logins OIDC recientes, por comunidad | Ninguna instancia de un tercero con 10 o más miembros que hayan entrado en los últimos 30 días, **6 meses después de abrir el hub a terceros** | M2 frente a M5 o M1: un modo alojado, o volver a centralizar |
| Apertura del hub (S2, O1) | `docs/roadmap.md`: fecha en que se aprueba la suite de conformidad y se abre el hub | El hub no está abierto a terceros el **2027-12-24** (12 meses desde este ADR) | Si el equipo puede sostener M2. Recortar el MVP o pasar a M5 |
| Demanda de interoperar con el fediverso | Issues y pedidos de comunidades o usuarios (seguir o publicar desde Mastodon u otro servidor ActivityPub) | *(2026-12-30)* Para ActivityPub rige el disparador de ADR 0005: la versión 1.1 es recomendación del W3C, o tres comunidades piden publicar hacia el fediverso. Antes: «3 comunidades distintas lo piden, o una instancia lo pone como condición para adoptar» | ActivityPub (M3 parcial, como traducción de lo público: ADR 0005, D18) y perfiles públicos federados |
| Necesidad de un modo alojado (S4, S5) | Pedidos de comunidades que quieren entrar al directorio sin operar un servidor, y servidores registrados que dejan de responder al hub | 3 comunidades lo piden en 6 meses, o la mitad de los servidores registrados deja de responder durante 30 días | Alojamiento como servicio, y con él S4 (varias comunidades por instalación) y la monetización |
| Otro proveedor de identidad (decisión 2, T4) | Pedidos de comunidades registradas | 2 comunidades piden usar otro proveedor | Aceptar varios emisores, y la regla de aislamiento con más de un emisor |
| Disponibilidad del hub (S3) | Monitoreo de los endpoints OIDC del hub | Disponibilidad mensual < 99,5 %, o una caída de más de 4 horas | La sesión local y el acceso de emergencia: duración de la sesión, réplicas del hub |
| Incidente en modo emergencia (decisión 5, T2) | Reporte de una comunidad o del usuario afectado | Una cuenta suspendida entra por acceso de emergencia, o se usa el modo emergencia sin caída del hub para saltar una suspensión | El riesgo aceptado: acortar la validez del último estado, o quitar el modo activado por el administrador |
| Reclamo sobre datos personales (T3) | Reclamo de un usuario o de una autoridad sobre una comunidad | Uno | Lo que el hub entrega con la membresía, el registro de consentimientos y la exclusión de comunidades del directorio |
| Versiones antiguas del protocolo (T5) | Versión que informa cada servidor de comunidad al hub | Más del 30 % de los servidores activos en una versión con más de 12 meses | La política de compatibilidad: retirar versiones o acompañar las actualizaciones |

*(2026-12-31)* **Con ADR 0006,** el modo emergencia ya no existe (decisión
5). En «Incidente en modo emergencia», la primera parte de la señal (una
cuenta suspendida entra por el login de la village) sigue aplicando a
`LocalSignIn`, y la segunda (usar el modo sin una caída del hub) pierde el
sentido. La fila se revisa con la pregunta abierta sobre
`LastKnownAccountStatus` (ADR 0006, «Pendientes»). *(2027-01-01)* Esa
pregunta se cerró (decisión D37 de `docs/roadmap.md`): una cuenta suspendida
en su último estado conocido no entra por `LocalSignIn`. La fila queda con
la primera parte de la señal.
