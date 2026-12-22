"""What each program of the test's user asks of the network (#5224): one
JSON line for each connection, request and refused handshake, with the
program that opened it, in flows.jsonl. The AI providers' APIs and the
places reports go to are answered here: the run's data is made up."""
import json, os, subprocess, time
from mitmproxy import http

P = os.environ.get("PROBE", "/root/probe")
OUT = open(P + "/flows.jsonl", "a", buffering=1, encoding="utf8")
OWNERS = {}
TOKEN = os.environ.get("PROBE_GH")   # the run's own, which reads this public repository

def phase():
    try:
        return open(P + "/phase").read().strip()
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

def owner_by_psutil(port):
    import psutil
    for one in psutil.net_connections("tcp"):
        if one.laddr and one.laddr.port == port and one.pid and one.pid != os.getpid():
            said, who = [], psutil.Process(one.pid)
            while who and len(said) < 8:
                try:
                    said.append(" ".join(who.cmdline())[:300] or who.name())
                    who = who.parent()
                except psutil.Error:
                    break
            return said
    return []

def owner(port):
    if not os.path.isdir("/proc/self"):
        try:
            return owner_by_psutil(port)
        except Exception as error:
            return [f"unknown: {type(error).__name__}"]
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
        return (message.get_text(strict=False) or "")[:400000]
    except ValueError:
        return f"<{len(message.raw_content or b'')} bytes>"

def sse(events):
    body = "".join(f"event: {e['type']}\ndata: {json.dumps(e)}\n\n" for e in events)
    return http.Response.make(200, body.encode(), {"content-type": "text/event-stream"})

SAID = "Done, by the stand-in."

def anthropic(r):
    if not r.path.startswith("/v1/messages") or "count_tokens" in r.path:
        return http.Response.make(200 if "count_tokens" in r.path else 404, b'{"input_tokens": 10}', {"content-type": "application/json"})
    asked = json.loads(r.get_text() or "{}")
    message = {"id": "msg_probe", "type": "message", "role": "assistant", "model": asked.get("model", "claude"),
               "stop_sequence": None, "usage": {"input_tokens": 10, "output_tokens": 5}}
    if not asked.get("stream"):
        return http.Response.make(200, json.dumps({**message, "stop_reason": "end_turn", "content": [{"type": "text", "text": SAID}]}).encode(), {"content-type": "application/json"})
    return sse([{"type": "message_start", "message": {**message, "content": [], "stop_reason": None}},
                {"type": "content_block_start", "index": 0, "content_block": {"type": "text", "text": ""}},
                {"type": "content_block_delta", "index": 0, "delta": {"type": "text_delta", "text": SAID}},
                {"type": "content_block_stop", "index": 0},
                {"type": "message_delta", "delta": {"stop_reason": "end_turn", "stop_sequence": None}, "usage": {"output_tokens": 5}},
                {"type": "message_stop"}])

def openai(r):
    if not r.path.startswith("/v1/responses") or r.method != "POST":
        return http.Response.make(404, b"{}", {"content-type": "application/json"})
    item = {"type": "message", "id": "msg_probe", "role": "assistant", "status": "completed",
            "content": [{"type": "output_text", "text": SAID, "annotations": []}]}
    answer = {"id": "resp_probe", "object": "response", "status": "completed", "output": [item],
              "usage": {"input_tokens": 10, "output_tokens": 5, "total_tokens": 15,
                        "input_tokens_details": {"cached_tokens": 0}, "output_tokens_details": {"reasoning_tokens": 0}}}
    return sse([{"type": "response.created", "response": {**answer, "status": "in_progress", "output": []}},
                {"type": "response.output_item.added", "output_index": 0, "item": {**item, "content": [], "status": "in_progress"}},
                {"type": "response.output_text.delta", "item_id": "msg_probe", "output_index": 0, "content_index": 0, "delta": SAID},
                {"type": "response.output_item.done", "output_index": 0, "item": item},
                {"type": "response.completed", "response": answer}])

# Answered here, so no made-up data and no made-up key reaches anyone.
HERE = {"api.anthropic.com": anthropic, "api.openai.com": openai}
QUIET = ("posthog.com", "statsig", "sentry.io", "datadoghq.com", "ab.chatgpt.com")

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
        host = flow.request.pretty_host
        flow.metadata["headers"] = dict(flow.request.headers)   # as the program sent them
        # GitHub answers a runner's shared address too few times an hour.
        if host == "api.github.com" and TOKEN and "authorization" not in flow.request.headers:
            flow.request.headers["authorization"] = f"Bearer {TOKEN}"
        if host in HERE:
            flow.response = HERE[host](flow.request)
        elif any(one in host for one in QUIET):
            flow.response = http.Response.make(200, b'{"status":1}', {"content-type": "application/json"})

    def response(self, flow):
        r = flow.request
        put("request", flow.client_conn, method=r.method, url=r.pretty_url, headers=flow.metadata.get("headers") or {},
            sent=len(r.raw_content or b""), body=text(r), status=flow.response.status_code,
            got=len(flow.response.raw_content or b"") if flow.response.raw_content else flow.response.headers.get("content-length"),
            answer=text(flow.response)[:300])

    def tcp_start(self, flow):
        put("tcp", flow.client_conn, to=list(flow.server_conn.address or []))

addons = [Leaves()]
