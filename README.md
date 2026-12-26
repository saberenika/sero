# sero

**ai text detector and humanizer.**

paste a piece of writing and sero tells you how much of it reads like a machine wrote it, shows the exact sentences that give it away, and rewrites it until it sounds like you.

> ### Remade in Rust
> the scanning engine is being rebuilt from scratch in Rust. the same open model, the same verdicts, in a far lighter engine that starts in a blink, sips memory and keeps working while it scans.

[live app](https://sero-samuelaberenikas-projects.vercel.app) · [rust engine](engine-rs/) · open source (MIT)

---

## what it does for you

- **spot ai writing** in any text. paste it in or drop a pdf, word file or plain text file. you get a plain answer: human, mixed or ai, with how sure sero is.
- **see the evidence, sentence by sentence.** every sentence gets its own score and the ones that read like ai are highlighted. you never have to take a black box score on trust.
- **make it sound like you.** one button starts a rewrite. sero works in short rounds, rewriting, tightening and re-checking, until the scan says human. a meaning check watches that your facts, claims and numbers survive. pause, undo, redo and go back to the start whenever you like.
- **catch copied passages.** sero searches the open web and shows which passages match other pages, with the words it matched and the sources.
- **check sources are real.** made-up references get flagged before you hand the work in.
- **fix grammar without an account.** common mistakes are caught in your browser and explained in plain words. accept or dismiss each one.
- **get real writing feedback.** pick a marking rubric, pick one of 16 reviewer types, and get scores per criterion with comments pinned to the sentences they are about.
- **show how a piece was written.** in the sero editor, sero records your typing and can replay it later with a writing report. a signal, not a verdict on its own.
- **live detection.** play a tab, use your mic or an audio file and sero transcribes it in your browser and scans the transcript.
- **write more like a person.** sero knows the 6,435 words and phrases that language models overuse and marks them, so you can swap them for your own.
- **your draft stays yours.** the local version has no account, no cloud upload and no API key. run it on your laptop.
- **lights on, lights off.** a quiet interface in light and dark, built on the cobalt design system.

## how good is it, really

| | |
|---|---|
| tested on | 11,315 texts (5,442 human, 5,873 ai, from 20 models) |
| picks up ai writing | AUROC 0.958 |
| wrongly shouts "ai" on human writing | 0.9% of high-confidence calls |
| polite reminder | a score is a probability, not proof. paraphrased ai is the hardest case (about one in three caught). never judge a person on one result. |

## why it says "Remade in Rust"

the scanner used to be a python service. it is being rebuilt, module for module, in Rust:

- **starts in a heartbeat.** the engine is up in the time it takes a light bulb to warm, not the several seconds a python stack needs.
- **barely uses memory** before the model loads. the heavy lifting is the same open detection model, loaded once and reused.
- **no waiting in line.** one slow scan or one request no longer holds everyone else up. on a multi-core machine scans run side by side.
- **no surprise crashes.** the rewrite is written to return a proper answer for every bad input instead of falling over.
- **still honest about where it is.** the scanner core is in `engine-rs/` today: health, calibration, examples, single scans and batch scans. the python engine stays next to it as the reference while the remaining routes (file upload, the humanizer, feedback and the rest) are moved across, and the hosted app runs the python engine until that job is done.

## what is in the app

| area | where | what it does |
|---|---|---|
| ai detector | `/`, `/scan` | scans 250 to 60,000 characters. verdict, ai / mixed / human split, sentence highlights, advanced statistics and the AI Vocab view. pdf, docx and txt upload. |
| humanizer | `/humanizer` | the "humanize this text" run: up to 5 rounds of style rewrites, sentence sweeps, a meaning check and a full re-scan until the result reads human. |
| plagiarism | `/plagiarism-checker` | searches the open web with keyless search, matches passages, shows sources and matched words. |
| grammar | `/grammar-check`, `/grammar-check/editor` | harper rules in the browser plus the local model. accept or dismiss each issue. |
| ai vocabulary | `/ai-vocabulary` | marks 6,435 words and phrases language models use far more often than people. |
| expert feedback | `/expert-feedback`, `/expert-feedback/review`, `/expert-feedback/grade` | rubric review with scores per criterion and comments tied to sentences. 16 reviewer templates, custom reviewers, batch grading. |
| writing replay | `/authorship`, `/authorship/write`, `/writing-report?id=...`, `/replay` | records typing in the sero editor and plays it back with a writing analysis. |
| dashboard | `/dashboard`, `/dashboard/scans`, `/dashboard/settings/*` | full scan with ai, plagiarism and feedback in one run. scan history, usage and a printable report. |
| live detection | `/live-detection` | transcribes tab audio, microphone or an audio file in the browser and scans the transcript. |
| ai vision | `/ai-vision` | share of ai text in a public sample of Bluesky and Hacker News posts (sampler off by default). |
| how it works | `/how-it-works` | an interactive look at the scores of a real scan. |
| developers | `/developers` | endpoint list and a live "try the api" box. |
| site pages | `/pricing`, `/faq`, `/educators`, `/students`, `/writers`, `/recruiters`, `/research`, `/integrations`, legal pages | product and help pages. |

## what sero is made of

| folder | what it is |
|---|---|
| `web/` | the Next.js app: site pages, scanner, result view, writing studio, dashboard |
| `engine-rs/` | the Rust engine (axum), the new home of the scanner (`GET /v1/health`, `/v1/calibration`, `/v1/examples`, `/v1/detect`, `/v1/detect/batch` today) |
| `engine/` | the Python reference engine: FastAPI, the detector and the feature routers that are still being moved to Rust |
| `engine/llm_provider.py` | the one door to a language model: local Ollama (`qwen2.5:7b`), the hosted publik chat api, or any OpenAI-compatible server (OpenAI, the Nous inference api, vLLM) with `LITMUS_LLM_BACKEND=openai` |
| `engine/Dockerfile`, `engine/Dockerfile.gpu` | container images of the python engine for a CPU or an NVIDIA GPU server |
| `scripts/` | `dev.sh` (start everything), `shot.sh` (headless screenshots) |
| `docs/` | build guide (`docs/BUILD.md`), engine api (`docs/ENGINE.md`), humanizer steps (`docs/humanizer-steps.md`), deployment (`docs/DEPLOY.md`) |
| `data/` | local data written at run time (scans, messages); not in git |

## run it on your machine

needs Node.js 22+, pnpm, Python 3.12 with the packages in `engine/requirements.txt` and `engine/features/*/requirements.txt`, and [Ollama](https://ollama.com) with `qwen2.5:7b` for the writing features (grammar model pass, expert feedback, claim checks).

```bash
cd web && pnpm install && cd ..
LITMUS_PYTHON=/path/to/python scripts/dev.sh
```

open http://127.0.0.1:3100. the engine runs on port 8787 (`GET /v1/health` lists what is loaded). stop it with `engine/stop.sh`.

want only the Rust scanner? build `engine-rs/` with `cargo build --release` and run it with `LITMUS_ONNX_DIR=../engine/models/onnx`. it listens on `127.0.0.1:8787` and answers `/v1/health` and `/v1/detect`.

## checks

```bash
cd web
pnpm typecheck
pnpm lint
NEXT_DIST_DIR=.next-build pnpm exec next build
cd .. && python -m pytest -q engine/tests
cd engine-rs && cargo clippy --all-targets -- -D warnings -W clippy::pedantic -A clippy::module_name_repetitions && cargo test
```

## where the Rust engine stands

| piece | status |
|---|---|
| health, calibration info, examples | done |
| the detector: text checks, windowing, sentence and paragraph scores, the mixed model, the style combiner, class probabilities, statistics | done, same verdicts as python |
| batch scans | done |
| pdf / docx / txt extractions | next |
| humanizer routes and the meaning-check loop | next |
| plagiarism, labels, writing studio, ai vision routers | after that |
| bit-for-bit numbers | the Rust engine currently bundles a newer ONNX runtime than the python service, so probabilities differ by a hair (0.065 vs 0.089 on one human text). same class, same confidence. pinning the runtime removes the gap. |

## the humanizer meaning check

the review step of each humanizer round checks that the rewrite still says what the original says. it does not go looking for faults. it works from a fixed checklist and needs evidence for each flag.

1. the reviewer lists the points of the original once per run, each with an exact quote (temperature 0). every round checks the same list.
2. for each point a neutral check says kept, changed or missing, judged against the original sentences. "kept" is the normal answer. a changed point needs two exact quotes: the original words and the rewrite words.
3. code drops any flag whose quotes are not really in the two texts.
4. code checks that every number of the original is still in the rewrite. list labels ("2.") and ordinals ("17th") are left to the point check.
5. only when the check finds a problem does the reviewer repair that problem and nothing else. the check runs again. a repair stays only when it leaves fewer problems (2 passes at most).

the result line shows, for example, "12 of 12 points kept, fixed 2 problems". a problem that is still there shows in red.

### humanizer models

the humanizer rewrites with the default model of `llm_provider` and reviews with `LITMUS_HUMANIZER_EDITOR` (`anthropic/claude-sonnet-4-6` by default in the hosted version). for the best results use a strong model for both through the openai backend:

```bash
export LITMUS_LLM_BACKEND=openai
export LITMUS_OPENAI_BASE_URL=https://inference-api.nousresearch.com/v1
export LITMUS_OPENAI_API_KEY=...        # or OPENAI_API_KEY
export LITMUS_OPENAI_MODEL=anthropic/claude-opus-5.6
```

with this backend an unset editor and judge also use `LITMUS_OPENAI_MODEL`. the schedule, the engine steps and the tested run are in `docs/humanizer-steps.md`.

tested on 8 texts (2 runs each, 2026-12-19):

| case | result |
|---|---|
| original checked against itself | 0 flags on 7 texts; 1 true flag on a garbled sentence in the 8th |
| real humanizer rewrites | 6 flags, all true when read by hand |
| planted errors (changed numbers, reversed claims, a dropped sentence, a garbled sentence) | 6 of 6 caught |
| same answer on both runs | 18 of 18 checks |
| repairs | 10 of 10 problems fixed; only the problem sentences changed |

## the honest limits

- ai detection gives a probability, not proof. paraphrased ai is harder to catch (about one in three in our benchmark). never use one result as the only evidence against a person.
- plagiarism finds verbatim and near-verbatim text only. keyless web search can be slow or rate-limited.
- claim checks, expert feedback and the grammar model pass use a local 7B model. they can be wrong. a review takes about 30 to 60 seconds on an Apple silicon laptop.
- the humanizer meaning check uses a language model. it can miss a change, and it does not check style. read the result before you use it.
- the typing score of the writing report is a heuristic. it is not proof.
- no browser extension, no Google Docs recording, no LMS connector (Canvas, Google Classroom). those pages mark the work as planned.
- live detection was tested with an audio file only (no microphone or tab audio in a headless browser).
- ai vision has a small sample (224 posts from 2 sources).
- the local version has no accounts and no payments. the hosted version uses publik for both.
- the "AI Patterns" tab of the result view is marked COMING SOON.
- not built: blog, press page, research-collaboration form, LMS sub-pages.

## open-source parts

| part | use in sero | licence |
|---|---|---|
| Vanguard (`ShantanuT01/vanguard-ai-text-detector`) | detector weights | MIT |
| noplag-engine (`winnowing.py`, `seed_extend.py`, `normalize.py`, vendored in `engine/features/source-check/vendor/`, with NOTICE) | plagiarism matching | Apache-2.0 |
| RefExists, veracite (rules ported, licences in the same `vendor/` folder) | citation checks | MIT |
| berenslab/llm-excess-vocab, sam-paech/slop-forensics | AI vocabulary list | MIT |
| sam-paech/antislop-sampler | AI vocabulary list | Apache-2.0 |
| Qwen2.5 7B Instruct (through Ollama) | local language model | Apache-2.0 |
| onnx-community/whisper-tiny.en (OpenAI Whisper) | speech to text in the browser | MIT |
| Harper (`harper.js`) | grammar rules | Apache-2.0 |
| Next.js, React, Tailwind CSS, Tiptap, d3, Recharts, lucide, clsx, citation-js | web app | MIT or ISC (see each package) |
| Transformers.js (`@huggingface/transformers`) | runs Whisper in the browser | Apache-2.0 |
| axum, tokio, ort (ONNX Runtime), tokenizers, reqwest, serde, aho-corasick, regex, subtle, pdf-extract, quick-xml, zip | Rust engine | MIT or Apache-2.0 (see each crate) |
| FastAPI, Starlette, Pydantic, Uvicorn, PyTorch, Transformers, scikit-learn, NumPy, pypdf, python-docx, textstat, rapidfuzz, ddgs, trafilatura, httpx, websockets | Python reference engine | MIT, BSD or Apache-2.0 (see each package) |
| IBM Plex Mono | font | SIL Open Font Licence 1.1 |
| cobalt design system | interface system | credit to the cobalt team (imput); unofficial, unaffiliated |

data sources (public APIs, no key): Crossref, OpenAlex, arXiv, DataCite, Open Library, Wikipedia, Bluesky (public Jetstream feed) and the Hacker News API. their terms apply to the data they return.

## hosted version

the same code runs on servers. the web app is a Vercel project (`web/`) with the engine on a private host behind a shared-secret tunnel, or on Google Cloud Run.

| engine | model | role |
|---|---|---|
| NVIDIA L4 GPU (`engine/Dockerfile.gpu`) | full-precision detector on PyTorch CUDA | serves all scans and humanizer steps |
| CPU (`engine/Dockerfile`) | 8-bit ONNX copy (`LITMUS_BACKEND=onnx`) | fallback |

- on the GPU a 242-word scan takes about 0.5 s and a 1,328-word scan about 1.6 s. the GPU and CPU engines gave the same verdict on 94 of 100 test texts, and each was right on 94 of 100.
- `engine/scripts/quantize_model.py` makes the 8-bit copy and tests it against the 32-bit model. `engine/data/calibration-int8.json` holds its own thresholds.
- a hosted engine accepts only requests with its key (`LITMUS_ENGINE_SECRET`).
- the web app is in hosted mode when `PUBLIK_APP_TOKEN` is set. each person signs in with [publik](https://publikhq.com). scans go through the publik API (`POST /api/v1/detect`), and language-model features use the publik chat API with the person's own publik key. publik bills their plan or balance by use.
- scan history in the hosted version is temporary.

## licence

MIT. see `LICENSE`. each vendored part keeps its own licence file in its folder. the detector weights (Vanguard) are MIT. the fonts are under the SIL Open Font Licence 1.1.
