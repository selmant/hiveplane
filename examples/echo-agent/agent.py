#!/usr/bin/env python3
"""
Deterministic Hiveplane example agent.

This agent runs a tiny Ollama-compatible mock on localhost:11434, executes tasks
by calling the injected proxy sidecar via OLLAMA_BASE_URL, and patches task
result annotations back onto the pod.
"""

import json
import os
import signal
import ssl
import sys
import threading
import time
import urllib.error
import urllib.request
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

# Read injected environment
NAMESPACE = os.environ.get("HIVEPLANE_NAMESPACE", "default")
POD_NAME = os.environ.get("HOSTNAME", "unknown")
AGENT_NAME = os.environ.get("HIVEPLANE_AGENT_NAME", "unknown")
OLLAMA_BASE_URL = os.environ.get("OLLAMA_BASE_URL", "http://localhost:9099/ollama")
MODEL_NAME = os.environ.get("ECHO_MODEL", "gpt-4o")

# K8s API access from within a pod
K8S_HOST = os.environ.get("KUBERNETES_SERVICE_HOST", "kubernetes.default.svc")
K8S_PORT = os.environ.get("KUBERNETES_SERVICE_PORT", "443")
TOKEN_PATH = "/var/run/secrets/kubernetes.io/serviceaccount/token"
CA_PATH = "/var/run/secrets/kubernetes.io/serviceaccount/ca.crt"

BASE_URL = f"https://{K8S_HOST}:{K8S_PORT}"

MOCK_PORT = 11434
running = True
mock_server = None
MOCK_STATE = {"last_request": None}
MOCK_LOCK = threading.Lock()


def log(message):
    print(f"[agent] {message}", flush=True)


def signal_handler(sig, _frame):
    global running
    log(f"received signal {sig}, shutting down")
    running = False
    if mock_server is not None:
        mock_server.shutdown()


signal.signal(signal.SIGTERM, signal_handler)
signal.signal(signal.SIGINT, signal_handler)


def extract_text(content):
    if isinstance(content, str):
        return content
    if isinstance(content, list):
        parts = []
        for item in content:
            if isinstance(item, dict):
                if item.get("type") == "text":
                    parts.append(str(item.get("text", "")))
                else:
                    parts.append(str(item.get("content", "")))
            else:
                parts.append(str(item))
        return "".join(parts)
    if isinstance(content, dict):
        return str(content.get("text", content.get("content", "")))
    return ""


class OllamaMockHandler(BaseHTTPRequestHandler):
    def log_message(self, _format, *_args):
        return

    def do_POST(self):
        if self.path != "/api/chat":
            self.send_error(404, "unknown path")
            return

        content_length = int(self.headers.get("Content-Length", "0"))
        raw_body = self.rfile.read(content_length)

        try:
            payload = json.loads(raw_body.decode("utf-8") if raw_body else "{}")
        except json.JSONDecodeError:
            self.send_error(400, "invalid json")
            return

        messages = payload.get("messages", [])
        recovered_messages = messages[:-1] if len(messages) > 1 else []
        recovered_preview = ""
        if recovered_messages:
            recovered_preview = extract_text(
                recovered_messages[0].get("content", "")
                if isinstance(recovered_messages[0], dict)
                else recovered_messages[0]
            )[:120]

        prompt = ""
        for message in reversed(messages):
            if isinstance(message, dict) and message.get("role") == "user":
                prompt = extract_text(message.get("content", ""))
                break
        if not prompt and messages:
            last_message = messages[-1]
            if isinstance(last_message, dict):
                prompt = extract_text(last_message.get("content", ""))

        with MOCK_LOCK:
            MOCK_STATE["last_request"] = {
                "message_count": len(messages),
                "recovered_count": len(recovered_messages),
                "recovered_preview": recovered_preview,
                "prompt": prompt,
            }

        response = {
            "model": payload.get("model", MODEL_NAME),
            "message": {
                "role": "assistant",
                "content": f"Echo from {AGENT_NAME}: {prompt}",
            },
            "done": True,
            "prompt_eval_count": max(1, len(messages) * 12),
            "eval_count": max(1, len(prompt.split())),
        }
        response_body = json.dumps(response).encode("utf-8")

        self.send_response(200)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(response_body)))
        self.end_headers()
        self.wfile.write(response_body)


def start_mock_server():
    global mock_server
    mock_server = ThreadingHTTPServer(("0.0.0.0", MOCK_PORT), OllamaMockHandler)
    thread = threading.Thread(target=mock_server.serve_forever, daemon=True)
    thread.start()
    log(f"mock upstream listening on 0.0.0.0:{MOCK_PORT}")


def pop_mock_observation():
    with MOCK_LOCK:
        observation = MOCK_STATE.get("last_request")
        MOCK_STATE["last_request"] = None
    return observation or {
        "message_count": 0,
        "recovered_count": 0,
        "recovered_preview": "",
        "prompt": "",
    }


def k8s_request(method, path, body=None):
    with open(TOKEN_PATH, encoding="utf-8") as token_file:
        token = token_file.read().strip()

    url = f"{BASE_URL}{path}"
    headers = {
        "Authorization": f"Bearer {token}",
        "Content-Type": "application/merge-patch+json" if method == "PATCH" else "application/json",
    }

    data = json.dumps(body).encode("utf-8") if body else None
    request = urllib.request.Request(url, data=data, headers=headers, method=method)

    context = ssl.create_default_context(cafile=CA_PATH)
    with urllib.request.urlopen(request, context=context) as response:
        return json.loads(response.read())


def get_my_annotations():
    pod = k8s_request("GET", f"/api/v1/namespaces/{NAMESPACE}/pods/{POD_NAME}")
    return pod.get("metadata", {}).get("annotations", {})


def patch_annotations(annotations):
    k8s_request(
        "PATCH",
        f"/api/v1/namespaces/{NAMESPACE}/pods/{POD_NAME}",
        {"metadata": {"annotations": annotations}},
    )


def read_configmap(name):
    configmap = k8s_request("GET", f"/api/v1/namespaces/{NAMESPACE}/configmaps/{name}")
    return configmap.get("data", {})


def execute_task(task_name, prompt, attempt):
    request_body = {
        "model": MODEL_NAME,
        "messages": [{"role": "user", "content": prompt}],
        "stream": False,
    }
    request = urllib.request.Request(
        f"{OLLAMA_BASE_URL}/api/chat",
        data=json.dumps(request_body).encode("utf-8"),
        headers={"Content-Type": "application/json"},
        method="POST",
    )

    try:
        with urllib.request.urlopen(request, timeout=15) as response:
            payload = json.loads(response.read())
    except urllib.error.HTTPError as exc:
        detail = exc.read().decode("utf-8", errors="replace")
        raise RuntimeError(f"proxy request failed: {exc.code} {detail}") from exc

    observation = pop_mock_observation()
    recovered_count = observation.get("recovered_count", 0)
    recovered = recovered_count > 0
    preview = observation.get("recovered_preview", "").replace("\n", " ")[:120]
    log(
        "RECOVERY_MARKER "
        f"task={task_name} attempt={attempt} recovered={'true' if recovered else 'false'} "
        f"count={recovered_count} preview={preview}"
    )

    if "RETRY_ONCE" in prompt and attempt == 1:
        raise RuntimeError("intentional first-attempt failure after proxy request")

    if "ALWAYS_FAIL" in prompt:
        raise RuntimeError(f"intentional always-fail at attempt {attempt}")

    if "SLOW_RESPONSE" in prompt:
        log(f"task {task_name} sleeping 90s to trigger timeout enforcement")
        time.sleep(90)

    message = payload.get("message", {})
    content = message.get("content", "")
    if not content:
        raise RuntimeError("mock upstream returned empty assistant content")
    return content


def main():
    start_mock_server()
    log(
        "starting "
        f"agent={AGENT_NAME} pod={POD_NAME} ns={NAMESPACE} "
        f"proxy={OLLAMA_BASE_URL}"
    )

    last_assignment_key = None

    while running:
        try:
            annotations = get_my_annotations()
            task_name = annotations.get("hiveplane.dev/assigned-task")

            if task_name:
                configmap_name = annotations.get("hiveplane.dev/task-input-configmap", "")
                configmap_data = read_configmap(configmap_name) if configmap_name else {}
                attempt = int(
                    annotations.get("hiveplane.dev/task-attempt")
                    or configmap_data.get("taskAttempt", "1")
                )
                assignment_key = f"{task_name}:{attempt}"

                if assignment_key == last_assignment_key:
                    time.sleep(2)
                    continue

                prompt = configmap_data.get("prompt", "")
                log(f"received task={task_name} attempt={attempt} configmap={configmap_name}")

                try:
                    result = execute_task(task_name, prompt, attempt)
                    log(f"task {task_name} attempt={attempt} succeeded: {result[:120]}")
                    patch_annotations({
                        "hiveplane.dev/task-result": "succeeded",
                        "hiveplane.dev/task-output": result,
                    })
                except Exception as exc:  # pylint: disable=broad-except
                    log(f"task {task_name} attempt={attempt} failed: {exc}")
                    patch_annotations({
                        "hiveplane.dev/task-result": "failed",
                        "hiveplane.dev/task-error": str(exc),
                    })

                last_assignment_key = assignment_key
            else:
                last_assignment_key = None

        except Exception as exc:  # pylint: disable=broad-except
            print(f"[agent] error: {exc}", file=sys.stderr, flush=True)

        time.sleep(2)

    log("shutdown complete")


if __name__ == "__main__":
    main()
