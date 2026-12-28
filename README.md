# MEO Edge

The MEO 3 edge service. It runs on the gateway (Raspberry Pi, Nano Pi and similar) and turns it into
the hub that provisions and controls MEO devices. `meo-edge` serves a Unix-socket API and an
embedded MQTT broker, and talks to devices over BLE and MQTT.

The repo also holds the virtual hub, a hub without hardware of its own. `virtual-hostd` runs many of
them on one machine, each as a `virtual-node` process. It is at an early stage: nodes start and stop
and see their radio proxies, but do not manage devices yet.

*Note: This project is created for fun purposes and for the owners to learn about IoT platform, edge
computing, and service management, not intended for commercial use.*

## Contents

- [Build and run](#build-and-run)
- [Docs](#docs)

## Build and run

```bash
make build   # host build
make run     # Unix socket /tmp/meo-edge.sock, MQTT :1883
make test
make build-arm64   # release binary for the gateway, via `cross`
```

Host builds need the libdbus development package (`dbus-devel` / `libdbus-1-dev`).

## Docs

- [MEO specs](https://github.com/MEO-3/meo/tree/main/docs/specs) — device, property, action and MQTT specs (in the `meo` repo)
- [docs/virtual-hostd.md](docs/virtual-hostd.md) — how to run virtual hubs
- [AGENTS.md](AGENTS.md) — project layout, commands, conventions
- [.github/CONTRIBUTING.md](.github/CONTRIBUTING.md) — how to contribute
