-- Solo desarrollo local (docker-compose.yml): se corre una vez, al crear el
-- volumen de la base. Una base y un usuario por contexto (ADR 0001 y 0002):
-- ningún contexto puede conectarse a la base del otro, y entre bases no hay
-- claves foráneas ni joins (PER-2). Las contraseñas son de desarrollo; en un
-- entorno real las URLs llegan por IAM_DATABASE_URL y COMMUNITIES_DATABASE_URL.
CREATE ROLE iam LOGIN PASSWORD 'iam';
CREATE DATABASE iam OWNER iam;
REVOKE CONNECT ON DATABASE iam FROM PUBLIC;

CREATE ROLE communities LOGIN PASSWORD 'communities';
CREATE DATABASE communities OWNER communities;
REVOKE CONNECT ON DATABASE communities FROM PUBLIC;
