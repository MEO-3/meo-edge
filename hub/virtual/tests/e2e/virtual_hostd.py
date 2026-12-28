#!/usr/bin/env python3

import asyncio
import os
import signal
import struct
import subprocess
import sys
import tempfile
import time
from pathlib import Path

HOSTD = Path(__file__).resolve().parents[4] / "target/debug/virtual-hostd"

NODES = 30
SETTLE_TIME = 1
TEST_TIMEOUT = 100

CONNECT, CONNACK, PUBLISH, SUBSCRIBE, SUBACK = 0x10, 0x20, 0x30, 0x82, 0x90

failures = 0


def check(name, passed, info=""):
    global failures
    failures += not passed
    print("ok  " if passed else "FAIL", name, info, flush=True)


def field(data):
    return struct.pack(">H", len(data)) + data


def read_field(data):
    (size,) = struct.unpack(">H", data[:2])
    return data[2 : 2 + size].decode(), data[2 + size :]


async def wait_until(condition):
    for _ in range(50):
        if condition():
            return True
        await asyncio.sleep(0.1)
    return False


class Broker:
    """Accepts nodes and records what they subscribe to; routes nothing."""

    def __init__(self):
        self.links = {}
        self.topics = {}

    async def start(self):
        self.server = await asyncio.start_server(self.serve, "127.0.0.1", 0)
        return self.server.sockets[0].getsockname()[1]

    async def serve(self, reader, writer):
        node_id = None
        try:
            while True:
                header, body = await self.receive(reader)
                if header == CONNECT:
                    # Skips the protocol name, level, flags and keepalive.
                    node_id, _ = read_field(body[10:])
                    writer.write(bytes([CONNACK, 2, 0, 0]))
                elif header == SUBSCRIBE:
                    packet_id, rest, topics = body[:2], body[2:], []
                    while rest:
                        topic, rest = read_field(rest)
                        topics.append(topic)
                        rest = rest[1:]
                    writer.write(bytes([SUBACK, 2 + len(topics)]) + packet_id + bytes(len(topics)))
                    self.topics[node_id] = topics
                    self.links[node_id] = writer
        except (EOFError, ConnectionError):
            if self.links.get(node_id) is writer:
                del self.links[node_id]
        finally:
            writer.close()

    async def receive(self, reader):
        header = (await reader.readexactly(1))[0]
        length, scale = 0, 1
        while True:
            digit = (await reader.readexactly(1))[0]
            length += (digit & 0x7F) * scale
            scale *= 128
            if digit < 0x80:
                return header, await reader.readexactly(length)

    def publish(self, node_id, topic, payload):
        body = field(topic.encode()) + payload
        assert len(body) < 128
        self.links[node_id].write(bytes([PUBLISH, len(body)]) + body)


class Daemon:
    def __init__(self, folder, env):
        self.folder = folder
        self.env = env
        self.log = folder / "daemon.log"
        self.process = None

    def cli(self, *args):
        result = subprocess.run(
            [HOSTD, *args], cwd=self.folder, capture_output=True, text=True, timeout=20
        )
        return (result.stdout or result.stderr).strip()

    def start(self):
        with open(self.log, "a") as log:
            self.process = subprocess.Popen(
                [HOSTD], cwd=self.folder, env=self.env, stdout=log, stderr=log
            )
        for _ in range(100):
            if self.process.poll() is not None:
                break
            if self.cli("health") == "ok":
                return
            time.sleep(0.1)
        sys.exit("daemon did not start:\n" + self.log.read_text())

    async def shutdown(self):
        reply = self.cli("shutdown")
        return reply == "ok" and await asyncio.to_thread(self.process.wait, 20) == 0

    def kill(self):
        if self.process and self.process.poll() is None:
            self.process.kill()
            self.process.wait()

    async def logged(self, text, count=1):
        return await wait_until(lambda: self.log.read_text().count(text) >= count)

    def nodes(self, status):
        lines = [line.split() for line in self.cli("list").splitlines()]
        return [words[0] for words in lines if words[1] == status]

    def counts(self):
        return tuple(len(self.nodes(status)) for status in ("running", "stopped", "failed"))

    def node_pids(self):
        result = subprocess.run(
            ["pgrep", "-P", str(self.process.pid)], capture_output=True, text=True
        )
        return [int(pid) for pid in result.stdout.split()]


def memory_mb(pid):
    status = Path(f"/proc/{pid}/status").read_text()
    return int(status.split("VmRSS:")[1].split()[0]) / 1024


def check_nodes(daemon):
    ids = [daemon.cli("create", f"hub {i}") for i in range(NODES)]
    check(f"create {NODES} nodes", daemon.counts() == (0, NODES, 0))
    for node_id in ids:
        daemon.cli("start", node_id)
    running = daemon.counts() == (NODES, 0, 0) and len(daemon.node_pids()) == NODES
    check(f"start {NODES} nodes", running)


async def check_node_link(daemon, broker):
    check("every node connects", await wait_until(lambda: len(broker.links) == NODES))
    own = all(
        topic.startswith(f"meo/v1/node/{node_id}/")
        for node_id, topics in broker.topics.items()
        for topic in topics
    )
    check("nodes subscribe to their own topics only", own)

    node_id = next(iter(broker.links))
    topic = f"meo/v1/node/{node_id}/proxy/7/state"
    online, offline = (f"node {node_id}: proxy 7 is {state}" for state in ("online", "offline"))
    broker.publish(node_id, topic, b'{"online":true}')
    check("a node sees its proxy come online", await daemon.logged(online))
    broker.publish(node_id, topic, b'{"online":false}')
    check("a node sees its proxy go offline", await daemon.logged(offline))

    lost = broker.links.pop(node_id)
    lost.transport.abort()
    check("a node reconnects and subscribes", await wait_until(lambda: node_id in broker.links))
    broker.publish(node_id, topic, b'{"online":true}')
    check("a reconnected node sees its proxy", await daemon.logged(online, 2))


async def check_node_crash(daemon):
    daemon.cli("stop", daemon.nodes("running")[0])
    os.kill(daemon.node_pids()[0], signal.SIGKILL)
    await asyncio.sleep(SETTLE_TIME)
    check("a crash affects only its node", daemon.counts() == (NODES - 2, 1, 1))
    for failed_id in daemon.nodes("failed"):
        daemon.cli("start", failed_id)
    check("a crashed node starts again", daemon.counts() == (NODES - 1, 1, 0))


async def check_restart(daemon, env):
    pids = daemon.node_pids()
    check("shutdown", await daemon.shutdown())
    await asyncio.sleep(SETTLE_TIME)
    check("no node is left behind", not any(Path(f"/proc/{pid}").exists() for pid in pids))

    daemon.env = env
    daemon.start()
    off = await daemon.logged("MQTT_BROKER is not set", NODES - 1)
    running = daemon.counts() == (NODES - 1, 1, 0)
    check("restart runs the enabled nodes, without a broker", off and running)
    check("second shutdown", await daemon.shutdown())


async def run(folder):
    env = {name: value for name, value in os.environ.items() if name != "MQTT_BROKER"}
    broker = Broker()
    port = await broker.start()
    daemon = Daemon(folder, env | {"MQTT_BROKER": f"127.0.0.1:{port}"})
    try:
        daemon.cli("init")
        daemon.start()
        check_nodes(daemon)
        await check_node_link(daemon, broker)
        await check_node_crash(daemon)
        nodes = [memory_mb(pid) for pid in daemon.node_pids()]
        print(f"info memory: daemon {memory_mb(daemon.process.pid):.0f} MB", end=", ")
        print(f"{len(nodes)} nodes {sum(nodes):.0f} MB")
        await check_restart(daemon, env)
    finally:
        daemon.kill()


def main():
    if not HOSTD.exists():
        sys.exit("run `make build` first")
    if subprocess.run([HOSTD, "health"], capture_output=True, text=True).stdout.strip() == "ok":
        sys.exit("stop the running daemon first")
    with tempfile.TemporaryDirectory() as folder:
        asyncio.run(asyncio.wait_for(run(Path(folder)), TEST_TIMEOUT))
    print("FAILED" if failures else "PASSED")
    sys.exit(bool(failures))


if __name__ == "__main__":
    main()
