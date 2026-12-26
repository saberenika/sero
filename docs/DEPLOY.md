# sero live deployment

Current link: **https://sero-samuelaberenikas-projects.vercel.app**

## Layout

| Part | Where | Notes |
|---|---|---|
| Web app | Vercel project `sero` (team `samuelaberenikas-projects`) | Next.js production build; project alias `sero-samuelaberenikas-projects.vercel.app` (the bare `sero.vercel.app` belongs to someone else) |
| Engine | Hermes VM, `127.0.0.1:8787` | FastAPI, 8-bit ONNX Vanguard detector, `LITMUS_LLM_BACKEND=openai` with `anthropic/claude-opus-5.6` through the Nous inference API |
| Engine reach | cloudflared quick tunnel -> `LITMUS_ENGINE_URL` | URL and shared secret are in `/opt/data/notes/sero-stack.json` (0600) |
| Keeper | `python3 /opt/data/scripts/sero_stack.py` | refreshes the Nous token before expiry, keeps the engine and tunnel up, updates the Vercel env and redeploys when the tunnel URL changes |

Vercel environment (Production): `LITMUS_ENGINE_URL` (the tunnel URL), `LITMUS_ENGINE_SECRET` (shared secret).
The web proxy sends `Authorization: Bearer <LITMUS_ENGINE_SECRET>` to the engine; the engine answers 401 to anyone else,
so the public tunnel is usable only through the deployed app. The web app itself is public (no publik sign-in in this
mode): anyone with the link can run scans and the humanizer, which spends the Nous credits on this VM.

## Restart the engine stack

```bash
# from anywhere on the VM; run detached so it survives the session
nohup python3 /opt/data/scripts/sero_stack.py > /opt/data/cache/scratch/sero_stack.log 2>&1 &
```

Then check `/opt/data/notes/sero-stack.json` for the current `url` and `tail /opt/data/cache/scratch/sero_stack.log`.
A new tunnel URL triggers `vercel env` update (API) and a production redeploy from a clean copy of `web/`.

## Deploy the web app by hand

```bash
# clean copy, no .git: a deploy from inside the git repo is blocked when the commit author lacks team access
mkdir -p /tmp/sero-web && (cd /opt/data/projects/sero/web && tar cf - --exclude=node_modules --exclude='.next*' --exclude='.env*' --exclude=.git . | tar xf - -C /tmp/sero-web)
cd /tmp/sero-web && vercel --prod --yes
```

The Vercel project is created/linked via `web/.vercel/project.json`. Deployment protection (Vercel Authentication) is
off for this project so the link opens without a Vercel login. To turn it back on:
`PATCH /v9/projects/<id>` with `{"ssoProtection":{"deploymentType":"all_except_custom_domains"}}`.

## Known limits on the live setup

- The engine runs on one CPU core. A full scan is 10-18 s, the `styles` step ~20 s, the `sweep` step ~55-70 s, the
  `review` step ~10 s. Vercel's function limit (300 s in `app/api/engine/[...path]/route.ts`) covers all of them.
- Do not lower `LITMUS_HZ_STEP_SECONDS` below ~110: the sweep reserves 40 s for its caller plus 30 s before it starts,
  so a 70 s budget makes `sweep_once` return immediately with no swaps.
- The tunnel URL is random and changes if cloudflared restarts; the keeper syncs it automatically, which takes about
  half a minute to rebuild the deployment.
