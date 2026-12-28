# Visión de producto de kumenity

Qué es kumenity, para quién es y qué no es. Se escribió el 2026-12-28. La
arquitectura sale de ADR 0003
([arquitectura federada](adr/0003-arquitectura-federada.md)). El estado del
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
  ingresos (ADR 0003).

## 5. Lo que kumenity no es

- Una red social de masas con un feed algorítmico.
- Un negocio de publicidad o de venta de datos.
- Una plataforma donde terceros publican pilares. Es una decisión cerrada en
  ADR 0004, que está pendiente de escribir.
- Un servicio que aloja comunidades: no lo hace en el MVP. El alojamiento
  como servicio queda fuera del MVP, con su disparador en ADR 0003.

## 6. Modelo del producto

Dos productos, el hub y el servidor de comunidad, unidos por un protocolo
versionado. Es el modelo M2 de ADR 0003, un hub con satélites. Las
decisiones, las alternativas descartadas y sus disparadores están en
[ADR 0003](adr/0003-arquitectura-federada.md).

### El hub

Nombre provisional, hasta la decisión de nombre. Lo opera kumenity, y tiene
tres partes:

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

### Pilares y gemas

Se define en el ADR 0004 (pendiente).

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
- **El alcance funcional de cada pilar.** Depende de ADR 0004.
- **La monetización.** El MVP no tiene ingresos. ADR 0003 ve la
  monetización de M2 como indirecta y fuera del MVP (modo alojado).
- **Las licencias.** Incluye cómo se declaran los pilares de pago como
  excepción al código abierto.

Las decisiones técnicas abiertas (por ejemplo, EdDSA o RS256, o cómo se
verifica el dominio) están en «Decisiones abiertas» de
[`docs/roadmap.md`](roadmap.md).

## 9. Glosario del lenguaje ubicuo

| Término | Significado |
|---|---|
| Acceso de emergencia | Forma de entrar a una comunidad mientras el hub está caído: la comunidad envía un código por email al dato de contacto que recibió con la membresía. Solo para miembros y solo en modo emergencia, y respeta el último estado conocido de la cuenta. El código se guarda como HMAC-SHA256 con una clave propia de la comunidad, vence y admite un número limitado de intentos (ADR 0003, decisión 5) |
| Audiencia | Destinatario de un token, en el claim `aud`: el `client_id` de la comunidad para la que se emitió. Un token emitido para una comunidad no sirve en otra. El token de hoy (HS256) no la lleva |
| Comunidad | Grupo organizado que corre su propio servidor de comunidad, con su membresía, su contenido y sus reglas. En el hub es una entrada del directorio. En el código de hoy, el agregado `Community` del contexto `communities`: slug único, nombre, visibilidad y dueño |
| Consentimiento | Autorización que da un usuario en el hub, al pedir entrar a una comunidad, para que esa comunidad reciba sus datos de contacto. Nombra la comunidad, los datos y su finalidad, con un enlace a la política de privacidad. Lo guarda el hub. Si el usuario lo revoca, la comunidad borra sus datos |
| Cuenta | La identidad de una persona en el hub: username, email, contraseña y estado. En el código, el agregado `Account` del contexto `iam`, con los estados `Registered` (espera el código de verificación) y `Active`. Todavía no hay suspensión ni baja |
| Datos de contacto | Los datos que una comunidad recibe del hub con el consentimiento. En el MVP, solo el email. La comunidad los usa para el acceso de emergencia |
| Directorio de comunidades | Registro de las comunidades en el hub: slug, nombre, visibilidad y dueño, más el dominio verificado, la URL de la política de privacidad y el registro del cliente OIDC. Contexto `directory`, que reemplaza a `communities` |
| Emisor | Quien emite y firma un token, en el claim `iss`. El servidor de comunidad solo acepta al hub de kumenity, y no se configura otro |
| Hub | Servicio central que opera kumenity, con la identidad global, los consentimientos y el directorio de comunidades. No guarda membresías. Nombre provisional |
| Identidad global | Una cuenta del hub que sirve para entrar a todas las comunidades, por OpenID Connect |
| Membresía | Relación entre una cuenta y una comunidad. Vive en el servidor de comunidad, con los datos de contacto y el último estado conocido de la cuenta. El hub no la guarda. Contexto `membership`, sin código todavía |
| Miembro | Cuenta con membresía en una comunidad. El servidor de comunidad la identifica por el `sub` del hub |
| Modo emergencia | Estado del servidor de comunidad en que admite el acceso de emergencia: cuando no puede contactar al hub, o cuando quien lo opera lo activa |
| Protocolo (hub y servidor de comunidad) | Contrato entre el hub y los servidores de comunidad: OIDC, el registro en el directorio y la propagación de los cambios de contacto y de las bajas. Versionado desde el inicio y compatible hacia atrás |
| Servidor de comunidad | El producto que instala y opera cada comunidad, con cliente OIDC, sesión local, membresía y acceso de emergencia. En el MVP, una instalación sirve a una sola comunidad |
| Sesión local | Sesión que crea el servidor de comunidad después del login OIDC. No depende del hub, sobrevive a su caída y solo vale en esa comunidad |
| Último estado conocido | El estado de una cuenta que la comunidad guardó en el último login o en la última propagación del hub. El acceso de emergencia lo respeta: una cuenta suspendida no entra. Una suspensión reciente puede no llegar durante una caída del hub (riesgo aceptado en ADR 0003) |

«Pilar», «gema» y «núcleo» se incorporan con el ADR 0004.
