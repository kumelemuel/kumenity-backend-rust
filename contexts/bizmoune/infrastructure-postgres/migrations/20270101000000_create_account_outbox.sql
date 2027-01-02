-- El outbox de las cuentas (D48): los eventos de `Account` que el
-- repositorio guarda en la misma transacción que su cuenta, esperando su
-- entrega. Lo lee el despachador del `oasis`, que los entrega al menos una
-- vez.
--
-- `sealed_code` es el código de verificación sellado con AES-256-GCM, con una
-- clave que la base no tiene (`IDENTITY_OUTBOX_KEY`): nunca el código en
-- claro (D24). Existe solo mientras el evento no se procesó: al procesarlo se
-- borra.
--
-- `due_at` es el turno del evento: `NULL`, ya; si no, cuándo vence el plazo
-- de quien lo tomó o cuándo toca el próximo intento. `attempts` cuenta las
-- entregas que fallaron.
CREATE TABLE account_outbox (
    id           BIGINT      GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    account_id   TEXT        NOT NULL REFERENCES accounts (id),
    kind         TEXT        NOT NULL,
    email        TEXT        NOT NULL,
    sealed_code  BYTEA,
    issued_at    TIMESTAMPTZ NOT NULL,
    attempts     INTEGER     NOT NULL DEFAULT 0,
    due_at       TIMESTAMPTZ,
    processed_at TIMESTAMPTZ,
    CONSTRAINT account_outbox_kind_check CHECK (kind IN ('verification_code_issued')),
    CONSTRAINT account_outbox_attempts_check CHECK (attempts >= 0),
    CONSTRAINT account_outbox_sealed_code_check
        CHECK ((processed_at IS NULL) = (sealed_code IS NOT NULL)),
    -- `infinity` o un año de más de 4 cifras no caben en el `OffsetDateTime`
    -- con que el adaptador lee la columna.
    CONSTRAINT account_outbox_issued_at_check
        CHECK (isfinite(issued_at) AND issued_at < '10000-01-01')
);

-- Lo que el despachador busca: lo pendiente, en orden de escritura.
CREATE INDEX account_outbox_pending_idx ON account_outbox (id) WHERE processed_at IS NULL;
