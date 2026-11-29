# Coiman's WebSocket client for Python 3, with nothing but its standard library, given to it on
# its standard input. It connects to the one address in COIMAN_WS, sends the files that appear in
# the outbox folder (and deletes each), and prints what happens, one JSON object a line.
import base64
import hashlib
import json
import os
import re
import socket
import struct
import sys
import threading
import time
from urllib.parse import urlsplit

given = json.loads(os.environ.pop("COIMAN_WS"))
TEXT, BYTES, A_SECOND, LARGEST = 65536, 2048, 100, 16 << 20
lock = threading.Lock()
state = {"over": False}


# A secret is put in here, from the environment: it never lies in the outbox.
def fill(s):
    return re.sub(r"\{\{\$processEnv\s+%?(\w+)\s*\}\}", lambda m: os.environ.get(m.group(1), m.group(0)), s)


def say(**o):
    line = json.dumps(dict(at=int(time.time() * 1000), **o)) + "\n"
    with lock:
        try:
            sys.stdout.write(line)
            sys.stdout.flush()
        except OSError:
            os._exit(1)  # Coiman is gone.


def leave(code):
    sys.stdout.flush()
    os._exit(code)


def fail(why):
    say(t="error", why=str(why))
    leave(1)


def connect():
    u = urlsplit(given["url"])
    secure = u.scheme == "wss"
    port = u.port or (443 if secure else 80)
    s = socket.create_connection((u.hostname, port), timeout=15)
    if secure:
        import ssl

        s = ssl.create_default_context().wrap_socket(s, server_hostname=u.hostname)
    host = "[%s]" % u.hostname if ":" in u.hostname else u.hostname
    if u.port:
        host += ":%d" % u.port
    key = base64.b64encode(os.urandom(16)).decode()
    lines = ["GET %s HTTP/1.1" % ((u.path or "/") + ("?" + u.query if u.query else "")), "Host: " + host]
    lines += ["Upgrade: websocket", "Connection: Upgrade", "Sec-WebSocket-Version: 13", "Sec-WebSocket-Key: " + key]
    if given["protocols"]:
        lines.append("Sec-WebSocket-Protocol: " + ", ".join(given["protocols"]))
    lines += ["%s: %s" % (k, v) for k, v in given["headers"]]
    s.sendall(("\r\n".join(lines) + "\r\n\r\n").encode("utf-8"))
    f = s.makefile("rb")
    status = f.readline(65536).decode("latin-1").strip()
    headers = {}
    while True:
        line = f.readline(65536).decode("latin-1").strip()
        if not line or len(headers) > 200:
            break
        k, _, v = line.partition(":")
        headers[k.strip().lower()] = v.strip()
    if status.split(" ")[1:2] != ["101"]:
        raise OSError("The server answered %s, not 101 Switching Protocols" % (status or "nothing"))
    want = base64.b64encode(hashlib.sha1((key + "258EAFA5-E914-47DA-95CA-C5AB0DC85B11").encode()).digest()).decode()
    if headers.get("sec-websocket-accept") != want:
        raise OSError("The server's Sec-WebSocket-Accept is wrong: it isn't a WebSocket server")
    protocol = headers.get("sec-websocket-protocol", "")
    if protocol and protocol not in given["protocols"]:
        raise OSError("The server chose the subprotocol %s, which wasn't offered" % protocol)
    s.settimeout(None)
    return s, f, protocol


sending = threading.Lock()


def send(s, op, data):
    head = bytes([0x80 | op])
    n = len(data)
    if n < 126:
        head += bytes([0x80 | n])
    elif n < 65536:
        head += bytes([0x80 | 126]) + struct.pack("!H", n)
    else:
        head += bytes([0x80 | 127]) + struct.pack("!Q", n)
    mask = os.urandom(4)
    body = bytes(a ^ b for a, b in zip(data, (mask * (n // 4 + 1))[:n]))
    with sending:
        s.sendall(head + mask + body)


def exactly(f, n):
    data = f.read(n)
    if len(data) < n:
        raise EOFError
    return data


count = {"shown": 0, "skipped": 0}


def arrived(op, data):
    count["shown"] += 1
    if count["shown"] > A_SECOND:
        count["skipped"] += 1
    elif op == 1:
        say(t="in", size=len(data), data=data.decode("utf-8")[:TEXT])
    else:
        say(t="in", size=len(data), hex=data[:BYTES].hex())


def skipped():
    if count["skipped"]:
        say(t="skipped", n=count["skipped"])
    count["shown"] = count["skipped"] = 0


def close(s, code, reason):
    # The code goes back to the server, and is said once.
    if not state["over"]:
        state["over"] = True
        try:
            send(s, 8, struct.pack("!H", 1000 if code in (1005, 1006) else code))
        except OSError:
            pass
        skipped()
        say(t="close", code=code, reason=reason)
        leave(0)


def receive(s, f):
    parts, first = [], 0
    try:
        while True:
            a, b = exactly(f, 2)
            op, n = a & 15, b & 127
            if a & 0x70 or b & 0x80:
                return close(s, 1002, "the server broke the protocol")
            if n == 126:
                (n,) = struct.unpack("!H", exactly(f, 2))
            elif n == 127:
                (n,) = struct.unpack("!Q", exactly(f, 8))
            if n > LARGEST or sum(map(len, parts)) + n > LARGEST:
                return close(s, 1009, "a message larger than 16 MB came")
            data = exactly(f, n)
            if op == 8:
                code = struct.unpack("!H", data[:2])[0] if n >= 2 else 1005
                return close(s, code, data[2:].decode("utf-8", "replace"))
            if op == 9:
                send(s, 10, data)
            elif op in (0, 1, 2):
                if op:
                    parts, first = [], op
                parts.append(data)
                if a & 0x80:
                    arrived(first, b"".join(parts))
                    parts = []
    except UnicodeDecodeError:
        close(s, 1007, "a text that isn't UTF-8 came")
    except (OSError, EOFError, ValueError):
        close(s, 1006, "")


def main():
    try:
        s, f, protocol = connect()
    except Exception as e:
        fail(e)
    say(t="open", protocol=protocol)
    threading.Thread(target=receive, args=(s, f), daemon=True).start()
    tick, closing = time.time(), None
    while not state["over"]:
        time.sleep(0.04)
        now = time.time()
        if now - tick > 1:
            tick = now
            skipped()
        if closing and now - closing > 3:
            say(t="close", code=1006, reason="the server did not answer the close")
            leave(0)
        try:
            names = sorted(n for n in os.listdir(given["outbox"]) if n.endswith(".json"))
        except OSError:
            # The folder is gone: so is the panel.
            send(s, 8, struct.pack("!H", 1000))
            leave(0)
        for n in names:
            path = os.path.join(given["outbox"], n)
            try:
                with open(path, encoding="utf-8") as file:
                    m = json.load(file)
                os.remove(path)
            except (OSError, ValueError):
                break  # Not all there yet.
            try:
                if m.get("close"):
                    closing = now
                    send(s, 8, struct.pack("!H", 1000))
                else:
                    data = bytes.fromhex(m["hex"]) if "hex" in m else fill(m["text"]).encode("utf-8")
                    send(s, 2 if "hex" in m else 1, data)
                    say(t="out", size=len(data), id=m["id"])
            except OSError:
                say(t="unsent", id=m.get("id"))
    time.sleep(1)  # The other thread says the end and leaves.


main()
