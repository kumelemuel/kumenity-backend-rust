# kumenity-backend-rust

Backend de **Meseret** (el producto se llamaba kumenity; el repositorio conserva su nombre hasta el renombre R5 del roadmap). Backend Rust con arquitectura hexagonal, adoptada con el harness craft-backend (ai-harness). La adopción terminó el 2026-12-02 (P4). El resumen final, el trabajo pendiente («se hace») y lo aceptado están en `docs/harness-adoption.md`; la historia, en `docs/harness-adoption/archive.md`.

## Roadmap

`docs/roadmap.md` tiene el estado del proyecto: lo hecho con su PR, lo pendiente en orden y las decisiones abiertas. **Cada PR de funcionalidad o de infraestructura actualiza `docs/roadmap.md` en el mismo PR**: mueve lo que cierra a «Hecho», con su número de PR, y ajusta lo pendiente y las decisiones abiertas.

## Nombres

**Ningún elemento técnico ni contexto delimitado se crea sin discutir antes su nombre con el usuario.** Aplica a servicios, aplicaciones, binarios, crates, contextos, pillars, gemstones, componentes, bases de datos, contratos y prefijos de rutas, errores o variables. También aplica a los nombres que aparecen primero en un ADR, en la visión o en el roadmap. No aplica a tipos, puertos, adaptadores ni tablas dentro de un contexto existente: esos son literales y siguen el harness.

Antes de crear uno: revisa `docs/nombres.md`, propón alternativas con pros y contras según los principios de ADR 0006, recomienda una y espera la confirmación. Un nombre solo se agrega a `docs/nombres.md` después de confirmarlo.

La fuente de verdad es `docs/nombres.md`; los principios y las alternativas, ADR 0006. En la prosa, cada elemento se llama por su nombre en inglés («la `village`»). El código usa los nombres antiguos hasta que se hagan los renombres R1 a R5 de `docs/roadmap.md`.

Mapa breve (una línea por nombre; «hoy» es el nombre en el código):

- **Meseret** (`meseret`): el producto entero. No es `foundation`.
- **`oasis`**: el servicio central (`apps/oasis`, paquete `oasis`).
  - `bizmoune`: cuentas, login, sesión del oasis, tokens y consentimientos; será el proveedor OIDC (`contexts/bizmoune`, crates `bizmoune-*`, base `bizmoune`, códigos y variables `IDENTITY_*`).
  - `amenope`: directorio de villages (`contexts/amenope`, crates `amenope-*`; hasta R4b, la ruta `/communities/create`, los códigos y variables `COMMUNITIES_*`, la tabla y la base `communities`).
  - `footpath`: villages de cada persona, con sus solicitudes y estados (sin código).
  - `quarry`: catálogo de pillars, con el `SignedIndex` (sin código).
  - `agadir`: guarda y entrega sobres cifrados sin leerlos; despliegue propio en `apps/agadir` (antes `rupu`; sin código).
  - `baobab`: canal común a todas las villages, servicio aislado (futuro).
- **`village`**: lo que instala cada comunidad (`apps/village`; sin código).
  - `foundation`: la parte siempre presente: `gatehouse`, `ochre`, `crossroads`, `mosaic` y `mason`.
  - `gatehouse`: login con dos entradas (`OasisSignIn`, `LocalSignIn`) y sesión local; no decide permisos (antes `access`).
  - `ochre`: membresía, datos de contacto y último estado conocido (antes `membership`).
  - `crossroads`: recibe, autoriza, entrega y registra todo mensaje (antes `witral`).
  - `mason`: verifica, carga y migra los pillars. `mosaic`: la interfaz.
- **`pillar`** se instala; **`gemstone`** se activa y es un contexto delimitado.

## Push a una rama con PR

Antes de hacer push a una rama que ya tiene PR, `gh pr view <n> --json state`. Si el PR ya está mergeado, no se hace push a esa rama: se abre una rama nueva desde `origin/main` actualizado y un PR nuevo.

## Reglas vigentes de `tools/architecture`

- **La línea base tiene que quedar vacía.** `tools/architecture/baseline.txt` no tiene entradas, y ningún PR de código agrega una: una violación nueva se corrige en el mismo PR que la introduce.
- **La línea base solo crece en una sincronización con el harness.** Va en un PR propio, sin código de producción, con el análisis de cuatro grupos de la línea base vieja frente a la nueva: entradas que se mantienen, las que cambian de clave, las que desaparecen y las nuevas. Cada entrada nueva lleva un ID de inventario. Si una entrada desaparece sin un cambio de formato que lo explique, detente: puede ser un cierre en falso.
- **Una exención la agrega una persona.** Solo el usuario escribe en `tools/architecture/material-exempt.txt`. El agente no agrega exenciones. Puede borrar una cuando el test lo pide.

## Sincronizar con un release nuevo del harness

Con `/craft-backend:adoption sincronizar <tag>`, siguiendo «Cómo sincronizar con un release nuevo del harness» de `docs/harness-adoption.md`: copia fiel de la plantilla, sus divergencias conocidas y las verificaciones antes del PR.

**Costos (solo en las sincronizaciones):** cada sincronización agrega su fila en `docs/harness-adoption/costs.md` con `Tokens: pendiente`, en el mismo PR, hasta que el usuario pase el `/cost` de la sesión.
