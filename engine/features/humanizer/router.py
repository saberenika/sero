"""Humanizer feature router, mounted at /v1/humanizer.

    GET  /info       feature status
    POST /humanize   {text} -> {text, changed, before: {ai_probability}, after: {ai_probability}, tries, model, seconds}
    POST /round      {original, text, round} -> one review round: humanize `text`, Claude repairs it against
                     `original` (meaning and flow), full scan. {text, round, done, scan, after_humanize, editor, ...}.
                     The web app repeats rounds until done (class human) or MAX_ROUNDS.

The rewrite uses the LLM of llm_provider (local Ollama, or publik API with the person's key when hosted).
The detector picks the rewrite. `before` and `after` are quick scores (one model pass); scan the new text with
POST /v1/detect for the full result.
"""
from __future__ import annotations

import logging
import sys
import threading
import time
import uuid
from pathlib import Path

from fastapi import APIRouter
from pydantic import BaseModel, ConfigDict
from starlette.concurrency import run_in_threadpool

HERE = Path(__file__).resolve().parent
if str(HERE) not in sys.path:
    sys.path.insert(0, str(HERE))

from litmus_engine import config  # noqa: E402
from litmus_engine.detect import validate  # noqa: E402

import hz_core  # noqa: E402

router = APIRouter(tags=["humanizer"])
log = logging.getLogger("litmus.humanizer")
MAX_WORDS = 3000


class HumanizeRequest(BaseModel):
    model_config = ConfigDict(extra="ignore")
    text: str


@router.get("/info")
def info():
    return {"ok": True, "styles": hz_core.ORDER, "max_rounds": hz_core.MAX_ROUNDS, "editor": hz_core.EDITOR_MODEL, "max_words": MAX_WORDS, "min_chars": config.MIN_CHARS, "min_words": config.MIN_WORDS}


@router.post("/humanize")
async def humanize(req: HumanizeRequest):
    from litmus_engine.detect import DetectError

    validate(req.text)
    if hz_core.words(req.text) > MAX_WORDS:
        raise DetectError("text_too_long", f"The humanizer takes at most {MAX_WORDS} words in one request.", 413, {"max_words": MAX_WORDS})
    return await run_in_threadpool(hz_core.humanize, req.text)


class RoundRequest(BaseModel):
    model_config = ConfigDict(extra="ignore")
    original: str
    text: str
    round: int = 1


@router.post("/round")
async def review_round(req: RoundRequest):
    from litmus_engine.detect import DetectError

    validate(req.text)
    for t in (req.original, req.text):
        if hz_core.words(t) > MAX_WORDS:
            raise DetectError("text_too_long", f"The humanizer takes at most {MAX_WORDS} words in one request.", 413, {"max_words": MAX_WORDS})
    if not 1 <= req.round <= hz_core.MAX_ROUNDS:
        raise DetectError("invalid_request", f"round must be 1 to {hz_core.MAX_ROUNDS}.", 400)
    return await run_in_threadpool(hz_core.review_round, req.original, req.text, req.round)


class ScoreRequest(BaseModel):
    model_config = ConfigDict(extra="ignore")
    texts: list[str]


@router.post("/score")
async def score(req: ScoreRequest):
    """Quick scores for the parallel search (the engine calls itself here to score on several copies at once)."""
    from litmus_engine.detect import DetectError

    if not 1 <= len(req.texts) <= 16 or any(hz_core.words(t) > MAX_WORDS for t in req.texts):
        raise DetectError("invalid_request", f"texts: 1 to 16 texts of at most {MAX_WORDS} words.", 400)
    return {"scores": await run_in_threadpool(lambda: [hz_core.quick_score(t) for t in req.texts])}


class StepRequest(BaseModel):
    model_config = ConfigDict(extra="ignore")
    original: str
    text: str
    step: str
    round: int = 1
    # review: the checklist of the original from an earlier review of this run (the same points every round)
    points: list[dict] | None = None


@router.post("/step")
async def step(req: StepRequest):
    """One step of the live humanizer (docs/humanizer-steps.md): styles, sweep, review (Claude) or scan."""
    args = _step_args(req)
    return await run_in_threadpool(hz_core.run_step, *args)


def _step_args(req: StepRequest):
    """Validate a step request and return the hz_core.run_step arguments (raises DetectError at once)."""
    from litmus_engine.detect import DetectError

    validate(req.text)
    if req.step not in hz_core.STEPS:
        raise DetectError("invalid_request", f"step must be one of {', '.join(hz_core.STEPS)}.", 400)
    for t in (req.original, req.text):
        if hz_core.words(t) > MAX_WORDS:
            raise DetectError("text_too_long", f"The humanizer takes at most {MAX_WORDS} words in one request.", 413, {"max_words": MAX_WORDS})
    if not 1 <= req.round <= hz_core.MAX_ROUNDS:
        raise DetectError("invalid_request", f"round must be 1 to {hz_core.MAX_ROUNDS}.", 400)
    pts = [{"point": str(p.get("point", ""))[:400], "quote": str(p.get("quote", ""))[:400]} for p in (req.points or [])[:40] if isinstance(p, dict)]
    pts = [p for p in pts if p["point"] and hz_core._found(p["quote"], req.original)] or None  # only points of this original
    return req.original, req.text, req.step, req.round, pts


# The same job + poll pattern as POST /v1/detect/jobs: a step asks an LLM (styles, review) or rescans a long text,
# and on a small host one request can run past the 100 s tunnel limit (Cloudflare 524). The web app submits the
# step, then polls; every HTTP request stays short.
STEP_JOBS = {}
STEP_JOBS_LOCK = threading.Lock()
STEP_JOB_TTL = 1800.0
STEP_JOB_MAX_RUNNING = 4


def _prune_step_jobs(now):
    for key in [k for k, j in STEP_JOBS.items() if j["finished_at"] is not None and now - j["finished_at"] > STEP_JOB_TTL]:
        STEP_JOBS.pop(key, None)


def _run_step_job(job_id, args):
    started = time.time()
    try:
        outcome = {"result": hz_core.run_step(*args)}
    except Exception as e:  # noqa: BLE001 - the job must always reach a final state
        from litmus_engine.detect import DetectError

        if isinstance(e, DetectError):
            outcome = {"error": {"code": e.code, "message": e.message, "details": e.details}}
        else:
            log.exception("humanizer step job failed")
            outcome = {"error": {"code": "humanizer_failed", "message": f"{type(e).__name__}: {e}", "details": {}}}
    with STEP_JOBS_LOCK:
        job = STEP_JOBS.get(job_id)
        if job is not None:
            job.update(outcome, status="done" if "result" in outcome else "error", finished_at=time.time(),
                       progress={"elapsed_seconds": round(time.time() - started, 1)})


@router.post("/jobs")
def step_job_create(req: StepRequest):
    from litmus_engine.detect import DetectError

    args = _step_args(req)  # invalid requests answer at once, like /step
    with STEP_JOBS_LOCK:
        now = time.time()
        _prune_step_jobs(now)
        if sum(1 for j in STEP_JOBS.values() if j["status"] == "running") >= STEP_JOB_MAX_RUNNING:
            raise DetectError("too_many_jobs", "Too many humanizer steps are running. Wait a moment and try again.", 503)
        job_id = uuid.uuid4().hex
        STEP_JOBS[job_id] = {"status": "running", "created_at": now, "finished_at": None, "result": None,
                             "error": None, "progress": None}
    threading.Thread(target=_run_step_job, args=(job_id, args), daemon=True).start()
    return {"job_id": job_id, "status": "running", "poll_after": 1}


@router.get("/jobs/{job_id}")
def step_job_status(job_id: str):
    from litmus_engine.detect import DetectError

    with STEP_JOBS_LOCK:
        _prune_step_jobs(time.time())
        job = STEP_JOBS.get(job_id)
        if job is None:
            raise DetectError("job_not_found", "That humanizer step is no longer here. Start it again.", 404)
        out = {"status": job["status"], "poll_after": 1, "progress": job.get("progress")}
        if job["status"] == "done":
            out["result"] = job["result"]
        elif job["status"] == "error":
            out["error"] = job["error"]
    return out
