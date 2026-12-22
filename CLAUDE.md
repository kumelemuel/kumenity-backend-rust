# kumenity-backend-rust

Backend Rust con arquitectura hexagonal, adoptada con el harness craft-backend (ai-harness). La adopción terminó el 2026-12-02 (P4). El resumen final, el trabajo pendiente («se hace») y lo aceptado están en `docs/harness-adoption.md`; la historia, en `docs/harness-adoption/archive.md`.

## Roadmap

`docs/roadmap.md` tiene el estado del proyecto: lo hecho con su PR, lo pendiente en orden y las decisiones abiertas. **Cada PR de funcionalidad o de infraestructura actualiza `docs/roadmap.md` en el mismo PR**: mueve lo que cierra a «Hecho», con su número de PR, y ajusta lo pendiente y las decisiones abiertas.

## Push a una rama con PR

Antes de hacer push a una rama que ya tiene PR, `gh pr view <n> --json state`. Si el PR ya está mergeado, no se hace push a esa rama: se abre una rama nueva desde `origin/main` actualizado y un PR nuevo.

## Reglas vigentes de `tools/architecture`

- **La línea base tiene que quedar vacía.** `tools/architecture/baseline.txt` no tiene entradas, y ningún PR de código agrega una: una violación nueva se corrige en el mismo PR que la introduce.
- **La línea base solo crece en una sincronización con el harness.** Va en un PR propio, sin código de producción, con el análisis de cuatro grupos de la línea base vieja frente a la nueva: entradas que se mantienen, las que cambian de clave, las que desaparecen y las nuevas. Cada entrada nueva lleva un ID de inventario. Si una entrada desaparece sin un cambio de formato que lo explique, detente: puede ser un cierre en falso.
- **Una exención la agrega una persona.** Solo el usuario escribe en `tools/architecture/material-exempt.txt`. El agente no agrega exenciones. Puede borrar una cuando el test lo pide.

## Sincronizar con un release nuevo del harness

Con `/craft-backend:adoption sincronizar <tag>`, siguiendo «Cómo sincronizar con un release nuevo del harness» de `docs/harness-adoption.md`: copia fiel de la plantilla, sus divergencias conocidas y las verificaciones antes del PR.

**Costos (solo en las sincronizaciones):** cada sincronización agrega su fila en `docs/harness-adoption/costs.md` con `Tokens: pendiente`, en el mismo PR, hasta que el usuario pase el `/cost` de la sesión.
