# Prueba de JOSE en Rust (punto 12, paso 1)

| Campo | Valor |
|---|---|
| Fecha | 2027-01-01 |
| Alcance | ADR 0005, D6, D7, D8 y T9; `docs/roadmap.md`, punto 5 y punto 12 (paso 1); D41 |
| Código | Repositorio aparte, fuera del workspace: `~/Development/jose-spike`, commit `b5037c3` (local, sin publicar) |
| Cambia el producto | No. Este informe es solo documentación |

> *(2027-01-01)* **Decisiones tomadas** (D43 a D46 de
> [`docs/roadmap.md`](../roadmap.md)): el juego y el ajuste de D8 se
> adoptan como se recomiendan aquí. **Los tokens se apartan de la
> recomendación:** lo que firma el `oasis` (ID tokens y tokens de acceso) va
> en `RS256`, por OpenID Connect Core 1.0, §15.1, Discovery 1.0, §3, y RFC
> 9068, §2.1, y lo que firma la village (`private_key_jwt` y sobres), en
> `EdDSA`. Las bibliotecas, como aquí: `jsonwebtoken` y josekit sobre
> aws-lc-rs. El resto del informe queda como se escribió.

El encargo citaba la prueba como «12.1 del roadmap, C15». El punto 12,
paso 1, existe. **«C15» no aparece en ningún documento del repositorio**, así
que este informe no lo relaciona con nada.

## Resumen y recomendaciones

Las cuatro cosas que pedía la prueba funcionan con **josekit 0.11.1**, sin
criptografía propia. Agadir separa las entradas con JSON y nada más: no
necesita biblioteca JOSE ni claves. El tamaño medido confirma T9: **29,0 KB
por publicación con 100 destinatarios y 8,1 KB por JWE aplanado**.

1. **Juego de algoritmos de los sobres, versión 1:**
   - firma interna (JWS compacto): `EdDSA` con Ed25519;
   - gestión de clave (JWE): `ECDH-ES+A256KW` con X25519, un `epk` efímero por destinatario;
   - cifrado del contenido: `A256GCM`;
   - sin `zip`, sin cabecera compartida no protegida y con `cty: "JWT"`.

   **Ajuste que se propone a D8:** como el juego es fijo, `alg` y `enc` son
   iguales para todos los destinatarios. Pueden ir en la cabecera protegida
   común, y por destinatario quedarían solo `kid` y `epk`. Así agadir no
   puede cambiar el `alg` de una entrada, y cada entrada pesa 23 B menos.
   josekit lo admite, y es la única forma que acepta jose-rs. La decisión es
   del usuario y, si se toma, va como nota en ADR 0005, D8. Este PR no la
   toma.
2. **Tokens del `oasis`: EdDSA (Ed25519).** Es la misma familia de claves que
   los sobres y la firma de la village (D9). `jsonwebtoken` 9 ya lo soporta y
   la interoperabilidad con josekit está comprobada. Los tokens y las firmas
   son pequeños (213 B un token de prueba, frente a unos 300 B más con
   RS256). **Salvedad:** OpenID Connect obliga al proveedor a soportar `RS256`
   para los ID tokens (ver «Tokens»). Si `bizmoune` tiene que ser un proveedor
   OIDC conforme ante clientes de terceros, los ID tokens suman `RS256` como
   segundo algoritmo. Sería la misma biblioteca, no otra pila.
3. **Una sola familia de algoritmos y un solo proveedor criptográfico, con dos
   bibliotecas JOSE, cada una en su papel:**
   - `jsonwebtoken`, actualizado a la 12 con el backend `aws_lc_rs`, para los
     JWT de `bizmoune` y `gatehouse`: es la biblioteca más revisada y la que
     valida los claims;
   - josekit 0.11, con el backend `aws-lc-rs`, solo en `crossroads`, para los
     sobres, porque es la única de las candidatas que cifra para varios
     destinatarios con ECDH.

   Las dos comparten aws-lc-rs en el mismo binario, sin `openssl` ni una
   segunda copia de aws-lc (comprobado). Lo que D41 quería evitar, dos
   familias de algoritmos o de curvas, no ocurre: todo es Ed25519 o X25519.
   La alternativa, josekit para todo, se descarta: pondría la verificación de
   tokens, que es el camino más expuesto del `oasis`, en la biblioteca menos
   revisada.

## Candidatos

Versiones y datos de crates.io y GitHub consultados el 2027-01-01.

| Criterio | **josekit 0.11.1** | **jose-rs 0.14.0** | jwt-simple 0.15.6 | picky 7.0.1 | biscuit 0.8.0 | jsonwebtoken (9 en el proyecto; 12.0.0 actual) |
|---|---|---|---|---|---|---|
| Descargas (total / recientes) | 4,8 M / 0,8 M | 22 k / 20 k | 8,4 M / 1,8 M | 3,2 M / 0,9 M | 6,8 M / 0,5 M | 299 M / 96 M |
| Mantenimiento | Activo: 0.11.1 el 2026-11-28; 13 contribuidores, 96 estrellas, 13 issues abiertos | Activo pero joven: primera versión el 2026-04-02, 20 versiones, 2 contribuidores, 4 estrellas | Activo | Activo (Devolutions) | Última versión el 2026-04-05 | Activo: 96 contribuidores |
| Auditorías conocidas | Ninguna encontrada (ver «Lo que no se pudo comprobar») | Ninguna encontrada; tiene 27 ADR de seguridad propios | No revisadas | No revisadas | No revisadas | Ninguna encontrada |
| Avisos en RustSec | Ninguno | Ninguno | — | — | — | Ninguno |
| Backend criptográfico | OpenSSL (por defecto) o aws-lc-rs (desde la 0.11.0, del 2026-11-26) | RustCrypto, a través de `kryptering` | RustCrypto y otros | RustCrypto | ring | ring (9); aws-lc-rs o RustCrypto (10 en adelante) |
| JWS | Sí (compacto, aplanado y general) | Sí (compacto, aplanado y general) | Sí | Sí | Sí | Sí (solo compacto, JWT) |
| JWE | Compacto, aplanado y general | Compacto, aplanado y general | Solo compacto | Solo compacto | Solo compacto; sin ECDH-ES implementado | No |
| **JWE general con ECDH-ES+AxxxKW** | **Sí**, con `epk` por destinatario | **No, por diseño** (su ADR 0018): rechaza un `epk` en la cabecera no protegida | No | No | No | No |
| Tope de destinatarios | Ninguno | **32** (`MAX_RECIPIENTS`) | — | — | — | — |
| Convive con `jsonwebtoken` | Sí: tokens EdDSA cruzados en los dos sentidos; con la 12 comparten aws-lc-rs | Sí, pero suma toda la pila RustCrypto | — | — | — | — |

jwt-simple, picky y biscuit se descartaron leyendo su código: ninguna cifra
para varios destinatarios. Solo josekit y jose-rs se probaron en ejecución.

## Lo que demostró la prueba

El programa `josekit_envelope` hace lo que hará una publicación de D6:

1. **Firmar y cifrar.** Firma un JWS compacto EdDSA sobre unos claims que
   incluyen `aud` (el canal), `iss`, `jti`, `contract`, `type`, `seq` y un
   cuerpo de 4.096 B de texto. Después lo cifra en un JWE general (RFC 7516,
   §7.2.1) para 100 destinatarios X25519. La cabecera protegida común lleva
   `enc` y `cty`. Cada destinatario lleva `alg`, `kid` y `epk`, y josekit
   genera un `epk` distinto para cada uno. Una entrada real:

   ```json
   {"header":{"alg":"ECDH-ES+A256KW","kid":"enc-v000","epk":{"kty":"OKP","crv":"X25519","x":"ZSkTO2al…"}},"encrypted_key":"Y6s1v8dm…"}
   ```

2. **Separar y aplanar, como agadir.** Se quita `recipients` del JWE general y
   queda el cuerpo común (`protected`, `iv`, `ciphertext` y `tag`). Para un
   destinatario se le suman su `header` y su `encrypted_key` (RFC 7516,
   §7.2.2). Son unas veinte líneas con `serde_json`, sin claves ni
   criptografía, y no cambian la cabecera protegida, que es lo autenticado.
3. **Descifrar y verificar.** El destinatario 50 descifra su JWE aplanado con
   `jwe::deserialize_json`, verifica el JWS con un verificador fijado a
   `EdDSA` y comprueba que `aud` es el canal. La clave de otro destinatario no
   abre esa entrada.
4. **Rechazar lo que está fuera del juego.** Con cada cambio, el sobre se
   rechaza:

   | Cambio | Comprobación propia del juego | josekit |
   |---|---|---|
   | `alg` de la entrada: `ECDH-ES+A128KW`, `ECDH-ES`, `RSA1_5`, `A256KW`, `dir`, `none` | Rechaza: «alg fuera del juego» | Rechaza: el descifrador está fijado a `ECDH-ES+A256KW` |
   | `enc` de la protegida: `A128GCM`, `A256CBC-HS512` | Rechaza: «enc fuera del juego» | Rechaza, **pero solo porque no coincide el tamaño de la clave** |
   | `epk` cambiado por otro punto válido | Pasa (el juego es correcto) | Rechaza: falla el desenvolvimiento de la clave |
   | `epk` de orden bajo (el punto cero de X25519) | Pasa | Rechaza, con los backends OpenSSL 4.1.1 y aws-lc-rs |
   | JWS interno firmado con `HS256` dentro de un sobre válido | — | Rechaza: «The JWS alg header claim is not EdDSA» |

   **Conclusión:** el descifrador de josekit fija `alg`, pero no `enc`. Sin
   una comprobación propia, un `enc` cambiado por otro del mismo tamaño de
   clave llegaría a intentarse, aunque lo frenaría el `tag` (la cabecera
   protegida es el AAD). La regla de D8 («quien recibe rechaza cualquier
   `alg` o `enc` fuera del juego») necesita entonces su propia comprobación
   antes de descifrar, como `check_suite` en la prueba. La batería de
   contrato del sobre (punto 12, paso 4) tiene que cubrir estos casos.

Los dos backends de josekit (OpenSSL y aws-lc-rs) dan el mismo resultado.
La ejecución completa, con la generación de 101 pares de claves, tarda 24 ms
con OpenSSL y 14 ms con aws-lc-rs en la máquina de desarrollo. Es una medida
orientativa, no un benchmark.

**jose-rs**, en el programa `josers_envelope`:

- rechaza `ECDH-ES+A256KW` con dos destinatarios: «needs one epk value per
  recipient, and RFC 7516 gives a recipient element no protected header of
  its own to carry it in»;
- rechaza 100 destinatarios con cualquier algoritmo: «this crate's bound is
  32»;
- con `RSA-OAEP-256` y 32 destinatarios, cifra, aplana y descifra. El
  aplanado de agadir, hecho solo con JSON, lo acepta, y el JWS EdDSA se
  verifica. Pone `alg` en la cabecera protegida, y cambiar el `alg` de una
  entrada se rechaza por duplicado;
- no descifra un JWE aplanado de josekit con ECDH-ES+A256KW, porque lleva el
  `epk` en la cabecera no protegida.

Su argumento (ADR 0018 de jose-rs) es de política, no un fallo de
seguridad. Un `epk` cambiado da otra clave de envoltura, y el
desenvolvimiento falla (comprobado arriba). Aun así, prefiere no derivar
claves de valores sin autenticar. La forma que usa josekit es la del
ejemplo de RFC 7520, §5.13. Para los sobres, jose-rs obligaría a usar RSA y a
partir cada publicación en lotes de 32.

## Tamaño con un cuerpo de 4 KB y 100 destinatarios

Medido con josekit. Los bytes son los del JSON serializado.

| Medida | T9 (estimado) | X25519, `alg` por destinatario (D8 tal cual) | X25519, `alg` protegido (ajuste propuesto) | P-256, `alg` por destinatario |
|---|---|---|---|---|
| JWS interno | ~5,7 KB | 5.853 B | 5.853 B | 5.853 B |
| Cuerpo común del JWE | ~7,8 KB | 7.930 B | 7.961 B | 7.930 B |
| Entrada por destinatario | ~225 B (150 a 250) | 210 B | 187 B | 258 B |
| JWE general, 100 destinatarios | ~30 KB (23 a 33) | **29.045 B** | 26.776 B | 33.845 B |
| Lo que guarda agadir (cuerpo + entradas) | — | 28.930 B | 26.661 B | 33.730 B |
| JWE aplanado para uno | ~8 KB | **8.139 B** | 8.147 B | 8.187 B |

Con jose-rs y RSA-OAEP-256 (RSA de 2048 bits), cada entrada pesa 390 B y
harían falta 4 lotes: unos 70,8 KB por publicación.

Los totales diarios de T9, con S1 (10.000 publicaciones y 1.000.000 de
entregas al día) y el juego recomendado tal como está hoy D8:

| Concepto | T9 | Medido |
|---|---|---|
| Subida y almacenamiento al día | ~300 MB | ~289 MB |
| Peor caso, 30 días sin acuses | ~9 GB | ~8,7 GB |
| Bajada al día, JWE completo a cada uno | ~30 GB | ~29 GB |
| Bajada al día, solo la entrada propia (D6) | ~8 GB | ~8,1 GB |

**T9 se confirma.** Sus cifras siguen valiendo con el juego recomendado. Con
el ajuste de `alg` protegido, la subida baja un 8 % y la bajada no cambia,
porque la domina el cuerpo. P-256 costaría un 16 % más por publicación.

## Tokens: EdDSA o RS256

| Criterio | EdDSA (Ed25519) | RS256 |
|---|---|---|
| Misma familia que los sobres y la clave de firma de la village (D9) | Sí | No: sumaría RSA solo para los tokens |
| `jsonwebtoken` 9 y 12 | Sí (comprobado con la 9 y la 12) | Sí |
| Tamaño de la firma y de la clave | 64 B y 32 B | 256 B y 256 B (RSA de 2048 bits) |
| Generar la clave en cada village sin intervención (D9) | Inmediato | Lento y con más formas de fallar |
| OpenID Connect | Permitido | **Obligatorio para el proveedor** |

OpenID Connect Core 1.0, §15.1, obliga al proveedor a firmar ID tokens con
`RS256`. Discovery 1.0 exige que `id_token_signing_alg_values_supported`
incluya `RS256`. Los clientes de `bizmoune` son las villages, que son
software propio y pueden pedir EdDSA. La obligación importa si se quiere la
certificación OIDC o clientes de terceros. La recomendación es **EdDSA para
todos los tokens**, y `RS256` solo para los ID tokens el día que eso haga
falta, con `jsonwebtoken` y una segunda clave en el mismo JWKS. Queda para
cuando se construya OIDC (ADR 0003, decisión 1). Este punto viene de la
especificación y no se probó en código.

## Una pila o dos

| Opción | A favor | En contra |
|---|---|---|
| **`jsonwebtoken` 12 para los JWT y josekit para los sobres, los dos sobre aws-lc-rs (recomendada)** | Cada biblioteca hace lo que mejor cubre. Los tokens quedan en la biblioteca más revisada. Un solo proveedor criptográfico y una sola familia de claves | Dos API JOSE que aprender. Pasar de `jsonwebtoken` 9 a 12 es un cambio aparte, y desde la 10 hay que elegir el backend |
| josekit para todo | Una sola biblioteca | La verificación de tokens pasa a una biblioteca con 13 contribuidores y sin auditoría conocida. El backend aws-lc-rs tiene cinco semanas |
| `jsonwebtoken` 9 (ring) más josekit con OpenSSL | No cambia `jsonwebtoken` | Dos proveedores criptográficos en el binario: ring, que ya traen `jsonwebtoken` y `rustls`, y OpenSSL. La imagen necesitaría `libssl` o `openssl/vendored` |
| jose-rs para los sobres | Puro Rust, con política de seguridad estricta y documentada | No hace ECDH multidestinatario y tiene tope de 32. Obligaría a RSA y a lotes, y es muy joven |

Hoy el workspace trae `ring` por dos caminos: `jsonwebtoken` 9 y `rustls`,
a través de `lettre`. Pasar `jsonwebtoken` a aws-lc-rs no quita `ring` del
binario mientras `lettre` use `rustls` con `ring`. Para eso habría que
configurar el proveedor de `rustls` en `lettre`, y eso no se comprobó.

## Lo que no se pudo comprobar

- **«C15».** No aparece en el repositorio, y no sé a qué se refiere.
- **Auditorías.** No encontré auditorías públicas de josekit, jose-rs ni
  `jsonwebtoken`. Solo revisé RustSec, los README y los repositorios; no hice
  una búsqueda amplia. Tampoco comprobé en esta sesión las certificaciones de
  AWS-LC (FIPS 140-3) ni la auditoría de NCC a `aes-gcm` de RustCrypto; las
  cito de memoria. En RustSec no hay avisos contra josekit, jose-rs ni
  `jsonwebtoken`. Las versiones que fijó la prueba (`curve25519-dalek`
  5.1.1, `aws-lc-sys` 0.48.0 y `rsa` 0.10.0) ya incluyen los parches de los
  avisos conocidos, incluido RUSTSEC-2026-0620 (AVX-512 en
  `curve25519-dalek`, del 2026-11-29).
- **La imagen Docker.** No construí la imagen con aws-lc-sys. Compila en la
  máquina de desarrollo, con gcc; el `Dockerfile` trae `gcc` y `libc6-dev`,
  pero no está probado. La construcción local de la imagen falla hoy por
  GPG, así que esto lo tendría que comprobar la CI.
- **La toolchain del proyecto.** La prueba usó la toolchain del sistema
  (cargo 1.102 nightly), no la de `rust-toolchain.toml`.
- **Interoperabilidad con otros lenguajes** (por ejemplo, `jose` de panva
  en Node). Según el ADR 0018 de jose-rs, panva emite la misma forma que
  josekit, pero no lo probé.
- **La conformidad OIDC** con EdDSA y RS256 sale de la especificación, no
  de una prueba.
- **Rendimiento a escala, tiempo constante y uso de memoria.** Solo medí el
  tiempo de una ejecución.
- **Firmar la clave de cifrado con la de firma (D9).** Es un JWS sobre el
  JWK de X25519. Es trivial con las dos bibliotecas, pero no está en la
  prueba.

## Cómo reproducirlo

En `~/Development/jose-spike` (paquete propio, sin relación con el
workspace):

```sh
cargo run --release --bin josekit_envelope 100                  # josekit con OpenSSL
cargo run --release --no-default-features --features awslc \
    --bin josekit_envelope 100                                   # josekit con aws-lc-rs
CURVE=p256 cargo run --release --bin josekit_envelope 100       # tamaño con P-256
ALG_IN=protected cargo run --release --bin josekit_envelope 100 # alg en la protegida
cargo run --release --bin josers_envelope 100                   # jose-rs
cargo run --release --bin interop                               # jsonwebtoken 9 ⇄ josekit ⇄ jose-rs
(cd coexist && cargo run --release)                             # jsonwebtoken 12 y josekit sobre aws-lc-rs
```

El repositorio no está publicado. Si hace falta que quede accesible, se
publica aparte.
