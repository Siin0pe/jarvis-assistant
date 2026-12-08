#!/usr/bin/env python3
"""A fake llama-server for running the app without a model (JAR-141).

It takes llama-server's arguments (only --host and --port are read), answers
GET /health, and streams on POST /v1/chat/completions the same scripted
answers as the shell's tests (crates/jarvis-shell/src-tauri/tests/support/
fake_llama.rs):

- a request that carries a tool's result gets "C'est affiché.", or
  "D'accord, je n'affiche rien." when the user refused the call;
- "Montre ..." gets one call of the core's ui.show, so a card opens when
  every call is asked (validation = "all" in permissions.toml);
- "Raconte ..." gets a long answer, one word every 120 ms, to interrupt;
- anything else gets a short answer, word by word.

A written answer is timed as llama-server times it: `timings` on every chunk
when the request asks `timings_per_token`, then the usage chunk, with the
speed the words really came at (0 for the first one, as llama-server).

FAKE_LLAMA_LOAD_SECONDS=N (or --load-seconds N) makes /health answer 503
for N seconds, as llama-server does while it loads its model: a request
typed meanwhile is refused.

Standard library only. Point the app at it with JARVIS_LLAMA_SERVER
(docs/setup.md, "Running the app without a model").
"""

import argparse
import json
import os
import time
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

ANSWER = "Bonjour, je suis Jarvis. Je réponds mot à mot, comme le vrai modèle."
AFTER_TOOL = "C'est affiché."
REFUSED = "D'accord, je n'affiche rien."
STORY = (
    "Il était une fois un assistant qui parlait tout bas dans une pièce "
    "calme, et qui racontait des histoires sans fin à qui voulait bien "
    "les écouter, mot après mot, jusqu'à ce qu'on lui demande de se taire. "
) * 4
PACE_S = 0.12
READY_AT = 0.0


def chunk(delta, finish=None, timings=None):
    payload = {"choices": [{"index": 0, "delta": delta, "finish_reason": finish}]}
    if timings is not None:
        payload["timings"] = timings
    return f"data: {json.dumps(payload, ensure_ascii=False)}\n\n".encode()


def words(text):
    parts = text.split(" ")
    return [part + (" " if i < len(parts) - 1 else "") for i, part in enumerate(parts) if part]


class Handler(BaseHTTPRequestHandler):
    protocol_version = "HTTP/1.1"

    def log_message(self, format, *args):  # noqa: A002 - the base class's name
        pass

    def do_GET(self):
        loading = time.monotonic() < READY_AT
        body = b'{"error":{"code":503,"message":"Loading model"}}' if loading else b'{"status":"ok"}'
        self.send_response(503 if loading else 200)
        self.send_header("content-type", "application/json")
        self.send_header("content-length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    def do_POST(self):
        length = int(self.headers.get("content-length", "0"))
        request = json.loads(self.rfile.read(length) or b"{}")
        messages = request.get("messages", [])
        self.send_response(200)
        self.send_header("content-type", "text/event-stream")
        self.send_header("connection", "close")
        self.end_headers()
        try:
            self.per_token = request.get("timings_per_token", False)
            self.stream(messages)
        except (BrokenPipeError, ConnectionResetError):
            # The app interrupted the turn and closed the connection.
            pass
        self.close_connection = True

    def stream(self, messages):
        tools = [json.dumps(m.get("content", "")) for m in messages if m.get("role") == "tool"]
        if tools:
            refused = "the user refused" in tools[-1]
            self.say(words(REFUSED if refused else AFTER_TOOL))
            return
        last = next((m for m in reversed(messages) if m.get("role") == "user"), {})
        content = json.dumps(last.get("content", ""), ensure_ascii=False)
        if "Montre" in content:
            call = {
                "tool_calls": [
                    {
                        "index": 0,
                        "id": "call_0",
                        "type": "function",
                        "function": {"name": "ui.show", "arguments": '{"view":"fullscreen"}'},
                    }
                ]
            }
            self.wfile.write(chunk(call) + chunk({}, "tool_calls") + b"data: [DONE]\n\n")
            return
        self.say(words(STORY if "Raconte" in content else ANSWER))

    def say(self, pieces):
        started = None
        timings = {"predicted_per_second": 0.0}
        for count, piece in enumerate(pieces):
            now = time.monotonic()
            if started is None:
                started = now
            else:
                timings = {"predicted_per_second": count / (now - started)}
            self.wfile.write(chunk({"content": piece}, timings=timings if self.per_token else None))
            self.wfile.flush()
            time.sleep(PACE_S)
        usage = {
            "choices": [],
            "usage": {"prompt_tokens": 120, "completion_tokens": len(pieces)},
            "timings": timings,
        }
        self.wfile.write(
            chunk({}, "stop") + f"data: {json.dumps(usage)}\n\n".encode() + b"data: [DONE]\n\n"
        )


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--host", default="127.0.0.1")
    parser.add_argument("--port", type=int, default=8080)
    parser.add_argument(
        "--load-seconds", type=float, default=float(os.environ.get("FAKE_LLAMA_LOAD_SECONDS", "0"))
    )
    args, _ignored = parser.parse_known_args()
    global READY_AT
    READY_AT = time.monotonic() + args.load_seconds
    ThreadingHTTPServer((args.host, args.port), Handler).serve_forever()


if __name__ == "__main__":
    main()
