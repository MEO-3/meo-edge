# Contributing

This is the MEO 3 edge service and virtual hub. It's one of four independent repos in the MEO 3 workspace
(`meo-edge`, `meo-cloud`, `meo-embedded` firmware, `meo` packaging); commit in each separately.

Layout, commands and conventions are in [AGENTS.md](../AGENTS.md).

`virtual-hostd` runs the `virtual-node` binary next to it, so build both with `make build`;
`cargo run --bin virtual-hostd` builds only the daemon.

`cross` builds need a `Cross.toml` that installs the target's `libdbus-1-dev`.
