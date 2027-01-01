-- Cuentas de `iam` (PER-1: docs/adr/0001-persistencia-iam.md). La base es solo
-- de este contexto.
--
-- `username_key` es `Username::key()`, calculada en el dominio (minúsculas de
-- Unicode), nunca por la base: `lower()` depende de la collation. `username`
-- guarda la forma en que se escribió.
--
-- Los dos índices únicos tienen nombre propio: el adaptador traduce su
-- violación a `AccountInsertion::EmailTaken` o `UsernameTaken` (PER-3).
--
-- `verification_code` existe solo mientras la cuenta está `registered`.
CREATE TABLE accounts (
    id                TEXT    PRIMARY KEY,
    username          TEXT    NOT NULL,
    username_key      TEXT    NOT NULL,
    email             TEXT    NOT NULL,
    password_hash     TEXT    NOT NULL,
    status            TEXT    NOT NULL,
    verification_code INTEGER,
    CONSTRAINT accounts_email_key UNIQUE (email),
    CONSTRAINT accounts_username_key_key UNIQUE (username_key),
    CONSTRAINT accounts_status_check CHECK (status IN ('registered', 'active')),
    CONSTRAINT accounts_verification_code_check
        CHECK ((status = 'registered') = (verification_code IS NOT NULL))
);
