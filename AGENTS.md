# meo-hub

The MEO 3 hub, which people run on their own hardware. **Gateway** = the hardware box (Raspberry Pi / Nano Pi class); **edge** =
the gateway plus the services on it. Cargo workspace (edition 2024, tokio).

## Layout

- `hub/core` (crate `hub`) — hub core, also used by our hosted hubs, in a private repo.
  - `addon` — `Addon` trait: a manifest of actions, called with JSON input and output.
  - `integration` — `Integration` trait: an addon with a worker (`run`) that brings devices in.
  - `Hub` — a running hub: its context, addons and integrations.
  - `HubContext` — what an environment provides to the addons and integrations it builds (hub info,
    device service, optional BLE and MQTT, …).
  - `entity` — hub domain types and their enums (`entity/enums`).
  - `service` — domain logic (`DeviceService`, `AddonService`, `IntegrationService`). `DeviceService`
    also announces what happens to the devices, as `DeviceEvent`s.
  - `persistence` — `Persistence` trait; each environment implements it.
  - `transport` — device link traits and types (BLE, MQTT, serial, …); each environment
    implements them. Generic, knows nothing about MEO.
- `hub/edge` (crate `hub-edge`) — the hardware edge: `api` (Unix socket),
  `store` (SQLite `Persistence`), `transport` (bluer `Ble`, rmqtt `Broker`), binaries in
  `src/bin/<name>/main.rs`.
- `hub-integration/<name>` — integrations, crate `hub-integration-<name>` (`meo`: provisioning,
  control and wire format; `zigbee`: devices behind radio proxies; `esphome`, `ha`, `rogo`,
  `tailscale`).
- `hub-addon/<name>` — addons, crate `hub-addon-<name>` (`analytics`, `flow`).

Dependencies point one way: `hub-edge` → integrations and addons → `hub`;
`hub` depends on no other workspace crate. Wire formats live in the `meo` repo, `docs/json/mqtt/`.

## What belongs here

This repo is open source. The hub must work without the MEO cloud and without an account, and must
not depend on a private repo. Accounts, billing and hosting hubs for customers don't belong here.
Never move a feature from here to a paid product.

## Commands

- `make build` / `make test` / `make run` / `make clean`
- `make build-amd64` / `make build-arm64` — release binaries via `cross`.

Host builds need the libdbus development package (`dbus-devel` / `libdbus-1-dev`).

## Conventions

- `rustfmt` defaults; `name.rs` + `name/` modules, never `mod.rs`.
- Per-module `Error` / `Result` live in `error.rs`; re-export a module's public API from its root.
- Builders use `with_` setters.
- Log with `tracing` macros.
- Prefer explicit serde structs over `serde_json::Value`.
- Commits: Conventional Commits, small and scoped.
- Never commit DB files, credentials, tokens or device keys; broker URLs, Wi-Fi details and keys
  are runtime config.
