#!/usr/bin/env python3

import asyncio
import os
import signal
import socket
import struct
import subprocess
import sys
import tempfile
import time
import tomllib
import uuid
from pathlib import Path

HOSTD = Path(__file__).resolve().parents[4] / "target/debug/virtual-hostd"
MQTT_PORT = 1883
MQTT_WS_PORT = 8083

NODES = 30
PROXIES = 100
WS_PROXIES = 20
MESSAGES = 100
MESSAGE_INTERVAL = 0.02
PINGS = 5
PING_INTERVAL = 5
KEEPALIVE = 15
SETTLE_TIME = 1
TEST_TIMEOUT = 100

CONNECT, PUBLISH, SUBSCRIBE, PINGREQ, PINGRESP = 0x10, 0x30, 0x82, 0xC0, 0xD0
RETAIN = 0x01
PROTOCOL_LEVEL = 4
USERNAME, PASSWORD, WILL_RETAIN, WILL, CLEAN_SESSION = 0x80, 0x40, 0x20, 0x04, 0x02
CONNECT_FLAGS = USERNAME | PASSWORD | WILL_RETAIN | WILL | CLEAN_SESSION
ACCEPTED, BAD_LOGIN = 0, 4

WS_HANDSHAKE = (
    b"GET /mqtt HTTP/1.1\r\nHost: localhost\r\nUpgrade: websocket\r\n"
    b"Connection: Upgrade\r\nSec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==\r\n"
    b"Sec-WebSocket-Version: 13\r\nSec-WebSocket-Protocol: mqtt\r\n\r\n"
)

failures = 0


def check(name, passed, info=""):
    global failures
    failures += not passed
    print("ok  " if passed else "FAIL", name, info, flush=True)


def field(data):
    return struct.pack(">H", len(data)) + data


def packet(header, body=b""):
    length, encoded = len(body), b""
    while True:
        length, digit = divmod(length, 128)
        encoded += bytes([digit | (0x80 if length else 0)])
        if not length:
            return bytes([header]) + encoded + body


class Proxy:
    def __init__(self, password, websocket=False, proxy_id=None):
        self.password = password
        self.websocket = websocket
        self.id = proxy_id or str(uuid.uuid4())
        self.state_topic = f"meo/v1/proxy/{self.id}/state".encode()
        self.request_topic = f"meo/v1/proxy/{self.id}/zigbee/req".encode()
        self.buffer = b""
        self.received = []
        self.foreign = 0
        self.pongs = 0
        self.closed = False

    async def connect(self):
        port = MQTT_WS_PORT if self.websocket else MQTT_PORT
        self.reader, self.writer = await asyncio.open_connection("127.0.0.1", port)
        if self.websocket:
            self.writer.write(WS_HANDSHAKE)
            await self.reader.readuntil(b"\r\n\r\n")
        login = field(b"proxy") + field(self.password.encode())
        will = field(self.state_topic) + field(b'{"online":false}')
        options = bytes([PROTOCOL_LEVEL, CONNECT_FLAGS]) + struct.pack(">H", KEEPALIVE)
        body = field(b"MQTT") + options + field(self.id.encode()) + will + login
        self.send(packet(CONNECT, body))
        _, reply = await asyncio.wait_for(self.receive(), 10)
        return reply[1]

    async def join(self):
        code = await self.connect()
        if code != ACCEPTED:
            return code
        self.send(packet(SUBSCRIBE, b"\0\1" + field(self.request_topic) + b"\0"))
        _, reply = await asyncio.wait_for(self.receive(), 10)
        self.publish(self.state_topic, b'{"online":true}', RETAIN)
        self.listener = asyncio.create_task(self.listen())
        return reply[2]

    def publish(self, topic, payload, flags=0):
        self.send(packet(PUBLISH | flags, field(topic) + payload))

    def send(self, data):
        if self.websocket:
            size = len(data)
            length = bytes([0x80 | size]) if size < 126 else b"\xfe" + struct.pack(">H", size)
            data = b"\x82" + length + bytes(4) + data
        self.writer.write(data)

    async def receive(self):
        header = (await self.read(1))[0]
        length, scale = 0, 1
        while True:
            digit = (await self.read(1))[0]
            length += (digit & 0x7F) * scale
            scale *= 128
            if digit < 0x80:
                return header, await self.read(length)

    async def read(self, size):
        if not self.websocket:
            return await self.reader.readexactly(size)
        while len(self.buffer) < size:
            opcode, length = await self.reader.readexactly(2)
            if opcode & 0x0F == 8:
                raise EOFError
            if length == 126:
                (length,) = struct.unpack(">H", await self.reader.readexactly(2))
            self.buffer += await self.reader.readexactly(length)
        data, self.buffer = self.buffer[:size], self.buffer[size:]
        return data

    async def listen(self):
        try:
            while True:
                header, body = await self.receive()
                if header & 0xF0 == PUBLISH:
                    (size,) = struct.unpack(">H", body[:2])
                    topic, payload = body[2 : 2 + size], body[2 + size :]
                    number, sent_at = payload.split()
                    self.foreign += topic != self.request_topic
                    self.received.append((int(number), time.perf_counter() - float(sent_at)))
                elif header == PINGRESP:
                    self.pongs += 1
        except (EOFError, ConnectionError):
            self.closed = True

    async def send_messages(self):
        for number in range(MESSAGES):
            self.publish(self.request_topic, b"%d %f" % (number, time.perf_counter()))
            await self.writer.drain()
            await asyncio.sleep(MESSAGE_INTERVAL)


class Daemon:
    def __init__(self, folder):
        self.folder = folder
        self.log = folder / "daemon.log"
        self.process = None

    def cli(self, *args):
        result = subprocess.run(
            [HOSTD, *args], cwd=self.folder, capture_output=True, text=True, timeout=20
        )
        return (result.stdout or result.stderr).strip()

    def start(self):
        with open(self.log, "a") as log:
            self.process = subprocess.Popen([HOSTD], cwd=self.folder, stdout=log, stderr=log)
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

    def password(self):
        conf = (self.folder / "data/virtual-hostd/mqtt.toml").read_text()
        return tomllib.loads(conf)["password"]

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


def cpu_seconds(pid):
    fields = Path(f"/proc/{pid}/stat").read_text().rsplit(")", 1)[1].split()
    return (int(fields[11]) + int(fields[12])) / os.sysconf("SC_CLK_TCK")


def check_nodes(daemon):
    ids = [daemon.cli("create", f"hub {i}") for i in range(NODES)]
    check(f"create {NODES} nodes", daemon.counts() == (0, NODES, 0))
    for node_id in ids:
        daemon.cli("start", node_id)
    running = daemon.counts() == (NODES, 0, 0) and len(daemon.node_pids()) == NODES
    check(f"start {NODES} nodes", running)
    return ids


async def join_proxies(password, ids):
    proxies = [Proxy(password, i < WS_PROXIES, proxy_id) for i, proxy_id in enumerate(ids)]
    started = time.perf_counter()
    codes = await asyncio.gather(*(proxy.join() for proxy in proxies), return_exceptions=True)
    elapsed = (time.perf_counter() - started) * 1000
    errors = [repr(code) for code in codes if code != ACCEPTED]
    check(f"{PROXIES} proxies join", not errors, f"in {elapsed:.0f} ms")
    if errors:
        sys.exit(f"proxies could not join: {errors[:3]}")
    return proxies


async def check_messages(daemon, proxies):
    pid = daemon.process.pid
    cpu, started = cpu_seconds(pid), time.perf_counter()
    await asyncio.gather(*(proxy.send_messages() for proxy in proxies))
    elapsed = time.perf_counter() - started
    cpu = cpu_seconds(pid) - cpu
    await asyncio.sleep(SETTLE_TIME)

    numbers = [[number for number, _ in proxy.received] for proxy in proxies]
    delays = sorted(delay * 1000 for proxy in proxies for _, delay in proxy.received)
    in_order = all(received == list(range(MESSAGES)) for received in numbers)
    check("all messages arrive in order", in_order, f"{len(delays)}/{PROXIES * MESSAGES}")
    check("no proxy gets a foreign message", not any(proxy.foreign for proxy in proxies))
    if delays:
        p50, p99 = delays[len(delays) // 2], delays[int(len(delays) * 0.99)]
        print(f"info {len(delays) / elapsed:.0f} messages/s, p50 {p50:.1f} ms, p99 {p99:.1f} ms")
        print(f"info daemon CPU {cpu / elapsed * 100:.0f}% of a core")


async def check_access(password, target):
    codes = await asyncio.gather(*(Proxy("wrong", i % 2 == 0).connect() for i in range(20)))
    check("wrong passwords are refused", set(codes) == {BAD_LOGIN})

    count = len(target.received)
    intruder = Proxy(password)
    await intruder.join()
    intruder.publish(target.request_topic, b"0 0")
    await asyncio.sleep(SETTLE_TIME)
    check("foreign publish is blocked", intruder.closed and len(target.received) == count)


async def check_node_crash(daemon, node_id):
    daemon.cli("stop", node_id)
    os.kill(daemon.node_pids()[0], signal.SIGKILL)
    await asyncio.sleep(SETTLE_TIME)
    check("a crash affects only its node", daemon.counts() == (NODES - 2, 1, 1))
    for failed_id in daemon.nodes("failed"):
        daemon.cli("start", failed_id)
    check("a crashed node starts again", daemon.counts() == (NODES - 1, 1, 0))


async def check_keepalive(proxies):
    for _ in range(PINGS):
        for proxy in proxies:
            proxy.send(packet(PINGREQ))
        await asyncio.sleep(PING_INTERVAL)
    alive = all(not proxy.closed and proxy.pongs == PINGS for proxy in proxies)
    check(f"proxies stay connected for {PINGS * PING_INTERVAL} s", alive)


async def check_restart(daemon, password, proxies):
    pids = daemon.node_pids()
    check("shutdown", await daemon.shutdown())
    await asyncio.sleep(SETTLE_TIME)
    check("no node is left behind", not any(Path(f"/proc/{pid}").exists() for pid in pids))
    check("proxies are disconnected", all(proxy.closed for proxy in proxies))

    daemon.start()
    check("restart runs the enabled nodes", daemon.counts() == (NODES - 1, 1, 0))
    await join_proxies(password, [proxy.id for proxy in proxies])
    check("second shutdown", await daemon.shutdown())


async def run(daemon):
    daemon.cli("init")
    daemon.start()
    password = daemon.password()
    node_ids = check_nodes(daemon)
    proxies = await join_proxies(password, [None] * PROXIES)
    await check_messages(daemon, proxies)
    await check_access(password, proxies[0])
    await check_node_crash(daemon, node_ids[0])
    await check_keepalive(proxies)

    nodes = [memory_mb(pid) for pid in daemon.node_pids()]
    print(f"info memory: daemon {memory_mb(daemon.process.pid):.0f} MB", end=", ")
    print(f"{len(nodes)} nodes {sum(nodes):.0f} MB")
    await check_restart(daemon, password, proxies)


def main():
    if not HOSTD.exists():
        sys.exit("run `make build` first")
    for port in (MQTT_PORT, MQTT_WS_PORT):
        with socket.socket() as probe:
            if probe.connect_ex(("127.0.0.1", port)) == 0:
                sys.exit(f"port {port} is in use; stop the running daemon first")

    with tempfile.TemporaryDirectory() as folder:
        daemon = Daemon(Path(folder))
        try:
            asyncio.run(asyncio.wait_for(run(daemon), TEST_TIMEOUT))
        finally:
            daemon.kill()
    print("FAILED" if failures else "PASSED")
    sys.exit(bool(failures))


if __name__ == "__main__":
    main()
