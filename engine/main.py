"""GPTHero engine HTTP service (FastAPI). Start with engine/run.sh; see docs/ENGINE.md."""
import hashlib
import hmac
import json
import logging
import os
import threading
import time
import uuid
from typing import List, Optional

from fastapi import FastAPI, File, Request, UploadFile
from fastapi.exceptions import RequestValidationError
from fastapi.middleware.cors import CORSMiddleware
from fastapi.responses import JSONResponse
from pydantic import BaseModel, ConfigDict, Field
from starlette.exceptions import HTTPException as StarletteHTTPException

import llm_provider
from litmus_engine import VERSION, config, features, model
from litmus_engine.detect import DetectError, detect, validate
from litmus_engine.extract import SUPPORTED, ExtractError, extract

logging.basicConfig(level=logging.INFO, format="%(asctime)s %(levelname)s %(name)s: %(message)s")
log = logging.getLogger("litmus")
STARTED = time.time()


class PublikKeyMiddleware:
    """Hosted version: the web app sends the person's publik key in `x-publik-key`. The key goes into a context
    variable for the whole request (streamed answers and thread pools included), so that llm_provider pays each
    LLM call with that person's balance. The key is never logged. Pure ASGI: the variable is reset only after
    the last byte of the answer was sent."""

    def __init__(self, app):
        self.app = app

    async def __call__(self, scope, receive, send):
        if scope.get("type") != "http":
            return await self.app(scope, receive, send)
        key = None
        for name, value in scope.get("headers") or []:
            if name == b"x-publik-key":
                key = value.decode("latin-1")
                break
        token = llm_provider.set_request_key(key)
        try:
            await self.app(scope, receive, send)
        finally:
            llm_provider.reset_request_key(token)


app = FastAPI(title="GPTHero engine", version=VERSION,
              description="AI-text detection with the open-source Vanguard model. See docs/ENGINE.md.")
app.add_middleware(
    CORSMiddleware,
    allow_origin_regex=r"^https?://(localhost|127\.0\.0\.1|\[::1\])(:\d+)?$",
    allow_methods=["*"], allow_headers=["*"], allow_credentials=False,
)
app.add_middleware(PublikKeyMiddleware)


@app.middleware("http")
async def _require_secret(request: Request, call_next):
    """Hosted engine: only callers with the shared secret get in (the web app and the publik API)."""
    if config.ENGINE_SECRET:
        given = request.headers.get("authorization", "")
        if not hmac.compare_digest(given.encode(), ("Bearer " + config.ENGINE_SECRET).encode()):
            return JSONResponse(status_code=401, content={"error": {"code": "unauthorized", "message": "Missing or wrong engine key."}})
    elif config.HOSTED:
        return JSONResponse(status_code=503, content={"error": {"code": "not_configured", "message": "This engine has no key configured."}})
    return await call_next(request)


def err(status, code, message, details=None):
    body = {"error": {"code": code, "message": message}}
    if details:
        body["error"]["details"] = details
    return JSONResponse(status_code=status, content=body)


@app.exception_handler(DetectError)
async def _detect_error(request: Request, e: DetectError):
    return err(e.status, e.code, e.message, e.details)


@app.exception_handler(ExtractError)
async def _extract_error(request: Request, e: ExtractError):
    return err(e.status, e.code, e.message)


@app.exception_handler(RequestValidationError)
async def _validation_error(request: Request, e: RequestValidationError):
    details = [{"loc": list(x.get("loc", [])), "msg": x.get("msg")} for x in e.errors()]
    return err(400, "invalid_request", "The request body is not valid.", {"errors": details})


@app.exception_handler(StarletteHTTPException)
async def _http_error(request: Request, e: StarletteHTTPException):
    code = {404: "not_found", 405: "method_not_allowed"}.get(e.status_code, "http_error")
    return err(e.status_code, code, str(e.detail))


@app.exception_handler(Exception)
async def _any_error(request: Request, e: Exception):
    log.exception("unhandled error")
    return err(500, "internal_error", f"{type(e).__name__}: {e}")


# ---------------------------------------------------------------- schemas
class DetectOptions(BaseModel):
    model_config = ConfigDict(extra="ignore")
    sentences: bool = True
    paragraphs: bool = True
    stats: bool = True
    context: Optional[int] = Field(None, ge=0, le=6, description="neighbor sentences on each side (default: fitted)")


class DetectRequest(BaseModel):
    model_config = ConfigDict(extra="ignore")
    text: str
    options: DetectOptions = DetectOptions()


class BatchItem(BaseModel):
    id: Optional[str] = None
    text: str


class BatchRequest(BaseModel):
    model_config = ConfigDict(extra="ignore")
    texts: Optional[List[str]] = None
    items: Optional[List[BatchItem]] = None
    options: DetectOptions = DetectOptions()


# A scan costs minutes on a CPU host, so the last few answers are kept: the same text with the same options
# (a retry, a page reload, a rescan without edits) comes back at once instead of running the model again.
RESULT_CACHE = __import__("collections").OrderedDict()
RESULT_CACHE_LOCK = threading.Lock()
RESULT_CACHE_MAX = 16


def _cache_key(text, options):
    payload = json.dumps(options.model_dump(), sort_keys=True) + "\0" + text
    return hashlib.sha256(payload.encode("utf-8")).hexdigest()


def _run_detect(text, options, progress=None):
    key = _cache_key(text, options)
    with RESULT_CACHE_LOCK:
        hit = RESULT_CACHE.get(key)
        if hit is not None:
            RESULT_CACHE.move_to_end(key)
    if hit is not None:
        if progress is not None:
            progress(1, 1)
        return hit
    try:
        result = detect(text, options.model_dump(), progress=progress)
    except DetectError:
        raise
    except Exception as e:
        if model.status()["loaded"] is False:
            raise DetectError("model_unavailable", f"The detection model could not be loaded: {e}", 503)
        raise
    with RESULT_CACHE_LOCK:
        RESULT_CACHE[key] = result
        RESULT_CACHE.move_to_end(key)
        while len(RESULT_CACHE) > RESULT_CACHE_MAX:
            RESULT_CACHE.popitem(last=False)
    return result


# ---------------------------------------------------------------- routes
@app.get("/")
def root():
    return {"service": "litmus-engine", "version": VERSION, "docs": "/docs", "health": "/v1/health"}


@app.get("/v1/health")
def health():
    st = model.status()
    return {
        "ok": True,
        "version": VERSION,
        "model": st,
        "uptime_seconds": round(time.time() - STARTED, 1),
        "limits": {"min_chars": config.MIN_CHARS, "min_words": config.MIN_WORDS, "max_chars": config.MAX_CHARS,
                   "max_batch": config.MAX_BATCH, "max_upload_bytes": config.MAX_UPLOAD_BYTES,
                   "file_types": SUPPORTED},
        "features": {"loaded": features.STATE["loaded"],
                     "broken": [{k: v for k, v in b.items() if k != "trace"} for b in features.STATE["broken"]]},
    }


@app.post("/v1/detect")
def detect_route(req: DetectRequest):
    return _run_detect(req.text, req.options)


@app.post("/v1/detect/batch")
def detect_batch(req: BatchRequest):
    items = [BatchItem(text=t) for t in (req.texts or [])] + list(req.items or [])
    if not items:
        raise DetectError("invalid_request", "Send `texts` (a list of strings) or `items` ([{id, text}]).", 400)
    if len(items) > config.MAX_BATCH:
        raise DetectError("batch_too_large", f"At most {config.MAX_BATCH} texts per batch.", 413,
                          {"count": len(items), "max_batch": config.MAX_BATCH})
    t0, results = time.time(), []
    for i, it in enumerate(items):
        try:
            results.append({"index": i, "id": it.id, "ok": True, "result": _run_detect(it.text, req.options)})
        except DetectError as e:
            results.append({"index": i, "id": it.id, "ok": False,
                            "error": {"code": e.code, "message": e.message, "details": e.details}})
    return {"count": len(results), "ok_count": sum(r["ok"] for r in results),
            "seconds": round(time.time() - t0, 3), "results": results}


# ---------------------------------------------------------------- long scans (job + poll)
# A self-hosted engine sits behind a tunnel that caps one request at 100 s (Cloudflare answers 524) and behind the
# web proxy at 300 s, while a full scan of a long text on a one-core host takes minutes. POST the text once, then
# poll for the finished result. Each request is short, the scan itself is not.
JOBS = {}
JOBS_LOCK = threading.Lock()
JOB_TTL = 1800.0        # a finished job is kept for 30 minutes
JOB_MAX_RUNNING = 4


def _prune_jobs(now):
    for key in [k for k, j in JOBS.items() if j["finished_at"] is not None and now - j["finished_at"] > JOB_TTL]:
        JOBS.pop(key, None)


def _run_job(job_id, text, options):
    started = time.time()

    def report(done, total):
        fraction = min(0.99, done / max(1, total))
        elapsed = time.time() - started
        eta = round(elapsed / fraction - elapsed, 1) if fraction >= 0.01 else None
        with JOBS_LOCK:
            job = JOBS.get(job_id)
            if job is not None:
                job["progress"] = {"fraction": round(fraction, 3), "elapsed_seconds": round(elapsed, 1),
                                   "eta_seconds": eta}

    try:
        outcome = {"result": _run_detect(text, options, report)}
    except DetectError as e:
        outcome = {"error": {"code": e.code, "message": e.message, "details": e.details}}
    except Exception as e:  # noqa: BLE001 - the job must always reach a final state
        log.exception("detect job failed")
        outcome = {"error": {"code": "internal_error", "message": f"{type(e).__name__}: {e}", "details": {}}}
    with JOBS_LOCK:
        job = JOBS.get(job_id)
        if job is not None:
            job.update(outcome, status="done" if "result" in outcome else "error", finished_at=time.time(),
                       progress={"fraction": 1.0, "elapsed_seconds": round(time.time() - started, 1), "eta_seconds": 0.0})


@app.post("/v1/detect/jobs")
def detect_job_create(req: DetectRequest):
    validate(req.text)  # same limits as /v1/detect, answered at once
    with JOBS_LOCK:
        now = time.time()
        _prune_jobs(now)
        if sum(1 for j in JOBS.values() if j["status"] == "running") >= JOB_MAX_RUNNING:
            raise DetectError("too_many_scans", "Too many long scans are running. Wait a minute and try again.", 503)
        job_id = uuid.uuid4().hex
        JOBS[job_id] = {"status": "running", "created_at": now, "finished_at": None, "result": None, "error": None,
                        "progress": None}
    threading.Thread(target=_run_job, args=(job_id, req.text, req.options), daemon=True).start()
    return {"job_id": job_id, "status": "running", "poll_after": 2}


@app.get("/v1/detect/jobs/{job_id}")
def detect_job_status(job_id: str):
    with JOBS_LOCK:
        _prune_jobs(time.time())
        job = JOBS.get(job_id)
        if job is None:
            raise DetectError("job_not_found", "That scan is no longer here. Start it again.", 404)
        out = {"status": job["status"], "poll_after": 2, "progress": job.get("progress")}
        if job["status"] == "done":
            out["result"] = job["result"]
        elif job["status"] == "error":
            out["error"] = job["error"]
    return out


@app.post("/v1/extract")
async def extract_route(file: UploadFile = File(...)):
    data = await file.read(config.MAX_UPLOAD_BYTES + 1)
    if len(data) > config.MAX_UPLOAD_BYTES:
        raise ExtractError("file_too_large", f"Files can be at most {config.MAX_UPLOAD_BYTES // (1024 * 1024)} MB.", 413)
    if not data:
        raise ExtractError("empty_document", "The file is empty.")
    res = extract(data, file.filename or "", file.content_type or "")
    res["filename"] = file.filename
    res["bytes"] = len(data)
    res["meets_min_length"] = len(res["text"].strip()) >= config.MIN_CHARS and res["words"] >= config.MIN_WORDS
    return res


@app.get("/v1/calibration")
def calibration_info():
    """Thresholds and benchmark rates behind the verdicts (for an 'about the detector' page)."""
    c = json.loads(config.CALIBRATION_FILE.read_text())
    out = {k: c[k] for k in ("model", "source", "holdout", "method", "thresholds", "benchmark_rates", "bins")}
    ev = config.DATA_DIR / "sentence_eval.json"
    if ev.exists():
        e = json.loads(ev.read_text())
        out["sentence_level"] = {"chosen": e.get("chosen"), "end_to_end_test": e.get("end_to_end_test")}
    return out


@app.get("/v1/examples")
def examples():
    data = json.loads(config.EXAMPLES_FILE.read_text())
    return {"examples": [{k: e[k] for k in ("key", "label", "kind", "text", "words", "source") if k in e}
                         for e in data["examples"]]}


# feature routers last, so they cannot shadow the core routes
features.include_all(app)

if os.environ.get("LITMUS_PRELOAD") == "1":
    threading.Thread(target=model.ensure_loaded, daemon=True).start()
