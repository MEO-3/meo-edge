# Repository Guidelines

## Project Structure & Module Organization

This repository is the MEO 3 edge service (the "hub") for IoT education hardware; it runs on the gateway hardware (Raspberry Pi / Nano Pi class).

Terms: **gateway** = the hardware box; **edge** = the gateway plus the services running on it (this repo).

It is a single Rust crate (`meo-edge`, edition 2024, tokio) and currently a **stub** pending a redesign. Library code lives under `src/lib.rs`; binaries live in `src/bin/<name>/main.rs`.

- `bin/meo-edge/` — gateway binary: sets up `tracing`, then `Edge::builder().with_http(..).with_unix(..).build().run()`.
- `bin/meo-edge-desktop/` — desktop binary, empty stub.
- `app.rs` — `Edge`, the application (re-exported as `meo_edge::Edge`), and `EdgeBuilder` (`with_http(SocketAddr)`, `with_unix(path)`; entry points are opt-in). `run()` starts the embedded **rmqtt** MQTT broker (always on, `0.0.0.0:1883`) and each configured entry point in a `JoinSet`; the first one to stop stops the edge. Also `app::Error` / `app::Result`.
- `api/` — entry points into the services: `http.rs` (**axum** router, `GET /health`), `unix.rs` (the same router over a Unix socket; removes a stale socket, never a regular file), `mcp.rs` (stub). Handlers get `Arc<service::Services>` as state and never see `Edge`.
- `service.rs` + `service/` — business logic. `Services` is the facade handed to `api`; business services become its public fields. `service/cloudsync` (stub) syncs the edge with meo-cloud; its cloud client is `cloudsync/client.rs`.
- `transport.rs` + `transport/` — links to devices: `ble` (`Central`, `types`, `error`; BlueZ via `bluer`, Linux only, from the former `meo-helper` service, not wired up yet), and stubs `mqtt`, `rs232`, `rs485`, `thread`, `zigbee`. Transport is generic: it knows addresses, UUIDs and bytes, nothing about MEO.
- `entity.rs` + `entity/` — MEO domain types (`Device`, `DeviceInfo`, `DeviceProvision`), stubs. `store.rs` + `store/` — persistence, stub.

Dependencies point one way: `bin → app → api → service → transport`. `api` never imports `app`; `transport` never imports `service` or `entity`.

Everything is **hardcoded** for now, with no environment variables or config file: HTTP `0.0.0.0:7070`, Unix socket `/tmp/meo-edge.sock`, MQTT `0.0.0.0:1883`, log level `INFO` (all in `bin/meo-edge/main.rs` and `app.rs`).

## Build, Test, and Development Commands

A top-level `Makefile` wraps Cargo:

- `make build` / `make test` / `make run` / `make clean` — host cargo commands.
- `make build-amd64` / `make build-arm64` — release binaries via `cross` (older glibc floor, for shipping).

D-Bus is not vendored: host builds need the libdbus development package (`dbus-devel` / `libdbus-1-dev`), and `cross` builds need a `Cross.toml` that installs the target's `libdbus-1-dev`.

## Coding Style & Naming Conventions

- `rustfmt` defaults. Modules use the `name.rs` + `name/` layout, never `mod.rs`.
- Don't repeat the module in type names: `ble::Central`, `ble::Result`, not `BleManager` / `BleResult`. Per-module `Error` / `Result` live in `error.rs`; re-export a module's public API from its root (`pub use central::Central;`).
- Builders use `with_` setters.
- `entity` means MEO domain types only; don't use it for transport types. `handler` is reserved for axum route handlers; business logic is `service`.
- Log with `tracing` macros (`info!`, `debug!`, `warn!`); there is no custom logger.
- Prefer explicit serde structs over raw `serde_json::Value` for stable service contracts. Keep comments short and useful, especially around hardware/BLE protocol details.

## Commit & Pull Request Guidelines

History uses Conventional Commit-style messages, for example `feat: add cors rule javalin` and `refactor: drop vendored Node-RED and shell scripts`. Keep commits small and scoped.

## Security & Configuration Tips

Do not commit local database files, credentials, tokens, or generated device keys. Treat MQTT broker URLs, Wi-Fi details, and device keys as runtime configuration, not source constants (the current hardcoded values are a temporary stub measure).
