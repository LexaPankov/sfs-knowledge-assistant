#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
"""Local MLX embedding sidecar for the SFS prototype."""

import json
import os
import threading
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

import mlx.core as mx
from mlx_embeddings import generate, load

MODEL_PATH = os.environ.get(
    "SFS_EMBEDDING_MODEL",
    "storage/models/hub/models--mlx-community--Qwen3-Embedding-0.6B-4bit-DWQ/snapshots/6c3ae70858513f1a78e9cdca3cae330d9075cd2a",
)
HOST = os.environ.get("SFS_EMBEDDING_HOST", "127.0.0.1")
PORT = int(os.environ.get("SFS_EMBEDDING_PORT", "8081"))
MODEL, TOKENIZER = load(MODEL_PATH)
# MLX is not safe to drive from several request threads at once: concurrent
# generate() calls can stall each other indefinitely. Requests are still
# accepted concurrently but embedded one at a time.
GENERATE_LOCK = threading.Lock()


class Handler(BaseHTTPRequestHandler):
    def do_POST(self):
        if self.path != "/embed":
            self.send_error(404)
            return
        try:
            size = int(self.headers.get("Content-Length", "0"))
            body = json.loads(self.rfile.read(size))
            texts = body.get("texts")
            if not isinstance(texts, list) or not all(isinstance(x, str) for x in texts):
                raise ValueError("texts must be an array of strings")
            with GENERATE_LOCK:
                output = generate(MODEL, TOKENIZER, texts, max_length=512)
                vectors = output.text_embeds
                mx.eval(vectors)
                payload = vectors.tolist()
            response = json.dumps({"vectors": payload}).encode()
            self.send_response(200)
            self.send_header("Content-Type", "application/json")
            self.send_header("Content-Length", str(len(response)))
            self.end_headers()
            self.wfile.write(response)
        except Exception as exc:
            response = json.dumps({"error": str(exc)}).encode()
            self.send_response(400)
            self.send_header("Content-Type", "application/json")
            self.send_header("Content-Length", str(len(response)))
            self.end_headers()
            self.wfile.write(response)

    def log_message(self, fmt, *args):
        print(fmt % args, flush=True)


print(f"Loading {MODEL_PATH}", flush=True)
print(f"MLX embedder listening on http://{HOST}:{PORT}", flush=True)
ThreadingHTTPServer((HOST, PORT), Handler).serve_forever()
