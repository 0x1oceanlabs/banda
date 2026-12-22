"""What each program of the test's user asks of the network (#5224): one
JSON line for each connection, request and refused handshake, with the
program that opened it, in flows.jsonl. PostHog is answered here and
nothing is sent to it: the run's data is made up."""
import json, os, subprocess, time
from mitmproxy import http

OUT = open("/root/probe/flows.jsonl", "a", buffering=1)
OWNERS = {}

def phase():
    try:
        return open("/root/probe/phase").read().strip()
    except OSError:
        return "?"

def chain(pid):
    said = []
    for _ in range(8):
        try:
            cmd = open(f"/proc/{pid}/cmdline", "rb").read().replace(b"\0", b" ").decode("utf8", "replace").strip()
            parent = int(open(f"/proc/{pid}/stat").read().rsplit(")", 1)[1].split()[1])
        except (OSError, ValueError):
            break
        said.append(cmd[:300])
        if parent <= 1:
            break
        pid = parent
    return said

def owner(port):
    said = subprocess.run(["ss", "-Htnp", f"sport = :{port}"], capture_output=True, text=True).stdout
    for line in said.splitlines():
        if "pid=" in line:
            return chain(int(line.split("pid=")[1].split(",")[0]))
    return []

def put(kind, client, **more):
    OUT.write(json.dumps({"t": round(time.time(), 1), "phase": phase(), "kind": kind,
                          "by": OWNERS.get(client.id, []), **more}) + "\n")

def text(message):
    try:
        return (message.get_text(strict=False) or "")[:20000]
    except ValueError:
        return f"<{len(message.raw_content or b'')} bytes>"

class Leaves:
    def client_connected(self, client):
        OWNERS[client.id] = owner(client.peername[1])

    def server_connect(self, data):
        put("connect", data.client, to=list(data.server.address or []))

    def tls_clienthello(self, data):
        put("tls", data.context.client, sni=data.context.client.sni or data.client_hello.sni)

    def tls_failed_client(self, data):
        put("untrusted", data.conn, sni=data.conn.sni, why=str(data.conn.error))

    def request(self, flow):
        if "posthog.com" in flow.request.pretty_host:
            flow.response = http.Response.make(200, b'{"status":1}', {"content-type": "application/json"})
            self.response(flow)

    def response(self, flow):
        r = flow.request
        put("request", flow.client_conn, method=r.method, url=r.pretty_url, headers=dict(r.headers),
            sent=len(r.raw_content or b""), body=text(r), status=flow.response.status_code,
            got=len(flow.response.raw_content or b"") if flow.response.raw_content else flow.response.headers.get("content-length"),
            answer=text(flow.response)[:300])

    def tcp_start(self, flow):
        put("tcp", flow.client_conn, to=list(flow.server_conn.address or []))

addons = [Leaves()]
