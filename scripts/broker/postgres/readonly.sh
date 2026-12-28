#!/bin/sh
set -e
psql -v ON_ERROR_STOP=1 -v password="$READONLY_PASSWORD" -U step_ca -d step_ca <<'SQL'
CREATE ROLE stepca_web LOGIN PASSWORD :'password';
GRANT USAGE ON SCHEMA public TO stepca_web;
ALTER DEFAULT PRIVILEGES FOR ROLE step_ca IN SCHEMA public GRANT SELECT ON TABLES TO stepca_web;
SQL
