"""The openai backend of llm_provider, offline, against a mock OpenAI-compatible server.

No network and no real key: a small HTTP server on 127.0.0.1 plays the /v1/chat/completions endpoint, checks the
strict JSON-schema form the backend sends, and answers with the shapes a real server gives (plain, JSON schema,
json_object fallback, cut-off JSON, 402, 401, SSE stream).
"""
import json
import sys
import threading
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

import pytest

sys.path.insert(0, str(Path(__file__).resolve().parent.parent))

KEY = "sk-test-" + "b2" * 12  # never a real key
STATE: dict = {}


def _strict_enough(schema, path="$"):
    """OpenAI strict mode: every object must be closed and list all of its properties as required."""
    if not isinstance(schema, dict):
        return None
    if schema.get("type") == "object" and isinstance(schema.get("properties"), dict):
        if schema.get("additionalProperties") is not False:
            return f"{path}: additionalProperties must be false"
        for k in schema["properties"]:
            if k not in (schema.get("required") or []):
                return f"{path}.{k}: must be required"
        for k, sub in schema["properties"].items():
            bad = _strict_enough(sub, f"{path}.{k}")
            if bad:
                return bad
    if isinstance(schema.get("items"), dict):
        bad = _strict_enough(schema["items"], path + "[]")
        if bad:
            return bad
    return None


def _fill(schema):
    """A valid value for the schema the tests use."""
    t = schema.get("type")
    if t == "object":
        return {k: _fill(v) for k, v in (schema.get("properties") or {}).items()}
    if t == "array":
        return [_fill(schema.get("items", {"type": "string"}))]
    if t == "integer":
        return 7
    if t == "number":
        return 1.5
    if t == "boolean":
        return True
    return "x"


class Handler(BaseHTTPRequestHandler):
    def log_message(self, *a):
        pass

    def _send(self, code, obj):
        raw = json.dumps(obj).encode()
        self.send_response(code)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(raw)))
        self.end_headers()
        self.wfile.write(raw)

    def do_POST(self):
        length = int(self.headers.get("Content-Length") or 0)
        body = json.loads(self.rfile.read(length) or b"{}")
        auth = self.headers.get("Authorization") or ""
        with STATE["lock"]:
            STATE["calls"].append({"body": body, "auth": auth[:7]})
            n = len(STATE["calls"])
            mode = dict(STATE["mode"])
        fmt = body.get("response_format") or {}
        kind = fmt.get("type")
        if mode.get("error") == 402:
            return self._send(402, {"error": {"message": "You have no credits remaining.",
                                              "type": "insufficient_quota", "code": "credit_balance_exhausted"}})
        if mode.get("error") == 401:
            return self._send(401, {"error": {"message": "Incorrect API key provided", "type": "invalid_request_error"}})
        if kind == "json_schema":
            bad = _strict_enough(fmt["json_schema"]["schema"])
            if bad:
                return self._send(400, {"error": {"message": f"output_config.format.schema: {bad}"}})
            if mode.get("refuse_schema"):
                return self._send(400, {"error": {"message": "response_format json_schema is not supported"}})
            schema = fmt["json_schema"]["schema"]
        elif kind == "json_object":
            schema = mode.get("schema") or {"type": "object", "properties": {}}
        else:
            schema = None
        if body.get("stream"):
            self.send_response(200)
            self.send_header("Content-Type", "text/event-stream")
            self.end_headers()
            for piece in ("rea", "dy"):
                self.wfile.write(("data: " + json.dumps({"choices": [{"delta": {"content": piece}}]}) + "\n\n").encode())
            self.wfile.write(b"data: [DONE]\n\n")
            return
        if schema is None:
            content, finish = "ok", "stop"
        else:
            content, finish = json.dumps(_fill(schema)), "stop"
            if mode.get("bad_schema"):
                content = json.dumps({"unexpected": True})
            if mode.get("bad_first") and n == 1:
                content = json.dumps({"unexpected": True})
            if mode.get("cut") and n == 1:
                content, finish = content[: max(1, len(content) // 2)], "length"
        self._send(200, {"model": body.get("model"), "choices": [{"message": {"content": content}, "finish_reason": finish}],
                         "usage": {"prompt_tokens": 11, "completion_tokens": 5}})


@pytest.fixture(scope="module")
def mock_base():
    STATE.update(lock=threading.Lock(), calls=[], mode={})
    server = ThreadingHTTPServer(("127.0.0.1", 0), Handler)
    t = threading.Thread(target=server.serve_forever, daemon=True)
    t.start()
    yield f"http://127.0.0.1:{server.server_address[1]}/v1"
    server.shutdown()


@pytest.fixture()
def oa(mock_base, monkeypatch):
    import llm_provider as lp

    with STATE["lock"]:
        STATE["calls"].clear()
        STATE["mode"].clear()
    monkeypatch.setenv("LITMUS_LLM_BACKEND", "openai")
    monkeypatch.setenv("LITMUS_OPENAI_BASE_URL", mock_base)
    monkeypatch.setenv("LITMUS_OPENAI_API_KEY", KEY)
    monkeypatch.setenv("LITMUS_OPENAI_MODEL", "anthropic/claude-opus-5.6")
    monkeypatch.delenv("LITMUS_HUMANIZER_EDITOR", raising=False)
    monkeypatch.setenv("LITMUS_LLM_MODEL", "qwen2.5:7b")
    return lp


SCHEMA = {"type": "object", "properties": {"score": {"type": "integer"}, "why": {"type": "string"}},
          "required": ["score"]}  # why is optional: strict mode has to require it, the check against SCHEMA does not


def last_call():
    with STATE["lock"]:
        return dict(STATE["calls"][-1])


def test_backend_and_model_names(oa, monkeypatch):
    assert oa.backend() == "openai"
    assert oa.served_model(None) == "anthropic/claude-opus-5.6"
    assert oa.served_model("qwen2.5:7b") == "anthropic/claude-opus-5.6"  # an Ollama name maps to the openai model
    assert oa.served_model("anthropic/claude-sonnet-5.6") == "anthropic/claude-sonnet-5.6"  # a caller's choice is kept
    assert oa.base_url() == oa.openai_base()
    monkeypatch.setenv("LITMUS_OPENAI_API_KEY", "")
    monkeypatch.delenv("OPENAI_API_KEY", raising=False)
    assert oa.status()["ok"] is False and "key" in oa.status()["error"]


def test_plain_chat_and_no_key_leak(oa):
    r = oa.chat([{"role": "user", "content": "say ready"}], options={"num_predict": 20})
    assert r.content == "ok" and r.model == "anthropic/claude-opus-5.6"
    call = last_call()
    assert call["auth"] == "Bearer "
    assert call["body"]["model"] == "anthropic/claude-opus-5.6"
    assert call["body"]["max_completion_tokens"] == 20 + oa.openai_reasoning_headroom()


def test_strict_json_schema_is_sent_and_parsed(oa):
    r = oa.chat([{"role": "user", "content": "rate"}], json_schema=SCHEMA, options={"num_predict": 100})
    assert r.data == {"score": 7, "why": "x"}
    sent = last_call()["body"]["response_format"]
    assert sent["type"] == "json_schema" and sent["json_schema"]["strict"] is True
    assert sent["json_schema"]["schema"]["additionalProperties"] is False
    assert set(sent["json_schema"]["schema"]["required"]) == {"score", "why"}
    assert last_call()["body"]["temperature"] == 0


def test_schema_refused_falls_back_to_json_object(oa):
    STATE["mode"].update(refuse_schema=True, schema=SCHEMA)
    r = oa.chat([{"role": "user", "content": "rate"}], json_schema=SCHEMA, options={"num_predict": 100})
    assert r.data == {"score": 7, "why": "x"}
    calls = STATE["calls"]
    assert len(calls) == 2
    assert calls[0]["body"]["response_format"]["type"] == "json_schema"
    assert calls[1]["body"]["response_format"] == {"type": "json_object"}
    assert "score" in calls[1]["body"]["messages"][0]["content"]  # the schema went into the system message


def test_reply_that_misses_a_required_field_falls_back_to_json_object(oa):
    STATE["mode"].update(bad_first=True, schema=SCHEMA)
    r = oa.chat([{"role": "user", "content": "rate"}], json_schema=SCHEMA, options={"num_predict": 100})
    assert r.data == {"score": 7, "why": "x"}
    calls = STATE["calls"]
    assert len(calls) == 2 and calls[1]["body"]["response_format"] == {"type": "json_object"}


def test_a_bad_answer_after_the_fallback_is_an_error(oa):
    STATE["mode"].update(bad_schema=True, schema=SCHEMA)
    with pytest.raises(oa.LLMError) as e:
        oa.chat([{"role": "user", "content": "rate"}], json_schema=SCHEMA, options={"num_predict": 100})
    assert e.value.code == "llm_bad_json" and e.value.status == 502
    assert len(STATE["calls"]) == 2


def test_cut_off_json_is_retried_with_more_room(oa):
    STATE["mode"].update(cut=True, schema=SCHEMA)
    r = oa.chat([{"role": "user", "content": "rate"}], json_schema=SCHEMA, options={"num_predict": 100})
    assert r.data == {"score": 7, "why": "x"}
    calls = STATE["calls"]
    assert len(calls) >= 2 and calls[1]["body"]["max_completion_tokens"] > calls[0]["body"]["max_completion_tokens"]


def test_stream_yields_pieces(oa):
    pieces = list(oa.chat([{"role": "user", "content": "hi"}], stream=True, options={"num_predict": 10}))
    assert "".join(pieces) == "ready"


def test_402_and_401_are_engine_errors(oa):
    STATE["mode"].update(error=402)
    with pytest.raises(oa.LLMError) as e:
        oa.chat([{"role": "user", "content": "hi"}])
    assert e.value.code == "insufficient_credit" and e.value.status == 402
    STATE["mode"].update(error=401)
    with pytest.raises(oa.LLMError) as e:
        oa.chat([{"role": "user", "content": "hi"}])
    assert e.value.code == "llm_error" and e.value.status == 502
    assert KEY not in str(e.value.message) and KEY not in json.dumps(e.value.details)


def test_humanizer_editor_defaults_to_the_openai_model(oa, monkeypatch):
    sys.path.insert(0, str(Path(__file__).resolve().parent.parent / "features" / "humanizer"))
    import hz_core

    assert hz_core._editor_model() == "anthropic/claude-opus-5.6"
    monkeypatch.setenv("LITMUS_HUMANIZER_EDITOR", "anthropic/claude-sonnet-5.6")
    assert hz_core._editor_model() == "anthropic/claude-sonnet-5.6"
    monkeypatch.setenv("LITMUS_LLM_BACKEND", "publik")
    monkeypatch.delenv("LITMUS_HUMANIZER_EDITOR")
    assert hz_core._editor_model() == "anthropic/claude-sonnet-4-6"
