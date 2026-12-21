# meo-edge

The MEO 3 edge service. **Gateway** = the hardware box (Raspberry Pi / Nano Pi class); **edge** =
the gateway plus the services on it. Cargo workspace (edition 2024, tokio).

## Layout

- `hub/core` (crate `hub`) — hub core, shared by edge and virtual edge.
  - `addon` — `Addon` trait: a manifest of actions, called with JSON input and output.
  - `integration` — `Integration` trait: an addon with a worker (`run`) that brings devices in.
  - `Context` — what an environment provides to the addons and integrations it builds (device
    registry, optional BLE, …).
  - `entity` — hub domain types.
  - `define` — shared enums.
  - `service` — domain logic (`device::Registry`, `addon::Registry`, `integration::Registry`).
  - `persistence` — `Persistence` trait; each environment implements it.
  - `transport` — device link traits and types (BLE, MQTT, serial, …); each environment
    implements them. Generic, knows nothing about MEO.
- `hub/edge` (crate `hub-edge`) — the hardware edge: `app` (`Edge`), `api` (Unix socket),
  `service` (facade handed to `api`), `store` (SQLite `Persistence`), `transport` (bluer `Ble`),
  binaries in `src/bin/<name>/main.rs`.
- `hub/virtualedge` (crate `hub-virtualedge`) — the virtual edge: `api` (HTTP, MCP; stubs).
- `hub-integration/<name>` — integrations, crate `hub-integration-<name>` (`meo`: provisioning and
  wire format; `esphome`, `ha`, `rogo`, `z2m`).
- `hub-addon/<name>` — addons, crate `hub-addon-<name>` (`analytics`, `flow`, `tailscale`).

Dependencies point one way: `hub-edge` / `hub-virtualedge` → integrations and addons → `hub`;
`hub` depends on no other workspace crate. Wire formats live in the `meo` repo, `docs/specs/`.

## Commands

- `make build` / `make test` / `make run` / `make clean`
- `make build-amd64` / `make build-arm64` — release binaries via `cross`.

Host builds need the libdbus development package (`dbus-devel` / `libdbus-1-dev`).

## Conventions

- `rustfmt` defaults; `name.rs` + `name/` modules, never `mod.rs`.
- Don't repeat the module in type names (`ble::Central`, not `BleManager`). Per-module `Error` /
  `Result` live in `error.rs`; re-export a module's public API from its root.
- Builders use `with_` setters. `handler` is reserved for axum route handlers.
- Log with `tracing` macros.
- Prefer explicit serde structs over `serde_json::Value`.
- Commits: Conventional Commits, small and scoped.
- Never commit DB files, credentials, tokens or device keys; broker URLs, Wi-Fi details and keys
  are runtime config.
