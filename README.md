# MEO Hub

The MEO 3 hub. It runs on your gateway (Raspberry Pi, Nano Pi and similar) and turns it into
the hub that provisions and controls MEO devices. `meo-hub` serves a Unix-socket API and an
embedded MQTT broker, and talks to devices over BLE and MQTT.

The hub is open source and works without the MEO cloud.

## Contents

- [Build and run](#build-and-run)
- [Docs](#docs)
- [License](#license)

## Build and run

```bash
make build   # host build
make run     # Unix socket /tmp/meo-hub.sock, MQTT :1883
make test
make build-arm64   # release binary for the gateway, via `cross`
```

Host builds need the libdbus development package (`dbus-devel` / `libdbus-1-dev`).

## Docs

- [MEO specs](https://github.com/MEO-3/meo/tree/main/docs/json) — device, property, action and MQTT specs (in the `meo` repo)
- [AGENTS.md](AGENTS.md) — project layout, commands, conventions
- [.github/CONTRIBUTING.md](.github/CONTRIBUTING.md) — how to contribute

## License

[Apache-2.0](LICENSE)
