# Humanizer steps

The humanizer (engine feature `/v1/humanizer`, web client `web/lib/scan/humanizer-run.ts`) rewrites a text so that it
reads like a person wrote it, using the GPTHero detector as the judge. The web app drives the schedule; each step is
one request to the engine (`POST /v1/humanizer/step`), so a run can be paused, resumed and stopped between steps.

## Schedule

```
for round = 1..5:
    if round == 1: styles
    sweep, repeated while (changed and ai_probability >= 0.2 and sweeps in this round < 6)
    review
    scan -> stop when class == "human"
```

* A text of at most 3,000 words is one part. A longer text is cut at paragraph ends, else at sentence ends, into
  parts of about 2,600 words (`web/lib/scan/humanizer-parts.ts`); every part runs the schedule in turn. A version in
  the web app is always the whole document: finished parts, the current part, and the parts not started.
* Every step returns the new text and `changed`. A step that changes nothing keeps the previous text.
* The run keeps the best scanned version of each part, and the run ends `human` only when every part's scan says
  human. `max_rounds` means a part did not pass in 5 rounds.

## Steps

| Step | What it does | Engine |
|---|---|---|
| `styles` | Per part (about 600 words), the LLM writes three rewrites with different style instructions (signs, voice, plain). A rewrite is dropped when its length is outside 0.6 to 1.5 times the original or when it loses more than one in five numbers. The detector scores the others (one model pass + the style combiner) and keeps the lowest. | `hz_core.humanize_part` |
| `sweep` | Picks the most AI-like sentences (up to 16 for the whole text, split across parts). The LLM rewrites each sentence four ways, in batches of 8 sentences per call. A cheap single-sentence pass keeps the least AI rewrite of each sentence; each swap is then scored in the full text and the best mix of swaps is kept. When no swap helps, one whole-text rewrite is tried as a push. Slow LLM calls are dropped at the step deadline. | `hz_core.sweep_once` |
| `review` | The meaning check (below): points of the original with quoted evidence, then repair only what is flagged. | `hz_core.review_meaning` |
| `scan` | A full detector scan of the new text: `class`, `confidence`, `ai_probability`. | `hz_core.full_scan` |

## Meaning check (`review`)

1. `meaning_points` lists the points of the original once per part, each with an exact quote from the original
   (temperature 0). Every round of the part checks the same list.
2. `check_meaning` judges each point `kept`, `changed` or `missing` against the original words of the point. A
   `changed` flag needs two exact quotes (original and rewrite); code drops any flag whose quote is not really in the
   text. A `missing` flag is dropped when the original words are still in the rewrite. Code also checks that every
   number of the original is in the rewrite (list labels and ordinals are left to the point check) and adds
   `unclear` sentences that the judge quoted from the rewrite.
3. `repair_meaning` fixes only the flagged problems, changing as few words as possible.
4. The check runs again. A repair stays only when it leaves fewer problems (at most 2 repair passes).

The result line shows, for example, "12 of 12 points kept, fixed 2 problems"; a problem still there shows in red.

## Models

Every LLM call goes through `engine/llm_provider.py`:

* Rewrites and sentence alternatives use the backend's default model: `LITMUS_LLM_MODEL` on Ollama (`qwen2.5:7b`),
  `LITMUS_PUBLIK_MODEL` on publik (`publik-fast`), `LITMUS_OPENAI_MODEL` with the openai backend.
* The review uses `LITMUS_HUMANIZER_EDITOR` (`anthropic/claude-sonnet-4-6` by default in the hosted version) and
  `LITMUS_HUMANIZER_JUDGE` (default: the editor model). With `LITMUS_LLM_BACKEND=openai`, an unset editor uses
  `LITMUS_OPENAI_MODEL`.

The best results come from a strong model for both the rewrites and the review. With the openai backend any
OpenAI-compatible server works (OpenAI, the Nous inference API, a local vLLM):

```bash
export LITMUS_LLM_BACKEND=openai
export LITMUS_OPENAI_BASE_URL=https://inference-api.nousresearch.com/v1
export LITMUS_OPENAI_API_KEY=...        # or OPENAI_API_KEY
export LITMUS_OPENAI_MODEL=anthropic/claude-opus-5.6
```

The backend adds `LITMUS_OPENAI_REASONING_HEADROOM` tokens (default 4096) to every output cap, because a reasoning
model counts its hidden thinking against the cap.

## Limits and settings

| Setting | Default | Meaning |
|---|---|---|
| `MAX_WORDS` (`router.py`) | 3000 | words one humanizer request takes |
| `LITMUS_HZ_STEP_SECONDS` | 150 | time budget of one `sweep` step |
| `LITMUS_HZ_SWEEP_SENTENCES` | 16 | sentences one sweep rewrites, whole text |
| `LITMUS_HZ_SWEEP_PART_WORDS` | 300 | window size the sweep scores |
| `LITMUS_HZ_PRESCREEN` | 1 | rewrites of one sentence kept by the single-sentence pass |
| `LITMUS_HUMANIZER_ROUND_SECONDS` | 100 | search time in one round of `review_round` |
| `LITMUS_HUMANIZER_SECONDS` | 150 | search time of one `humanize` request |

## Tested

26 December 2026, 8-bit ONNX detector on one CPU core, model `anthropic/claude-opus-5.6` through the openai backend:
a 126-word AI text scored 0.995 (AI). `styles` gave 0.077, `sweep` 0.043, `review` kept 6 of 6 points with no
changes, and `scan` said human with high confidence at 0.043. The four steps took about 2 minutes.
On a planted-error rewrite (a changed number, a reversed claim) the review found 3 problems and fixed all 3 while
keeping 6 of 6 points.
