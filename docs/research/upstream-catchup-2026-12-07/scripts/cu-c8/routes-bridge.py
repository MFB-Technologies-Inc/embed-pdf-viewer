#!/usr/bin/env python3
"""CU-C8 (2026-12-07), new. Runs platforms/android/tests/signature-routes.mjs in the dev
container and makes it reachable from the Mac, so the Swift route tests can run without
Node on the host.

    routes-bridge.py <container> <container checkout> [host port]

It starts the helper with `docker exec -i` (the helper stops when its standard input
closes), reads its `READY <port>` line, and listens on 127.0.0.1:<host port> (default
47801). Each connection it accepts is relayed over its own `docker exec -i <container>
node -e ...` to 127.0.0.1:<port> inside the container. It prints `READY
http://127.0.0.1:<host port>` once listening; the iOS simulator and macOS tests reach
that address. Stop it with Ctrl-C or SIGTERM.
"""
import signal
import socket
import subprocess
import sys
import threading

container, checkout = sys.argv[1], sys.argv[2]
host_port = int(sys.argv[3]) if len(sys.argv) > 3 else 47801

helper = subprocess.Popen(
    ['docker', 'exec', '-i', '-w', checkout, container, 'node', 'platforms/android/tests/signature-routes.mjs', checkout],
    stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True)
line = helper.stdout.readline().strip()
if not line.startswith('READY '):
    sys.exit(f'helper did not start: {line!r}')
inner = int(line.split()[1])

RELAY = ("const s=require('net').connect(%d,'127.0.0.1');process.stdin.pipe(s);s.pipe(process.stdout);"
         "s.on('close',()=>process.exit(0));s.on('error',()=>process.exit(1));" % inner)


def pump(source, sink, done):
    try:
        while chunk := source(65536):
            sink(chunk)
    except OSError:
        pass
    finally:
        done()


def serve(conn):
    relay = subprocess.Popen(['docker', 'exec', '-i', container, 'node', '-e', RELAY],
                             stdin=subprocess.PIPE, stdout=subprocess.PIPE)

    def to_relay(chunk):
        relay.stdin.write(chunk)
        relay.stdin.flush()

    def close_relay_in():
        try:
            relay.stdin.close()
        except OSError:
            pass

    def close_conn():
        try:
            conn.shutdown(socket.SHUT_WR)
        except OSError:
            pass

    a = threading.Thread(target=pump, args=(conn.recv, to_relay, close_relay_in), daemon=True)
    b = threading.Thread(target=pump, args=(relay.stdout.read1, conn.sendall, close_conn), daemon=True)
    a.start(); b.start(); b.join()
    conn.close()
    relay.wait()


def stop(*_):
    helper.stdin.close()
    helper.wait()
    sys.exit(0)


signal.signal(signal.SIGTERM, stop)
server = socket.create_server(('127.0.0.1', host_port))
print(f'READY http://127.0.0.1:{host_port}', flush=True)
try:
    while True:
        conn, _ = server.accept()
        threading.Thread(target=serve, args=(conn,), daemon=True).start()
except KeyboardInterrupt:
    stop()
