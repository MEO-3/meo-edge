# virtual-hostd

Runs virtual hubs on one machine. Each hub is a node: a `virtual-node` process that the daemon
starts and stops.

## Setup

After `make build`, set up the data folder once and start the daemon:

```bash
./target/debug/virtual-hostd init   # sets up the data folder
./target/debug/virtual-hostd        # runs the daemon
```

`init` keeps existing nodes, so it is safe to run again.

## Commands

Run these from another terminal while the daemon is running. `init`, `version` and
`help` work without it.

| Command | Does |
|---------|------|
| `virtual-hostd create <name>` | Adds a node and prints its id |
| `virtual-hostd list` | Shows each node's id, status and name |
| `virtual-hostd start <id>` | Starts a node; it also starts with the daemon from then on |
| `virtual-hostd stop <id>` | Stops a node |
| `virtual-hostd delete <id>` | Deletes a stopped node |
| `virtual-hostd shutdown` | Stops the daemon and its nodes |
| `virtual-hostd health` | Prints `ok` if the daemon is running |
| `virtual-hostd version` | Prints the version |
| `virtual-hostd help` | Lists the commands; also `--help` and `-h` |

An id can be shortened to its first characters, at least 4.

## Node status

| Status | Meaning |
|--------|---------|
| `stopped` | Not meant to run |
| `running` | Its process is running |
| `failed` | Its process ended by itself or could not start; `start` runs it again |

Nodes stop when the daemon stops, and the ones that were not stopped by hand start again with it.

## MQTT broker

Nodes reach their radio proxies through an MQTT broker that runs separately. Give the daemon its
address when starting it:

```bash
MQTT_BROKER=192.0.2.10:1883 ./target/debug/virtual-hostd
```

Without `MQTT_BROKER`, nodes run without MQTT. Nodes do not support TLS or a login yet, so use a
broker on a trusted network. The topics are in `specs__radio_proxy.md` in the `meo` repo.

A node logs when one of its proxies goes online or offline.

## Files

| Path | Holds |
|------|-------|
| `data/virtual-hostd/` | The data folder of a debug build, under the working directory |
| `/var/lib/virtual-hostd/` | The data folder of a release build; `init` needs root |
| `/tmp/virtual-hostd.sock` | The socket the commands reach the daemon on |
