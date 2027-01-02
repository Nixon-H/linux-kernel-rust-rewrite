# Session archive: `equal-somersault` — Linux-kernel-in-Rust rewrite (Devin CLI session)

Exported 2027-01-02 from `~/.local/share/devin/cli/sessions.db` — the complete message tree of the
session that produced this repository, INCLUDING all 277 subagent execution chains (they are branches
of the same session forest: waves 1-24 conversion lanes, their tool calls, outputs, and reports).

## Contents

| file | compressed | contents |
|------|-----------|----------|
| `transcript-readable.md.gz` | 56 MB | Human-readable transcript: every user message and assistant reply verbatim, tool calls as one-line summaries, tool outputs truncated to 400 chars. **Start here.** |
| `full-no-thinking.jsonl.xz` | 83 MB | Lossless session record (JSONL, one message per line) — user/assistant/tool messages complete, INCLUDING full tool outputs. Excludes only assistant thinking and near-identical system-prompt boilerplate. |
| `thinking-only.jsonl.xz.part-00` + `.part-01` | 63+63 MB | The assistant reasoning stream, split to fit GitHub's 100MB file limit. Recombine: `cat thinking-only.jsonl.xz.part-00 thinking-only.jsonl.xz.part-01 > thinking-only.jsonl.xz` |

## Regeneration / verification

Source: sqlite db table `message_nodes` filtered to `session_id='equal-somersault'`, ordered by `row_id`.
275,029 message nodes. Raw volume ~2.4GB (tool outputs dominate). Compression: xz -6 / gzip -9.

Exclusions: `system` role messages (repeated boilerplate system prompts, ~50MB of near-duplicates).
Nothing else was dropped from `full-no-thinking` — assistant `content`, `tool_calls`, and tool results
are byte-preserved within each JSON line.

Note: the session was live when exported; anything after 2027-01-02 ~10:15 UTC is not in this archive.
