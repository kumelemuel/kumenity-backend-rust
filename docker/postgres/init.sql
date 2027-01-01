-- Solo desarrollo local (docker-compose.yml): se corre una vez, al crear el
-- volumen de la base. Una base y un usuario por contexto (ADR 0001 y 0002):
-- ningún contexto puede conectarse a la base del otro, y entre bases no hay
-- claves foráneas ni joins (PER-2). Las contraseñas son de desarrollo; en un
-- entorno real las URLs llegan por IDENTITY_DATABASE_URL y DIRECTORY_DATABASE_URL.
-- Un cambio aquí pide recrear el volumen: `docker compose down -v` (R3b: la
-- base `iam` pasó a `bizmoune`; R4b: la base `communities` pasó a `amenope`).
CREATE ROLE bizmoune LOGIN PASSWORD 'bizmoune';
CREATE DATABASE bizmoune OWNER bizmoune;
REVOKE CONNECT ON DATABASE bizmoune FROM PUBLIC;

CREATE ROLE amenope LOGIN PASSWORD 'amenope';
CREATE DATABASE amenope OWNER amenope;
REVOKE CONNECT ON DATABASE amenope FROM PUBLIC;
