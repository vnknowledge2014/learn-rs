#!/usr/bin/env python3
"""Audit generated chapter `ste100Summary.en` entries against ASD-STE100 rules.

Ported and adapted from GraphProtocol's `dist/check-ste100.py` discipline:
- Mask inline `code` spans as a single CODETOKEN before word counting.
- Protect decimal numbers (e.g., 95.24) from sentence boundary splits.
- Reject banned hype/vague words, passive constructions, ellipsis, raw `$`,
  and sentences exceeding 25 words in generated English summaries.
"""

from __future__ import annotations

import json
import pathlib
import re
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
CHAPTERS_DIR = ROOT / "web" / "public" / "content" / "chapters"
MAX_WORDS = 25

BANNED_WORDS_RE = re.compile(
    r"\b("
    r"utilize|utilizes|utilized|utilizing|"
    r"leverage|leverages|leveraged|leveraging|"
    r"facilitate|facilitates|facilitated|facilitating|"
    r"ensure|ensures|ensured|ensuring|"
    r"seamless|seamlessly|"
    r"robust|holistic|delve|tapestry|"
    r"paradigm|paradigms|synergy|cutting-edge|"
    r"moreover|furthermore|nevertheless|effortlessly|"
    r"unlock|unlocks|empower|empowers|"
    r"game-changer|revolutionize|revolutionizes"
    r")\b",
    re.IGNORECASE,
)

# Clear passive auxiliaries followed by regular -ed past participles (skipping common adjectival forms
# only when unambiguous? Keep strict like STE-100 so build-content output stays active-voice).
PASSIVE_RE = re.compile(
    r"\b(?:is|are|was|were|be|been|being)\s+(?:[a-z]+ly\s+)?([a-z]{3,}ed)\b",
    re.IGNORECASE,
)
PASSIVE_ADJECTIVE_EXCEPTIONS = {
    "abstracted",
    "advanced",
    "aligned",
    "armed",
    "automated",
    "balanced",
    "based",
    "bounded",
    "cached",
    "chained",
    "closed",
    "compiled",
    "detailed",
    "deterministic",
    "distributed",
    "embedded",
    "encrypted",
    "isolated",
    "layered",
    "locked",
    "matched",
    "pinned",
    "sandboxed",
    "scoping",
    "scoped",
    "shared",
    "structured",
    "tainted",
    "typed",
    "unified",
    "verified",
}

INLINE_CODE_RE = re.compile(r"`[^`]+`")
DECIMAL_RE = re.compile(r"(?<=\d)\.(?=\d)")
SENTENCE_SPLIT_RE = re.compile(r"(?<=[.!?])\s+")


def mask_tokens(text: str) -> str:
    masked = INLINE_CODE_RE.sub("CODETOKEN", text)
    return DECIMAL_RE.sub("_DOT_", masked)


def check_sentence(loc: str, sentence: str) -> list[str]:
    issues: list[str] = []
    if "…" in sentence or "..." in sentence:
        issues.append(f"{loc}: contains ellipsis ('…' / '...')")
    if "$" in sentence:
        issues.append(f"{loc}: contains unstripped '$' math/dollar token")

    masked = mask_tokens(sentence)
    for m in BANNED_WORDS_RE.finditer(masked):
        issues.append(f"{loc}: banned non-STE100 word '{m.group(0)}'")

    for m in PASSIVE_RE.finditer(masked):
        part = m.group(1).lower()
        if part not in PASSIVE_ADJECTIVE_EXCEPTIONS:
            issues.append(f"{loc}: passive construction '{m.group(0)}'")

    words = [w for w in masked.split() if any(ch.isalnum() for ch in w)]
    if len(words) > MAX_WORDS:
        issues.append(f"{loc}: sentence has {len(words)} words (limit {MAX_WORDS}): {sentence}")
    return issues


def main() -> int:
    if not CHAPTERS_DIR.is_dir():
        print(f"ERROR: Missing generated chapters dir: {CHAPTERS_DIR}", file=sys.stderr)
        return 1

    files = sorted(CHAPTERS_DIR.glob("*.json"))
    if not files:
        print(f"ERROR: No generated chapter JSON files in {CHAPTERS_DIR}", file=sys.stderr)
        return 1

    all_issues: list[str] = []
    checked_fields = 0

    for path in files:
        data = json.loads(path.read_text(encoding="utf-8"))
        ste = data.get("ste100Summary") or {}
        en = ste.get("en")
        texts: list[tuple[str, str]] = []
        if isinstance(en, list):
            for idx, item in enumerate(en):
                if item:
                    texts.append((f"en[{idx}]", str(item)))
        elif isinstance(en, dict):
            if en.get("lead"):
                texts.append(("en.lead", str(en["lead"])))
            for idx, b in enumerate(en.get("bullets") or []):
                texts.append((f"en.bullets[{idx}]", str(b)))

        if not texts:
            all_issues.append(f"{path.name}: missing ste100Summary.en content")
            continue

        for label, raw in texts:
            checked_fields += 1
            protected = DECIMAL_RE.sub("_DOT_", raw)
            for s_idx, sent in enumerate(SENTENCE_SPLIT_RE.split(protected.strip())):
                sent = sent.replace("_DOT_", ".").strip()
                if not sent:
                    continue
                all_issues.extend(check_sentence(f"{path.stem}:{label}[{s_idx}]", sent))

    if all_issues:
        print(f"STE-100 audit FAILED ({len(all_issues)} issues across {len(files)} chapters):")
        for issue in all_issues[:40]:
            print(f"  - {issue}")
        if len(all_issues) > 40:
            print(f"  ... and {len(all_issues) - 40} more")
        return 1

    print(
        f"STE-100 audit OK: {len(files)} chapters, {checked_fields} English fields, "
        f"0 violations (max {MAX_WORDS} words/sentence)."
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
