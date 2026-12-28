#!/bin/bash
# Lets a hub host request node certificates, given the public key its `virtual-hostd init` printed.
set -euo pipefail
name=${1:?usage: approve-host.sh <host-name> <host.pub>}
key=$(realpath "${2:?usage: approve-host.sh <host-name> <host.pub>}")
cd "$(dirname "$0")"
python3 -c 'import json, sys; sys.exit("d" in json.load(sys.stdin))' < "$key" 2> /dev/null ||
    { echo "$key is not a public key in JWK format" >&2; exit 1; }
docker compose exec -T step-ca sh -c 'cat > /tmp/host.pub' < "$key"
docker compose exec -T step-ca step ca provisioner add "$name" --type JWK --public-key /tmp/host.pub \
    --x509-template /templates/node.tpl --x509-default-dur 8760h --x509-max-dur 8760h \
    --ca-url https://localhost:9000 --root /home/step/certs/root_ca.crt \
    --admin-subject step --admin-provisioner "Admin JWK" --admin-password-file /home/step/secrets/password
