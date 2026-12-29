# Visión de producto de kumenity

Qué es kumenity, para quién es y qué no es. Se escribió el 2026-12-28. La
arquitectura sale de ADR 0003
([arquitectura federada](adr/0003-arquitectura-federada.md)) y de ADR 0004
([pilares y gemas](adr/0004-pilares-y-gemas.md)). El estado del
trabajo está en [`docs/roadmap.md`](roadmap.md), y el del código, en
[`docs/project-overview.md`](project-overview.md).

Este documento no toma decisiones nuevas. Si choca con un ADR, manda el ADR.

---

## 1. Propósito

**Que cada comunidad sea dueña de sus datos, de sus reglas y de su forma de
gobierno, sin quedar aislada de las demás.**

Cada comunidad instala y opera su propio servidor, y ahí viven su membresía,
su contenido y sus reglas. Lo que comparten todas es una identidad: una
persona usa la misma cuenta para entrar a todas sus comunidades, y cada
comunidad recibe solo los datos que esa persona consintió.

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

**En el MVP, solo comunidades que instalan y operan su propio servidor.**
Operarlo pide un dominio propio con TLS, un servidor SMTP para el acceso de
emergencia, una base y sus respaldos (supuesto S5 de ADR 0003). Que haya
comunidades dispuestas a hacerlo es una apuesta sin evidencia todavía
(supuesto S1). La vigila el disparador de instancias externas activas.

## 4. Principios

- **Soberanía.** Los datos, el contenido y las reglas de una comunidad viven
  en su propio servidor. El hub no guarda membresías.
- **Autogobierno.** Cada comunidad define su forma de gobierno. El software
  no supone administradores, votaciones ni fundadores dentro de una
  comunidad. ADR 0003 nombra dos roles, y los dos son de operación, no de
  gobierno: el «administrador» que puede activar el modo emergencia es quien
  opera el servidor, y el «dueño» de una entrada del directorio es la cuenta
  que la registró.
- **Lo mínimo necesario.** El hub entrega a cada comunidad solo los datos que
  el usuario consintió (en el MVP, el email), y cada comunidad expone solo lo
  que decide.
- **Una identidad, sin dependencia total.** Una cuenta sirve para todas las
  comunidades. Si el hub cae, una comunidad sigue funcionando para sus
  miembros, con la sesión local y el acceso de emergencia. Los logins nuevos
  y los registros esperan a que el hub vuelva.
- **Honestidad técnica.** El software no puede limitar a quien controla la
  máquina, y la documentación lo dice. Por ejemplo, el acceso de emergencia
  protege a un usuario frente a otros usuarios, pero no frente a una
  comunidad maliciosa, que puede abrir sesiones a voluntad en su propio
  servidor (ADR 0003, decisión 5). Tampoco el hub puede comprobar que una
  comunidad borre los datos que recibió: solo registra que le notificó la
  baja.
- **Código abierto, con los pilares de pago como excepción declarada.** La
  monetización y las licencias siguen abiertas (sección 8), y el MVP no tiene
  ingresos (ADR 0003). Un pilar instalado nunca se apaga por falta de pago ni
  por una caída del hub (ADR 0004, decisión 14).

## 5. Lo que kumenity no es

- Una red social de masas con un feed algorítmico.
- Un negocio de publicidad o de venta de datos.
- Una plataforma donde terceros publican pilares. Solo nosotros publicamos
  pilares, y los libres aceptan contribuciones por PR. Es una decisión
  cerrada (ADR 0004, decisión 1).
- Un servicio que aloja comunidades: no lo hace en el MVP. El alojamiento
  como servicio queda fuera del MVP, con su disparador en ADR 0003.

## 6. Modelo del producto

Dos productos, el hub y el servidor de comunidad, unidos por un protocolo
versionado. Es el modelo M2 de ADR 0003, un hub con satélites. Las
decisiones, las alternativas descartadas y sus disparadores están en
[ADR 0003](adr/0003-arquitectura-federada.md).

### El hub

Nombre provisional, hasta la decisión de nombre. Lo opera kumenity, y tiene
cuatro partes:

- **Identidad global.** El hub es el único proveedor de identidad, un
  proveedor OpenID Connect construido sobre el `iam` de hoy. Usa solo el
  flujo de código de autorización con PKCE, firma los tokens con una clave
  asimétrica con `kid`, y cada token lleva como audiencia la comunidad para
  la que se emitió. Antes de abrirse a comunidades de terceros, aprueba la
  suite de conformidad de la OpenID Foundation (decisión 1).
- **Consentimientos.** Cuando un usuario pide entrar a una comunidad, el hub
  le muestra qué datos recibe esa comunidad y para qué, con un enlace a su
  política de privacidad. El hub guarda el consentimiento, y con él propaga
  a la comunidad los cambios de contacto y las bajas, y le muestra al
  usuario a quién entregó sus datos (decisión 4).
- **Directorio de comunidades.** Cada comunidad se registra con su dominio
  verificado y la URL de su política de privacidad. El directorio
  reemplaza al contexto `communities` de hoy (decisión 7).
- **Catálogo de pilares.** El índice firmado de los pilares que se pueden
  instalar, con los archivos en el registro. Es distinto del directorio de
  comunidades (ADR 0004, decisión 13).

El hub trata cada servidor de comunidad como un cliente que puede ser
hostil: no acepta nada que emita una comunidad (decisión 3, regla de
aislamiento) y le entrega solo los datos consentidos. Es un punto de falla
para los logins nuevos.

### El servidor de comunidad

Lo instala y lo opera cada comunidad. En el MVP, una instalación sirve a una
sola comunidad (supuesto S4). Tiene cuatro partes:

- **Cliente OIDC.** Acepta como emisor solo al hub de kumenity (decisión 2),
  y rechaza un token cuya audiencia no es la suya.
- **Sesión local.** Después del login, la comunidad crea su propia sesión,
  que no depende del hub y sobrevive a su caída (decisión 5).
- **Membresía.** La membresía vive aquí, con los datos de contacto recibidos
  con el consentimiento y el último estado conocido de cada cuenta. Si el
  miembro deja la comunidad o revoca el consentimiento, la comunidad borra
  sus datos (decisión 4).
- **Acceso de emergencia.** Mientras el hub está caído, un miembro entra con
  un código que la comunidad le envía por email (decisión 5).

Estas partes, más la interfaz, la carga de pilares y el reparto de mensajes,
forman el **núcleo**, que siempre está presente. Todo lo demás llega con los
pilares (ADR 0004).

### Pilares y gemas

Lo que una comunidad hace en su servidor (conversar, gobernarse, organizarse,
administrar su economía o cuidar su bienestar) llega en **pilares**. Las
decisiones, las alternativas y sus disparadores están en
[ADR 0004](adr/0004-pilares-y-gemas.md).

- **Un pilar se instala; una gema se activa.** Un pilar agrupa las gemas de un
  ámbito, y es lo que se descarga, se versiona y se instala. Una gema es una
  función que la comunidad activa o desactiva dentro de un pilar instalado.
  Cada gema es exactamente un contexto delimitado (decisión 4).
- **Ningún pilar es obligatorio.** Al inicializar una comunidad se ofrece
  elegir qué pilares instalar, y la elección se puede omitir. El servidor
  funciona solo con el núcleo. Comunicación, Gobernanza y Organización son
  pilares como los demás (decisión 6).
- **Desactivar conserva los datos; desinstalar los borra.** Antes de borrar,
  la gema se desactiva, se ofrece una exportación y un aviso exacto. No se
  borra lo que otra gema instalada necesita (decisiones 5 y 9).
- **Cada comunidad gobierna sus pilares a su manera.** Una gema pregunta al
  núcleo si una acción está permitida, denegada o requiere una decisión, y
  declara sus políticas con un valor por defecto. Gobernanza las cambia sin
  conocer las gemas, y sin ella rigen los valores por defecto. El contrato no
  supone administradores, votaciones ni fundadores (decisión 7).
- **Las gemas no se conocen por dentro.** Se comunican con eventos,
  consultas y órdenes, nunca leyendo los datos de otra (decisiones 3 y 11).
- **Los datos son de la comunidad.** Cada gema guarda los suyos en el
  servidor de la comunidad, los exporta en un formato documentado y borra o
  anonimiza los de una persona que lo pida (decisión 10).
- **Una sola interfaz.** Cada gema describe lo que ofrece y el núcleo lo
  dibuja con un catálogo de componentes. Los pilares no traen su propia
  interfaz (decisión 12).
- **Solo nosotros publicamos pilares**, firmados en la CI. El servidor
  verifica la firma antes de cargar uno, y lo instalado sigue funcionando si
  el hub cae (decisiones 1 y 13).
- **Mientras no se diseñen los roles,** solo el dueño de la comunidad instala
  pilares y activa gemas (decisión 5).

**Criterio de éxito del MVP:** tres pilares, Comunicación, Gobernanza y
Organización, interactúan sin que ninguno conozca a los otros (decisión 16).
Gobernanza cambia cómo se comporta Comunicación: por ejemplo, retirar una
publicación requiere una decisión, la comunidad vota, y la acción se ejecuta
o se descarta. Y Gobernanza decide cómo se comporta Comunicación según las
organizaciones que define Organización: por ejemplo, en un canal solo
publican los miembros de un equipo.

### Comunicación entre comunidades

Se define en el ADR 0005 (pendiente).

## 7. Horizonte

Este documento dice hacia dónde va kumenity, no en qué orden ni cuándo. Lo
hecho, lo pendiente en orden y las decisiones técnicas abiertas están en
[`docs/roadmap.md`](roadmap.md), que se actualiza con cada PR de
funcionalidad o de infraestructura.

## 8. Decisiones de producto abiertas

- **El nombre del hub.** «Hub» es provisional.
- **La comunicación entre comunidades.** Se decide en ADR 0005. El canal
  general entre comunidades queda fuera del MVP, con su disparador en
  ADR 0003.
- **El alcance funcional de cada pilar.** Se define en una sesión propia por
  pilar (ADR 0004, decisión 16): el de Comunicación, antes de construir su
  gema; el de Gobernanza, después de diseñar los roles; el de Organización,
  muy básico, después de Gobernanza.
- **Los roles, los permisos y las formas de gobierno** dentro de una
  comunidad, y los poderes iniciales del dueño. Se diseñan al iniciar la
  etapa 4 del MVP, antes de construir Gobernanza.
- **La monetización.** El MVP no tiene ingresos. ADR 0003 ve la
  monetización de M2 como indirecta y fuera del MVP (modo alojado). ADR 0004
  deja preparada la venta de pilares sin construirla: el índice tiene un
  campo de acceso y la descarga pasa por un punto de autorización que hoy
  siempre permite (decisión 14).
- **Las licencias.** Incluye cómo se declaran los pilares de pago como
  excepción al código abierto. Las de los tres repositorios y las condiciones
  de contribución se eligen juntas, con asesoría legal, antes del primer PR
  externo (ADR 0004, decisión 14).

Las decisiones técnicas abiertas (por ejemplo, EdDSA o RS256, o cómo se
verifica el dominio) están en «Decisiones abiertas» de
[`docs/roadmap.md`](roadmap.md).

## 9. Glosario del lenguaje ubicuo

| Término | Significado |
|---|---|
| Acceso de emergencia | Forma de entrar a una comunidad mientras el hub está caído: la comunidad envía un código por email al dato de contacto que recibió con la membresía. Solo para miembros y solo en modo emergencia, y respeta el último estado conocido de la cuenta. El código se guarda como HMAC-SHA256 con una clave propia de la comunidad, vence y admite un número limitado de intentos (ADR 0003, decisión 5) |
| Acción gobernable | Acción de una gema que, antes de ejecutarse, pide autorización al núcleo. La respuesta es permitido, denegado o «requiere una decisión». Por ejemplo, retirar una publicación (ADR 0004, decisión 7) |
| Activar | Encender una gema de un pilar instalado. Lo contrario de desactivar. Es una operación de la gema, no del pilar |
| Almacenamiento `del_pilar` | Forma de almacenamiento de una gema, la que rige por defecto: un esquema de PostgreSQL dentro de la base de su pilar. La plataforma lo crea, lo migra, lo respalda y lo borra al desinstalar (ADR 0004, decisión 10) |
| Almacenamiento `propio` | Forma de almacenamiento de una gema que usa otro motor, embebido o externo. La gema se encarga de crearlo, migrarlo, respaldarlo y borrarlo, y exige su propio ADR. El servidor lo rechaza hasta que exista la primera gema que lo use (ADR 0004, decisión 10) |
| Audiencia | Destinatario de un token, en el claim `aud`: el `client_id` de la comunidad para la que se emitió. Un token emitido para una comunidad no sirve en otra. El token de hoy (HS256) no la lleva |
| Catálogo de pilares | Lo que el hub ofrece para instalar: el índice firmado de los pilares publicados. No es el directorio de comunidades (ADR 0004, decisión 13) |
| Comunidad | Grupo organizado que corre su propio servidor de comunidad, con su membresía, su contenido y sus reglas. En el hub es una entrada del directorio. En el código de hoy, el agregado `Community` del contexto `communities`: slug único, nombre, visibilidad y dueño |
| Consentimiento | Autorización que da un usuario en el hub, al pedir entrar a una comunidad, para que esa comunidad reciba sus datos de contacto. Nombra la comunidad, los datos y su finalidad, con un enlace a la política de privacidad. Lo guarda el hub. Si el usuario lo revoca, la comunidad borra sus datos |
| Consulta | Mensaje con el que una gema lee datos de otra sin efectos. Es una llamada directa (ADR 0004, decisión 11) |
| Contrato de pilar | Lo que el núcleo ofrece y exige a los pilares: la frontera de ABI de C, los mensajes, la autorización, la configuración y el catálogo de componentes de la interfaz. Tiene su propia versión, distinta de la del protocolo. Es 0.x hasta que los tres pilares del MVP cumplan el criterio de éxito (ADR 0004, decisión 8) |
| Copia local | Dato de otra gema que una gema guarda para no consultarlo cada vez, alimentado por eventos. Siempre se puede reconstruir consultando a su dueño, por ejemplo al activar una gema tarde o al reactivarla (ADR 0004, decisión 11) |
| Cuenta | La identidad de una persona en el hub: username, email, contraseña y estado. En el código, el agregado `Account` del contexto `iam`, con los estados `Registered` (espera el código de verificación) y `Active`. Todavía no hay suspensión ni baja |
| Datos de contacto | Los datos que una comunidad recibe del hub con el consentimiento. En el MVP, solo el email. La comunidad los usa para el acceso de emergencia |
| Desactivar | Apagar una gema sin borrar sus datos. «Desactivar un pilar» apaga todas sus gemas. Si otras gemas dependen de ella, el panel muestra todo lo que se apagará y pide confirmación (ADR 0004, decisiones 5 y 9) |
| Desinstalar | Quitar un pilar de la comunidad. Borra permanentemente los datos de todas sus gemas, con aviso explícito y después de ofrecer una exportación. Está bloqueado mientras otra gema instalada dependa de él. El código sale de memoria al reiniciar (ADR 0004, decisiones 2 y 5) |
| Directorio de comunidades | Registro de las comunidades en el hub: slug, nombre, visibilidad y dueño, más el dominio verificado, la URL de la política de privacidad y el registro del cliente OIDC. Contexto `directory`, que reemplaza a `communities`. No es el catálogo de pilares, que lista pilares y no comunidades |
| Dueño de la comunidad | La cuenta que inicializa la comunidad en su servidor de comunidad. Normalmente es la misma que la registró en el directorio (el dueño de la entrada), pero el software no lo garantiza. **Papel provisional:** hasta que se diseñen los roles, es el único que instala pilares y activa gemas. No es un rol de gobierno (ADR 0004, decisión 5) |
| Emisor | Quien emite y firma un token, en el claim `iss`. El servidor de comunidad solo acepta al hub de kumenity, y no se configura otro |
| Evento | Mensaje con el que una gema informa un hecho a las demás. Viaja por el outbox, y quien lo recibe reconoce los repetidos (ADR 0004, decisión 11) |
| Gema | Unidad de activación dentro de un pilar. Es exactamente un contexto delimitado, con su crate y su esquema. No equivale a una *gem* de Ruby: lo que se distribuye es el pilar, no la gema. Antes se la llamó «módulo», término retirado (ADR 0004, decisión 4) |
| Hub | Servicio central que opera kumenity, con la identidad global, los consentimientos y el directorio de comunidades. No guarda membresías. Nombre provisional |
| Identidad global | Una cuenta del hub que sirve para entrar a todas las comunidades, por OpenID Connect |
| Índice firmado | Lista que publica el hub con cada pilar: nombre, versión, contrato que necesita, dependencias, acceso y huella de cada archivo. Firma la CI, nunca el hub, y el servidor verifica firma y huella antes de cargar (ADR 0004, decisión 13) |
| Instalar | Descargar un pilar del registro, verificarlo, crear su base y migrar sus gemas. Es una operación del pilar. Se ofrece al inicializar la comunidad y después desde el panel (ADR 0004, decisiones 5 y 6) |
| Manifiesto | Lo que declara un pilar sobre sí mismo: sus gemas, la versión del contrato que necesita, las dependencias entre gemas, las capacidades, el almacenamiento de cada gema y sus políticas gobernables. De los manifiestos se calcula la matriz de compatibilidad (ADR 0004, decisión 8) |
| Membresía | Relación entre una cuenta y una comunidad. Vive en el servidor de comunidad, con los datos de contacto y el último estado conocido de la cuenta. El hub no la guarda. Contexto `membership`, sin código todavía |
| Miembro | Cuenta con membresía en una comunidad. El servidor de comunidad la identifica por el `sub` del hub |
| Modo emergencia | Estado del servidor de comunidad en que admite el acceso de emergencia: cuando no puede contactar al hub, o cuando quien lo opera lo activa |
| Núcleo | Parte del servidor de comunidad que siempre está presente: membresía, sesión, interfaz, carga de pilares y reparto de mensajes. No se desactiva (ADR 0004) |
| Orden | Mensaje con el que una gema pide a otra una acción. Viaja por el outbox y el resultado vuelve como evento: es asíncrona porque la acción puede requerir una decisión y tardar días (ADR 0004, decisión 11) |
| Pilar | Unidad de distribución, versión e instalación. Agrupa gemas de un mismo ámbito: comunicación, economía, bienestar, organización, gobernanza. Es una biblioteca nativa que el servidor carga y que solo publicamos nosotros. Ninguno es obligatorio: no hay «pilares de base», término retirado (ADR 0004) |
| Política gobernable | Valor de configuración que una gema declara con un valor por defecto, como «el tope es 100». Sin Gobernanza rige el valor por defecto (ADR 0004, decisión 7) |
| Protocolo (hub y servidor de comunidad) | Contrato entre el hub y los servidores de comunidad: OIDC, el registro en el directorio y la propagación de los cambios de contacto y de las bajas. Versionado desde el inicio y compatible hacia atrás. Es distinto del contrato de pilar, y los dos se versionan por separado: los pilares no hablan con el hub (ADR 0004, decisión 8) |
| Registro de pilares | Donde viven los archivos de los pilares (GHCR). El índice firmado apunta a ellos. No elimina versiones publicadas. No es el registro de una comunidad en el directorio (ADR 0004, decisión 13) |
| «Requiere una decisión» | Tercera respuesta posible del núcleo a una acción gobernable, además de permitido y denegado. La acción espera a que la comunidad decida, según su forma de gobierno, y después se ejecuta o se descarta (ADR 0004, decisión 7) |
| SDK del contrato | Biblioteca con la que se escribe un pilar: implementa su lado de la frontera, la serialización de los mensajes y el outbox sobre PostgreSQL. Vive en el repositorio principal, junto al hub y el servidor (ADR 0004, decisión 13) |
| Servidor de comunidad | El producto que instala y opera cada comunidad, con cliente OIDC, sesión local, membresía y acceso de emergencia. En el MVP, una instalación sirve a una sola comunidad. Está formado por el núcleo, siempre presente, y los pilares que la comunidad instala (ADR 0004) |
| Sesión local | Sesión que crea el servidor de comunidad después del login OIDC. No depende del hub, sobrevive a su caída y solo vale en esa comunidad |
| Último estado conocido | El estado de una cuenta que la comunidad guardó en el último login o en la última propagación del hub. El acceso de emergencia lo respeta: una cuenta suspendida no entra. Una suspensión reciente puede no llegar durante una caída del hub (riesgo aceptado en ADR 0003) |

**Términos retirados** (ADR 0004): «módulo» para una gema, «Sphere» y «pilar
de base». No se usan en código ni en documentos nuevos.
