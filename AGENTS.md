# meo-edge

The MEO 3 edge service. **Gateway** = the hardware box (Raspberry Pi / Nano Pi class); **edge** =
the gateway plus the services on it. Cargo workspace (edition 2024, tokio).

## Layout

- `hub/core` (crate `hub`) — hub core, shared by the edge and the virtual hub.
  - `addon` — `Addon` trait: a manifest of actions, called with JSON input and output.
  - `integration` — `Integration` trait: an addon with a worker (`run`) that brings devices in.
  - `Hub` — a running hub: its context, addons and integrations.
  - `HubContext` — what an environment provides to the addons and integrations it builds (hub info,
    device service, optional BLE and MQTT, …).
  - `entity` — hub domain types and their enums (`entity/enums`).
  - `service` — domain logic (`DeviceService`, `AddonService`, `IntegrationService`).
  - `persistence` — `Persistence` trait; each environment implements it.
  - `transport` — device link traits and types (BLE, MQTT, serial, …); each environment
    implements them. Generic, knows nothing about MEO.
- `hub/edge` (crate `hub-edge`) — the hardware edge: `api` (Unix socket),
  `store` (SQLite `Persistence`), `transport` (bluer `Ble`, rmqtt `Broker`), binaries in
  `src/bin/<name>/main.rs`.
- `hub/virtual` (crate `hub-virtual`) — the virtual hub: `api` (HTTP, MCP; stubs), binaries in
  `src/bin/<name>/main.rs`.
  - `virtual-hostd` — daemon and command line that runs the nodes; see `docs/virtual-hostd.md`.
  - `virtual-node` — one virtual hub, run by `virtual-hostd`; stops when its stdin closes.
- `hub-integration/<name>` — integrations, crate `hub-integration-<name>` (`meo`: provisioning,
  control and wire format; `esphome`, `ha`, `rogo`, `tailscale`).
- `hub-addon/<name>` — addons, crate `hub-addon-<name>` (`analytics`, `flow`).

Dependencies point one way: `hub-edge` / `hub-virtual` → integrations and addons → `hub`;
`hub` depends on no other workspace crate. Wire formats live in the `meo` repo, `docs/json/mqtt/`.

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
