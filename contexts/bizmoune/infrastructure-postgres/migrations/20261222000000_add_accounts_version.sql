-- Concurrencia optimista en `save` (D26). `version` es la versión con la que
-- se guardó la cuenta: un alta nace con 0 y cada `save` que gana la sube en 1.
-- `save` solo actualiza la fila si la versión del agregado sigue siendo esta.
-- Las filas que ya existían quedan en 0.
ALTER TABLE accounts
    ADD COLUMN version BIGINT NOT NULL DEFAULT 0,
    ADD CONSTRAINT accounts_version_check CHECK (version >= 0);
