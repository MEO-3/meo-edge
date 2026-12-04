# MEO Edge

The MEO 3 edge service. It runs on the gateway (Raspberry Pi, Nano Pi and similar) and turns it into
the hub that provisions and manages MEO devices. One Rust binary serves the HTTP API, a Unix-socket
API and an embedded MQTT broker, and talks to devices over BLE.

Currently a stub ahead of a redesign.

*Note: This project is created for fun purposes and for the owners to learn about IoT platform, edge
computing, and service management, not intended for commercial use.*

## Contents

- [Build and run](#build-and-run)
- [Docs](#docs)

## Build and run

```bash
make build   # host build
make run     # HTTP :3330, Unix socket /tmp/meo-edge.sock, MQTT :1883
make test
make build-arm64   # release binary for the gateway, via `cross`
```

Host builds need the libdbus development package (`dbus-devel` / `libdbus-1-dev`).

## Docs

- [MEO specs](https://github.com/MEO-3/meo/tree/main/docs/specs) — device, property, action and MQTT specs (in the `meo` repo)
- [.github/CONTRIBUTING.md](.github/CONTRIBUTING.md) — project layout, conventions, build details
