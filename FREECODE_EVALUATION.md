# Evaluation: freecode.sh — usefulness for the kernel migration program

Investigated 2026-12-28 by direct inspection of the service landing page, documentation, and the
user-provided browser network capture of the workspace API. Same evaluation discipline as the
kakuji investigation: evidence-based, not marketing-based.

## What freecode.sh actually is

A sponsor-funded AI coding workspace (web browser projects + desktop app). Users connect GitHub
or start projects in-browser; "sponsors fund your inference" — no API key, no subscription.
Models offered: DeepSeek 4.1 Flash, Muse Ember 1.1 (defaults), Gemini Helium (promo). Desktop
can alternatively run chats through a user's own Claude Code / Codex / Antigravity plan.

## Hard constraints documented in their own usage-limits page

- Guest trial: one browser project, up to three prompts total (non-renewing).
- Signed-in: daily per-model allowance windows (24h rolling); "longer tasks can use more of
  your balance, so the number of prompts varies".
- **Cloud projects share eight hours of running time per account per day** — hard ceiling.
- Automation surface: cookie-authenticated browser webapp endpoints (projects/prompt/chats/
  websocket events) — no supported programmatic API. Driving it headlessly would be fragile
  and contrary to the free tier's intent.

## Usefulness assessment for this program (honest)

### The binding constraints of the kernel program are not model access

The tier-upgrade pipeline's hard requirements per unit:
1. Access to the pristine kernel tree, the allyesconfig bulk-build tree, the migration build
   tree, oracle objects, and the generated bindings — tens of GB of local infrastructure.
2. Execution of the verification loop (`compile_genuine_port.py` + `oracle_interface_diff.py`)
   against those trees, iterating sometimes for hours per difficult unit.
3. Memory-hungry parallel rustc compiles plus kernel rebuilds and QEMU boot validation.

freecode cloud projects cannot reach any of this environment. Without the verification loop,
authorship output would be unverifiable drafts — exactly the contamination class this program
has repeatedly had to purge. The desktop app runs locally but is a general-purpose chat
workspace, not something that can be scripted into the verification pipeline; the subagents
already operating inside this environment have strictly better access to everything that
matters.

### Economics do not scale

Batch-1 (10 units) consumed roughly 15-20 agent-hours of deep iteration. The genuine-port
backlog is ~24K units. At 8 cloud-hours/day/account and daily prompt allowances, freecode's
free tier could not sustain even a fraction of one batch per day, and automating a free
consumer tier for bulk work is inappropriate regardless of its terms.

### Model fit is unknown-to-unfavorable

The demonstrated quality bar (visible in batch-1 artifacts: cfg-exact conditional compilation,
migration-verified struct layouts, oracle disassembly comparison, differential test harnesses)
came from iterative verification-driven refinement, not from any particular model brand.
DeepSeek-Flash-class speed-optimized models are not obviously suited to this depth, and there
is no way to enforce the verification loop inside their workspace anyway.

### What is genuinely transferable (small)

- The sponsor-funded inference model is interesting as a democratization pattern but irrelevant
  to infrastructure needs.
- Their "project instructions and skills" concept echoes the briefing discipline already used
  here (COMMON.md pilot-encoded authorship rules) — validation that per-project discipline
  files are the right pattern, nothing more.

## Verdict

**Not useful for this program.** The constraint is verification-in-environment, not inference
access; freecode cannot host the environment, cannot be automated legitimately at the required
scale, and its free-tier economics are three orders of magnitude too small. The subagent
pipeline operating directly in this environment remains the correct scaling mechanism. Not
adopted; documented for completeness per the user's request.
