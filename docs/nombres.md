# Registro de nombres de Meseret

Fuente de verdad de los nombres del producto, de sus servicios, contextos,
componentes, contratos, aplicaciones, repositorios y datos. La decisión, sus
principios y sus alternativas están en
[ADR 0006](adr/0006-nombres.md). Los términos del dominio se explican en el
glosario de [`docs/vision.md`](vision.md#9-glosario-del-lenguaje-ubicuo), y el
origen de los nombres, en
[«El mundo *Origins*»](vision.md#10-el-mundo-origins-y-el-origen-de-los-nombres).

**Cómo se usa.** Un nombre solo entra a este registro después de discutirlo
con el usuario y de que lo confirme (regla de nombres en `CLAUDE.md`). La
columna «Hoy» dice cómo se llama cada pieza en el código o en los documentos
anteriores. Mientras un renombre no esté hecho (ver «Renombres» en
[`docs/roadmap.md`](roadmap.md)), el código sigue con el nombre de «Hoy», y la
documentación técnica que describe ese código también.

Registrado el 2026-12-31. *(2027-01-01)* Se suman el binario y el servicio de
compose de `apps/oasis`, el prefijo de las claves de los límites y el código
de `WrongVerificationCode` (decisión D42 de [`docs/roadmap.md`](roadmap.md)).
*(2027-01-01)* Se suman las variables y la ruta de los tokens asimétricos
(`OASIS_SIGNING_KEYS_DIR`, `OASIS_ACTIVE_SIGNING_KEY_ID`, `OASIS_ISSUER_URL`
y `GET /.well-known/jwks.json`), que eligió el usuario (decisión D47 de
[`docs/roadmap.md`](roadmap.md)).

## Principios

1. **Dominio literal, plataforma en metáfora.** Los pillars, las gemstones y
   todo su interior son literales. Los demás servicios, contextos y
   componentes grandes llevan metáfora.
2. **Dentro de cada contexto, todo es literal:** tipos, estados, casos de
   uso, puertos, adaptadores y tablas.
3. **Los contratos públicos son literales:** rutas, códigos de error,
   variables de entorno y OIDC. No usan la metáfora del contexto, sino su
   función.
4. **Un solo mundo, *Origins*:** el origen de la humanidad, con África como
   su lugar.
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

## Producto

| Hoy | Nombre | Forma en el código |
|---|---|---|
| kumenity | Meseret | `meseret` |

Meseret (መሠረት) significa «fundamento» en ge'ez y amárico. Se pronuncia
«me-se-ret». Es también un nombre de persona común en Etiopía: no es una
palabra inventada ni propia.

- En la documentación vigente, el producto se llama Meseret desde ADR 0006.
  En la historia de los ADR se conserva kumenity.
- El repositorio, la imagen y sus rutas siguen llamándose
  `kumenity-backend-rust` hasta su renombre (trabajo R5 del roadmap).
- No se confunde con `foundation`: Meseret nombra el producto entero, y
  `foundation`, la parte de la village que siempre está presente.

## Estructura

| Hoy | Nombre | Qué es |
|---|---|---|
| hub | `oasis` | Servicio central: identidad, directorio, catálogo y puente |
| servidor de comunidad | `village` | Lo que instala cada comunidad |
| núcleo | `foundation` | Parte de la village que siempre está presente |
| pilar | `pillar` | Unidad que se distribuye, versiona e instala |
| gema | `gemstone` | Unidad que se activa; es un contexto delimitado |

## Contextos y servicios

| Hoy | Nombre | Dónde | Qué hace | Por qué se llama así |
|---|---|---|---|---|
| `iam` | `bizmoune` | oasis | Cuentas, verificación, login, sesión del oasis, tokens y consentimientos; será el proveedor OIDC | Cueva de Marruecos con cuentas de concha de las más antiguas conocidas, posible señal de identidad. Se pronuncia «bizmún» |
| `communities` / `directory` | `amenope` | oasis | Directorio de villages: dominio, claves y dirección de entrega | Por el Onomasticon de Amenope, catálogo egipcio con una sección de poblaciones |
| *(nuevo)* | `footpath` | oasis | Villages de cada persona, con sus solicitudes y estados | El sendero que lleva a cada village |
| `rupu` | `agadir` | oasis, con despliegue propio | Guarda y entrega sobres cifrados sin leerlos | Granero colectivo fortificado, a cargo de un guardián. Lengua: amazigh |
| canal general | `baobab` | oasis, servicio aislado (futuro) | Aloja el canal común a todas las villages | Árbol de reunión. Sin imágenes de rituales, y sin un binario llamado solo `baobab`, porque existe en GNOME |
| `membership` | `ochre` | village | Membresía, datos de contacto y último estado conocido de la cuenta | Pigmento que los investigadores vinculan con la identidad de grupo. Se escribe *ochre*, no *ocher* |
| `access` | `gatehouse` | village | Login con dos entradas y sesión local. Comprueba quién eres y si eres miembro activo; **no decide permisos** | La caseta de entrada. Existe un crate de Rust con ese nombre, dedicado a autorización: no confundir |
| `witral` | `crossroads` | village | Recibe, autoriza, entrega y registra todo mensaje, interno o externo | El cruce de los caminos de adentro y de afuera |

## Componentes

| Hoy | Nombre | Qué hace |
|---|---|---|
| catálogo de pilares | `quarry` | Lista los pillars que se pueden instalar (oasis). La cantera de donde sale la piedra; no guarda los archivos |
| índice firmado | `SignedIndex` | La lista firmada que publica `quarry` |
| registro de pilares (GHCR) | `pillar-registry` | Almacén externo de los archivos |
| punto de autorización | `download-authorization` | Decide si se puede descargar un pillar. No son los permisos de la village |
| cargador | `mason` | Verifica la firma, carga el pillar, ejecuta sus migraciones y maneja su ciclo de vida. El albañil que revisa cada piedra y la levanta |
| interfaz | `mosaic` | Dibuja con un aspecto común lo que describe cada gemstone |
| panel | `pillar-management` | Pantalla para instalar, activar y actualizar pillars |
| catálogo de componentes | `component-catalog` | Componentes de interfaz con significado |
| cliente OIDC | `OidcClient` | En `gatehouse` |
| *(nuevo)* | `OasisSignIn` | En `gatehouse`: entrada desde el oasis |
| acceso de emergencia | `LocalSignIn` | En `gatehouse`: entrada propia y permanente de la village |
| sesión local | `VillageSession` | En `gatehouse` |
| sesión de SSO del hub | `OasisSession` | En `bizmoune` |
| SDK del contrato | `pillar-sdk` | Lo que usa un pillar para hablar con `foundation` |
| protocolo (`protocol/`) | `oasis-protocol` | Contrato versionado entre oasis y village |
| contrato de pilar | `pillar-contract` | Lo que `foundation` ofrece y exige a los pillars |
| contrato de comunicación | `message-contract` | Los mensajes versionados de una gemstone |
| manifiesto | `pillar-manifest` | Lo que un pillar declara sobre sí |

## Pillars y gemstones

| Hoy | Nombre |
|---|---|
| Comunicación | `communication` |
| Gobernanza | `governance` |
| Organización | `organization` (sus grupos internos no se llaman *organizations*) |
| Economía | `economy` |
| Bienestar | `wellbeing` |
| Acuerdos comerciales (gemstone) | `trade-agreements` |

## Mensajería

| Hoy | Nombre | Nota |
|---|---|---|
| sobre | `Envelope` | |
| mensaje dirigido | `DirectedMessage` | No `DirectMessage`, que parece un chat privado |
| publicación | `Publication` | Primitiva de mensajería, no el contenido de `communication` |
| anuncio | `Announcement` | |
| evento | `EventMessage` | Distinto de `DomainEvent` |
| orden | `CommandMessage` | Distinto de los comandos de CQRS |
| consulta | `LocalQuery` | Distinta de las queries de CQRS |
| origen | `MessageOrigin` | |
| conversación | `Correspondence` | `conversation` es un componente de interfaz |
| buzón técnico | `GemstoneOutbox` | |
| outbox general / inbox general | `CrossroadsOutbox` / `CrossroadsInbox` | |
| outbox de eventos del hub | `OasisOutbox` | |
| entrega directa | `DirectDelivery` | |
| dirección de entrega | `DeliveryAddress` | |
| cuarentena | `Quarantine` | |
| capacidad no disponible | `CapabilityUnavailable` | |
| relación | `Relationship` | Entre dos villages |
| sin verificar / verificada | `Unverified` / `Verified` | |
| solicitud de relación | `RelationshipRequest` | |
| solicitada, activa, suspendida, terminada | `Requested`, `Active`, `Suspended`, `Ended` | |
| invitación | `RelationshipInvitation` | |
| bloqueo | `Block` | |
| compromiso externo | `ExternalCommitment` | |
| contraparte retirada | `CounterpartyWithdrawn` | |
| contrato externo | `ExternalContract` | |
| canal / anfitrión | `HostedChannel` / `ChannelHost` | |

## Extensión y gobierno

| Hoy | Nombre |
|---|---|
| instalar / desinstalar un pilar | `install` / `uninstall` |
| activar / desactivar una gema | `activate` / `deactivate` |
| capacidades de una gema | `DeclaredCapabilities` |
| copia local | `LocalCopy` |
| matriz de compatibilidad | `CompatibilityMatrix` |
| política gobernable / acción gobernable | `GovernablePolicy` / `GovernableAction` |
| requiere una decisión | `DecisionRequired` |
| encargado de decidir | `DecisionMaker` |
| dueño de la comunidad | `VillageSteward` (cuida la village en nombre de los demás; el cargo puede pasar a otra persona) |
| pilares libres / pilares privados | `open pillars` / `private pillars` |

## Identidad y comunidad

| Hoy | Nombre | Nota |
|---|---|---|
| cuenta | `Account` | Una sola para todas las villages |
| comunidad | `Village` | En código y documentación técnica. «Comunidad» queda solo para los textos al público |
| entrada del directorio | `VillageEntry` | En `amenope` |
| dueño de la entrada | `Registrant` | La cuenta que inscribió la village; no es el `VillageSteward` |
| membresía / miembro | `Membership` / `Member` | En `ochre` |
| emisor / audiencia | `Issuer` / `Audience` | Términos de OIDC |
| consentimiento | `Consent` | En `bizmoune` |
| datos de contacto | `ContactDetails` | |
| último estado conocido | `LastKnownAccountStatus` | |

## Identificadores de los contratos

| Hoy | Nombre |
|---|---|
| `del_pilar` / `propio` | `pillar_database` / `own_database` |
| `libre` / `requiere_autorizacion` | `open` / `authorization_required` |
| `enviar` | `send` |
| `comercio.acuerdos/1` | `trade-agreements/1` (gemstone y versión, sin el pillar) |
| conversación, votación, lista, detalle, formulario | `conversation`, `vote`, `list`, `detail`, `form` |

## Aplicaciones, repositorios y datos

| Hoy | Nombre |
|---|---|
| paquete `app`, en `apps/server` (futuro `apps/hub`) | `oasis`, en `apps/oasis` |
| binario `app` y servicio `app` de `docker-compose.yml` | `oasis` (R2) |
| `apps/community` | `village`, en `apps/village` |
| *(sin nombre)* binario de rupu | `agadir`, en `apps/agadir` |
| repositorio `kumenity-backend-rust` | `meseret`. Incluirá también los frontends |
| imagen publicada | `meseret-oasis`, `meseret-village` y `meseret-agadir` |
| repositorios de pilares | `meseret-open-pillars` y `meseret-private-pillars` |
| bases `iam`, del núcleo, de witral y de rupu | `bizmoune`, `foundation`, `crossroads` y `agadir` |
| base `communities` | `amenope` |
| bases por pilar | `pillar_<nombre>`, con un esquema por gemstone: `pillar_economy`, esquema `trade_agreements` |
| subdominio de rupu | `envelopes` (literal, porque la dirección es pública) |

Se quedan igual: `kernel`, `edge-http`, `infrastructure-stderr`,
`infrastructure-system`, `infrastructure-uuid` y `architecture`.

## Código interno

Se queda todo lo que ya es literal: los tipos de `Account`, sus casos de uso,
puertos, adaptadores y dobles, el kernel y las rutas `/auth/*`. Cambia lo
siguiente:

| Hoy | Nombre |
|---|---|
| crates `iam-*` | `bizmoune-*` |
| `IamApi`, `IamRateLimits`, `IamAdapters` | `BizmouneApi`, `BizmouneRateLimits`, `BizmouneAdapters` |
| códigos `IAM_*`, `IAM_STORE`, `IAM_DATABASE_URL` | `IDENTITY_*`, `IDENTITY_STORE`, `IDENTITY_DATABASE_URL` |
| `LoginFailed` | `SignInFailed` |
| `InvalidVerification` | `WrongVerificationCode` |
| código `IAM_ACCOUNT_INVALID_VERIFICATION` | `IDENTITY_WRONG_VERIFICATION_CODE` |
| prefijo `iam:` de las claves de los límites de frecuencia | `identity:` |
| `CannotAuthenticate` (solo el error de aplicación) | `AuthenticationNotAllowed` |
| crates `communities-*` | `amenope-*` |
| `CommunitiesApi` | `AmenopeApi` |
| códigos `COMMUNITIES_*`, `COMMUNITIES_STORE`, `COMMUNITIES_DATABASE_URL` | `DIRECTORY_*`, `DIRECTORY_STORE`, `DIRECTORY_DATABASE_URL` |
| códigos `COMMUNITIES_INVALID_COMMUNITY_SLUG`, `COMMUNITIES_INVALID_COMMUNITY_NAME` | `DIRECTORY_INVALID_VILLAGE_SLUG`, `DIRECTORY_INVALID_VILLAGE_NAME` (cambian el prefijo y el sufijo; R4b) |
| `Community` | `VillageEntry` |
| `CommunityId`, `CommunitySlug`, `CommunityName`, `OwnerId` | `VillageId`, `VillageSlug`, `VillageName`, `RegistrantId` |
| `InvalidCommunityName`, `InvalidCommunitySlug`, `InvalidOwnerId` | `InvalidVillageName`, `InvalidVillageSlug`, `InvalidRegistrantId` |
| `CreateCommunity` y sus tipos | `RegisterVillage` y sus tipos |
| `OwnerRejection` | `RegistrantRejection` |
| `CommunityRepository`, `CommunityInsertion`, `CommunitySave` | `VillageEntryRepository`, `VillageEntryInsertion`, `VillageEntrySave` |
| adaptadores `{Tecnología}CommunityAdapter` | `{Tecnología}VillageEntryAdapter` |
| `POST /communities/create` | `POST /villages/register` |
| tabla `communities` | `village_entries` |
| prefijos de las bases de prueba `iam_test_` y `communities_test_` | `bizmoune_test_` (R3b) y `amenope_test_` (R4b) |
| `JWT_SECRET` | ~~Se elimina con los tokens asimétricos~~ *(2027-01-01)* **Eliminada** (D47) |
| *(sin nombre)* directorio de las claves privadas de firma del `oasis` | `OASIS_SIGNING_KEYS_DIR` (D47) |
| *(sin nombre)* `kid` de la clave que firma | `OASIS_ACTIVE_SIGNING_KEY_ID` (D47) |
| *(sin nombre)* `iss` de los tokens (y su `aud` y su `client_id` mientras las villages no sean clientes OIDC) | `OASIS_ISSUER_URL` (D47) |
| *(sin nombre)* ruta del JWKS | `GET /.well-known/jwks.json` (D47) |
| *(sin nombre)* clave que sella los códigos de verificación en el outbox de `bizmoune` | `IDENTITY_OUTBOX_KEY` (D48; prefijo `IDENTITY_*` del contexto, confirmado por el usuario) |
| *(sin nombre)* días que queda en el outbox de `bizmoune` un evento procesado antes de la purga | `IDENTITY_OUTBOX_RETENTION_DAYS` (D49; prefijo `IDENTITY_*` del contexto y la unidad en el nombre, como `RATE_LIMIT_*_PER_MINUTE`; confirmado por el usuario) |

`JWT_EXPIRATION_TIME` se queda con su nombre (D47): cambiarlo no entraba en
el alcance de los tokens asimétricos.

Las migraciones ya aplicadas no se renombran ni se editan.

## Términos que se eliminan

| Término | Motivo |
|---|---|
| modo emergencia | El login de la village es permanente |
| camino síncrono | `LocalQuery` ya lo explica |
| identidad global | `Account` ya es una sola |
| `Community` como agregado | Lo reemplaza `VillageEntry` |

Siguen retirados los de ADR 0004: «módulo» para una gemstone, «Sphere» y
«pilar de base».

## Sin nombre todavía

No se inventan: se discuten con el usuario antes de usarlos (ver
«Pendientes» en [ADR 0006](adr/0006-nombres.md#pendientes)).
