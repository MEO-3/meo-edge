#!/bin/bash
# Signs the server's requests with the CA key. Run it where the key is; the key never leaves.
set -euo pipefail
ca=${1:?usage: sign.sh <ca-dir> <certs-dir>}
certs=${2:?usage: sign.sh <ca-dir> <certs-dir>}
host=$(openssl req -in "$certs/server.csr" -noout -subject -nameopt multiline | sed -n 's/ *commonName *= //p')

sign() {
    openssl x509 -req -in "$certs/$1.csr" -CA "$ca/ca.crt" -CAkey "$ca/ca.key" \
        -set_serial "0x$(openssl rand -hex 16)" -days "$2" -extfile <(printf '%s\n' "${@:3}") -out "$certs/$1.crt"
}
sign intermediate 3650 basicConstraints=critical,CA:TRUE,pathlen:0 keyUsage=critical,keyCertSign,cRLSign
sign server 3650 basicConstraints=critical,CA:FALSE keyUsage=critical,digitalSignature \
    extendedKeyUsage=serverAuth "subjectAltName=DNS:$host"
cp "$ca/ca.crt" "$certs/ca.crt"
