# meo-edge

The MEO 3 edge service. **Gateway** = the hardware box (Raspberry Pi / Nano Pi class); **edge** =
the gateway plus the services on it. Single Rust crate (edition 2024, tokio): library in
`src/lib.rs`, binaries in `src/bin/<name>/main.rs`.

## Layout

- `app` — `Edge`, the application.
- `api` — entry points into the services (HTTP, Unix socket, MCP).
- `service` — business logic.
- `transport` — device links (BLE, MQTT, serial, …); generic, knows nothing about MEO.
- `entity` — MEO domain types.
- `define` — shared enums.
- `store` — persistence.

Dependencies point one way: `app → api → service → transport`. Wire formats live in the `meo` repo, `docs/specs/`.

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
