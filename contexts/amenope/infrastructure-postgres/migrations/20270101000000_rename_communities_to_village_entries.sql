-- R4b (ADR 0006): la tabla `communities` pasa a `village_entries`, y sus
-- restricciones, al nombre nuevo. Solo avanza: las migraciones aplicadas no se
-- editan, y las filas quedan como estaban. El adaptador traduce la violación
-- de `village_entries_slug_key` a `VillageEntryInsertion::SlugTaken` (PER-3):
-- renombrar la restricción única renombra también su índice.
ALTER TABLE communities RENAME TO village_entries;
ALTER TABLE village_entries RENAME CONSTRAINT communities_pkey TO village_entries_pkey;
ALTER TABLE village_entries RENAME CONSTRAINT communities_slug_key TO village_entries_slug_key;
ALTER TABLE village_entries RENAME CONSTRAINT communities_version_check TO village_entries_version_check;
