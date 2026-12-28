#!/bin/bash
# Starts the stack for the first time, with the certificates from sign.sh.
set -euo pipefail
cd "$(dirname "$0")"
umask 077
openssl verify -CAfile certs/ca.crt certs/intermediate.crt certs/server.crt
cp certs/ca.crt data/step-ca/certs/root_ca.crt
cp certs/intermediate.crt data/step-ca/certs/intermediate_ca.crt

touch secrets/web-users.json
docker compose build -q stepca-web
docker compose run --rm --no-deps -T --entrypoint python stepca-web -c '
import json, sys
from werkzeug.security import generate_password_hash
print(json.dumps({"admin": {"password_hash": generate_password_hash(sys.stdin.read().strip()), "role": "admin"}}))
' < secrets/web-admin > secrets/web-users.json.new
mv secrets/web-users.json.new secrets/web-users.json

docker run --rm -u 1000 -v "$PWD/secrets:/secrets" --entrypoint sh eclipse-mosquitto:2.1.4-alpine \
    -c 'mosquitto_passwd -b -c /secrets/dashboard-users admin "$(cat /secrets/web-admin)"'

docker compose up -d mosquitto step-ca
step() { docker compose exec -T step-ca step "$@"; }
ca=(--ca-url https://localhost:9000 --root /home/step/certs/root_ca.crt)
admin=(--admin-subject step --admin-provisioner "Admin JWK" --admin-password-file /home/step/secrets/password)
for _ in $(seq 30); do step ca health "${ca[@]}" > /dev/null 2>&1 && break; sleep 1; done
step ca health "${ca[@]}"

docker compose exec -T step-ca sh -c 'umask 077; cat > /tmp/web' < secrets/web-provisioner
step ca provisioner add stepca-web --type JWK --create --password-file /tmp/web "${ca[@]}" "${admin[@]}" > /dev/null
step ca admin add stepca-web stepca-web "${ca[@]}" "${admin[@]}" > /dev/null
docker compose exec -T step-ca rm /tmp/web
docker compose up -d
