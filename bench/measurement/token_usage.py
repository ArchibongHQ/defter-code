#!/usr/bin/env python3
"""Token-usage reader for metrics 5 and 6.

Reads a provider usage response (JSON) as emitted by the harness and
prints the token split. Input format — the harness writes usage.json
with the raw provider usage plus, where the harness can report it, a
per-section breakdown of the prompt:

  {
    "prompt_tokens": 1234, "completion_tokens": 56,
    "cached_tokens": 900, "reasoning_tokens": 0,
    "breakdown": {
      "system_prompt": 400, "skill_index": 300,
      "tool_definitions": 350, "user_prompt": 184
    }
  }

Output (JSON on stdout):
  {
    "prompt_tokens": ..., "completion_tokens": ..., "total_tokens": ...,
    "cached_tokens": ..., "reasoning_tokens": ...,
    "breakdown": {...} | null,
    "harness_tax": <system_prompt + tool_definitions> | null,
    "harness_tax_known": true | false
  }

The harness "tax" (system prompt + tool definitions) is the number to
optimise (plan section 7.2, metric 5). If the harness cannot report the
per-section split, totals are still reported and harness_tax is null —
never estimated. Figures come from the provider's usage response, not
from a tokeniser estimate.

Usage:
  python3 token_usage.py usage.json
"""

import json
import sys
from pathlib import Path

TAX_FIELDS = ("system_prompt", "tool_definitions")


def read_usage(path: Path) -> dict:
    with open(path, encoding="utf-8") as f:
        raw = json.load(f)
    # Accept either a bare usage object or one nested under "usage".
    usage = raw.get("usage", raw) if isinstance(raw, dict) else raw
    prompt = usage.get("prompt_tokens")
    completion = usage.get("completion_tokens")
    if prompt is None or completion is None:
        raise ValueError("usage file %s lacks prompt_tokens/completion_tokens"
                         % path)
    breakdown = usage.get("breakdown")
    tax = None
    if isinstance(breakdown, dict) and all(
            isinstance(breakdown.get(k), int) for k in TAX_FIELDS):
        tax = sum(breakdown[k] for k in TAX_FIELDS)
    return {
        "prompt_tokens": prompt,
        "completion_tokens": completion,
        "total_tokens": prompt + completion,
        "cached_tokens": usage.get("cached_tokens"),
        "reasoning_tokens": usage.get("reasoning_tokens"),
        "breakdown": breakdown if isinstance(breakdown, dict) else None,
        "harness_tax": tax,
        "harness_tax_known": tax is not None,
    }


def main():
    if len(sys.argv) != 2:
        sys.stderr.write("usage: token_usage.py <usage.json>\n")
        return 2
    try:
        print(json.dumps(read_usage(Path(sys.argv[1])), indent=2))
    except (OSError, ValueError, json.JSONDecodeError) as e:
        sys.stderr.write("ERROR: %s\n" % e)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
