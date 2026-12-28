#!/bin/bash
# Creates the server's keys and settings. Next: sign.sh where the CA key is, then start.sh here.
set -euo pipefail
cd "$(dirname "$0")"
host=${1:?usage: setup.sh <public-hostname>}
[ ! -e .env ] || { echo "already set up" >&2; exit 1; }
[ "$(id -u)" = 1000 ] || { echo "run as uid 1000, the user of the containers" >&2; exit 1; }
umask 077
mkdir -p certs secrets data/mosquitto data/step-ca
# Mosquitto warns about, and will later refuse, an ACL file others can read.
chmod 600 mosquitto/acl

random() { openssl rand -hex 24; }
random > secrets/step-ca
random > secrets/web-provisioner
random > secrets/web-admin
cat > .env <<EOF
POSTGRES_PASSWORD=$(random)
READONLY_PASSWORD=$(random)
WEB_SECRET_KEY=$(random)
EOF

step() {
    docker run --rm -v "$PWD/data/step-ca:/home/step" -v "$PWD/secrets/step-ca:/run/password:ro" \
        --entrypoint step smallstep/step-ca:0.31.0 "$@"
}
step ca init --deployment-type standalone --name "MEO CA" --dns "$host" --dns step-ca --dns localhost \
    --address :9000 --provisioner admin --remote-management \
    --password-file /run/password --provisioner-password-file /run/password > /dev/null
# Only the intermediate signs here, and it is signed by the existing CA.
rm data/step-ca/certs/* data/step-ca/secrets/*
cp secrets/step-ca data/step-ca/secrets/password
step certificate create "MEO Intermediate CA" /home/step/intermediate.csr \
    /home/step/secrets/intermediate_ca_key --csr --password-file /run/password
mv data/step-ca/intermediate.csr certs/

python3 - <<'EOF'
import json
env = dict(line.strip().split("=", 1) for line in open(".env"))
path = "data/step-ca/config/ca.json"
conf = json.load(open(path))
conf["db"] = {
    "type": "postgresql",
    "dataSource": f"postgresql://step_ca:{env['POSTGRES_PASSWORD']}@postgres:5432/",
    "database": "step_ca",
}
json.dump(conf, open(path, "w"), indent=2)

# The container's health check reads these.
path = "data/step-ca/config/defaults.json"
defaults = json.load(open(path))
defaults["ca-url"] = "https://localhost:9000"
del defaults["fingerprint"]
json.dump(defaults, open(path, "w"), indent=2)
EOF

openssl req -new -newkey ec -pkeyopt ec_paramgen_curve:P-256 -nodes \
    -keyout secrets/server.key -out certs/server.csr -subj "/CN=$host" 2> /dev/null
echo "Sign certs/intermediate.csr and certs/server.csr with sign.sh"
