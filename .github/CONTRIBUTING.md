# Contributing

This is the MEO 3 edge service. It's one of four independent repos in the MEO 3 workspace
(`meo-edge`, `meo-cloud`, `meo-embedded` firmware, `meo` packaging); commit in each separately.

## Project layout

A single Rust crate (edition 2024, tokio). Library code lives under `src/lib.rs`; binaries live in
`src/bin/<name>/main.rs`.

- `bin/meo-edge/` — gateway binary: sets up `tracing`, then
  `Edge::builder().with_http(..).with_unix(..).build().run()`
- `bin/meo-edge-desktop/` — desktop binary, empty stub
- `app.rs` — `Edge`, the application, and `EdgeBuilder` (`with_http`, `with_unix`; entry points are
  opt-in). `run()` starts the embedded rmqtt broker (always on, `0.0.0.0:1883`) and each configured
  entry point; the first one to stop stops the edge.
- `api/` — entry points into the services: `http` (axum router), `unix` (the same router over a
  Unix socket), `mcp` (stub). Handlers get `Arc<service::Services>` as state and never see `Edge`.
- `service/` — business logic behind the `Services` facade, e.g. `cloudsync` (stub) with its cloud
  client.
- `transport/` — links to devices: `ble` (`Central`, via `bluer`, Linux only) and stubs `mqtt`,
  `rs232`, `rs485`, `thread`, `zigbee`. Transport is generic: addresses, UUIDs and bytes, nothing
  MEO-specific.
- `entity/` — MEO domain types. `store/` — persistence. Both stubs.

Dependencies point one way: `bin → app → api → service → transport`. `api` never imports `app`;
`transport` never imports `service` or `entity`.

Everything is hardcoded for now (HTTP `0.0.0.0:3330`, Unix socket `/tmp/meo-edge.sock`, MQTT
`0.0.0.0:1883`, log level `INFO`); there are no environment variables or config file.

## Build and test

```bash
make build / make test / make run / make clean
make build-amd64 / make build-arm64   # release binaries via `cross` (older glibc floor)
```

D-Bus is not vendored: host builds need the libdbus development package (`dbus-devel` /
`libdbus-1-dev`), and `cross` builds need a `Cross.toml` that installs the target's
`libdbus-1-dev`.

## Conventions

- `rustfmt` defaults. Modules use the `name.rs` + `name/` layout, never `mod.rs`.
- Don't repeat the module in type names: `ble::Central`, `ble::Result`, not `BleManager` /
  `BleResult`. Per-module `Error` / `Result` live in `error.rs`; re-export a module's public API
  from its root.
- Builders use `with_` setters.
- `entity` means MEO domain types only. `handler` is reserved for axum route handlers; business
  logic is `service`.
- Log with `tracing` macros (`info!`, `debug!`, `warn!`).
- Prefer explicit serde structs over raw `serde_json::Value` for stable contracts.
- Commits: small and scoped, Conventional Commits (`feat:`, `fix:`, `refactor:`, `docs:`).
- Don't commit local database files, credentials, tokens or device keys.
