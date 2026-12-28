# MEO broker

The MQTT broker for virtual hubs and the CA that issues their client certificates, with a web UI
for each. `docker compose` runs four services:

| Service | Does | Address |
|---------|------|---------|
| `mosquitto` | MQTT over mutual TLS | `127.0.0.1:8883` |
| `mosquitto` | Broker dashboard | `127.0.0.1:9883` |
| `step-ca` | Signs node certificates for approved hosts | `127.0.0.1:9000` |
| `stepca-web` | Web UI of the CA | `127.0.0.1:5000` |
| `postgres` | Database of `step-ca` | not published |

## Setup

`<ca-dir>` holds the existing `ca.crt` and `ca.key`. The key never goes to the server.

1. On the server: `./setup.sh <public-hostname>`
2. Where the CA key is, with a copy of the server's `certs/`: `./sign.sh <ca-dir> certs`
3. Copy `certs/` back to the server, then run `./start.sh`

Both web UIs log in as `admin` with the password in `secrets/web-admin`.

## Approving a host

```bash
./approve-host.sh <host-name> <host.pub>
```

An approved host can get a certificate for any node or proxy ID. Removing its provisioner in the
web UI stops new certificates; the ones already issued stay valid until they expire.
