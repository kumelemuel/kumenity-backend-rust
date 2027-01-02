-- Un evento del outbox que no se puede leer se aparta (D49, pendientes de D48):
-- `set_aside_at` dice cuándo, y `set_aside_cause`, por qué, sin el dato. No
-- se vuelve a tomar, su código sellado se borra y la purga no lo borra: queda
-- para una persona.
--
-- `processed_at` deja de ser `now()` de la base: lo escribe el adaptador con
-- el reloj de la aplicación, el mismo con que se purga.
ALTER TABLE account_outbox
    ADD COLUMN set_aside_at    TIMESTAMPTZ,
    ADD COLUMN set_aside_cause TEXT,
    ADD CONSTRAINT account_outbox_set_aside_check
        CHECK ((set_aside_at IS NULL) = (set_aside_cause IS NULL)),
    -- Procesado o apartado, no los dos.
    ADD CONSTRAINT account_outbox_settled_check
        CHECK (processed_at IS NULL OR set_aside_at IS NULL),
    -- El código sellado existe solo mientras el evento está pendiente.
    DROP CONSTRAINT account_outbox_sealed_code_check,
    ADD CONSTRAINT account_outbox_sealed_code_check
        CHECK ((processed_at IS NULL AND set_aside_at IS NULL) = (sealed_code IS NOT NULL));

-- Lo que el despachador busca: lo pendiente, en orden de escritura.
DROP INDEX account_outbox_pending_idx;
CREATE INDEX account_outbox_pending_idx ON account_outbox (id)
    WHERE processed_at IS NULL AND set_aside_at IS NULL;

-- Lo que la purga busca: lo procesado, por su momento.
CREATE INDEX account_outbox_processed_idx ON account_outbox (processed_at)
    WHERE processed_at IS NOT NULL;
