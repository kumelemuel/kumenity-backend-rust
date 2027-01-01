-- El código de verificación se guarda con HMAC-SHA256 (D24), con su momento de
-- emisión (vence a los 30 minutos) y sus intentos fallidos (D25: 5 por código).
-- Reemplaza la columna del código en claro.
--
-- `code_digest` son los 32 bytes del HMAC, calculado fuera de la base con una
-- clave que la base no tiene (`VERIFICATION_CODE_KEY`). Las tres columnas
-- existen juntas, y solo mientras la cuenta está `registered`.
ALTER TABLE accounts
    ADD COLUMN code_digest          BYTEA,
    ADD COLUMN code_issued_at       TIMESTAMPTZ,
    ADD COLUMN code_failed_attempts SMALLINT;

-- Un código guardado en claro no se puede pasar a HMAC aquí (la clave no está
-- en la base): se invalida. Queda vencido (emitido en 1970) y agotado, con un
-- digest que ningún código da, y el usuario pide un reenvío. No hay usuarios
-- reales: vaciar las bases de desarrollo también sirve.
UPDATE accounts
SET code_digest          = decode(repeat('00', 32), 'hex'),
    code_issued_at       = 'epoch',
    code_failed_attempts = 5
WHERE status = 'registered';

ALTER TABLE accounts
    DROP CONSTRAINT accounts_verification_code_check,
    DROP COLUMN verification_code,
    ADD CONSTRAINT accounts_pending_code_check CHECK (
        (status = 'registered') = (code_digest IS NOT NULL)
        AND (code_digest IS NULL) = (code_issued_at IS NULL)
        AND (code_digest IS NULL) = (code_failed_attempts IS NULL)
    ),
    ADD CONSTRAINT accounts_code_digest_check CHECK (octet_length(code_digest) = 32),
    -- `infinity` o un año de más de 4 cifras no caben en el `OffsetDateTime`
    -- con que el adaptador lee la columna.
    ADD CONSTRAINT accounts_code_issued_at_check
        CHECK (isfinite(code_issued_at) AND code_issued_at < '10000-01-01'),
    ADD CONSTRAINT accounts_code_failed_attempts_check
        CHECK (code_failed_attempts BETWEEN 0 AND 5);
