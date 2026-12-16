#!/usr/bin/env python3
"""Static SVG geometry & viewBox auditor for Svelte diagrams and public SVGs.

Adapted from GraphProtocol's `web/build_site.py:audit_svg_geometry`:
- Audits `web/src/lib/components/diagrams/*.svelte` and `web/public/*.svg`.
- Validates that every `<svg>` declares a valid 4-number `viewBox="vx vy vw vh"`
  with positive dimensions.
- Checks static numeric `<rect>` bounds and static `<text>` label placements
  against the declared `viewBox` (skipping dynamic Svelte `{...}` expressions).
"""

from __future__ import annotations

import pathlib
import re
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
DIAGRAMS_DIR = ROOT / "web" / "src" / "lib" / "components" / "diagrams"
PUBLIC_DIR = ROOT / "web" / "public"

SVG_OPEN_RE = re.compile(r"<svg\b([^>]*)>", re.IGNORECASE | re.DOTALL)
ATTR_RE = re.compile(r'([a-zA-Z_:][a-zA-Z0-9_.:-]*)\s*=\s*"([^"]*)"')
RECT_RE = re.compile(r"<rect\b([^>]*)>", re.IGNORECASE | re.DOTALL)
TEXT_RE = re.compile(r"<text\b([^>]*)>(.*?)</text>", re.IGNORECASE | re.DOTALL)
HTML_TAG_RE = re.compile(r"<[^>]+>")
SVELTE_EXPR_RE = re.compile(r"\{[^{}]*\}")


def parse_num(val: str | None) -> float | None:
    if val is None or "{" in val or "%" in val:
        return None
    cleaned = val.strip().removesuffix("px").removesuffix("pt")
    try:
        return float(cleaned)
    except ValueError:
        return None


def parse_attrs(raw: str) -> dict[str, str]:
    return {k.lower(): v for k, v in ATTR_RE.findall(raw)}


def strip_svelte_comments(text: str) -> str:
    return re.sub(r"<!--.*?-->", "", text, flags=re.DOTALL)


def audit_file(path: pathlib.Path) -> tuple[int, list[str]]:
    raw = strip_svelte_comments(path.read_text(encoding="utf-8"))
    errors: list[str] = []
    svg_matches = list(SVG_OPEN_RE.finditer(raw))
    if not svg_matches:
        return 0, errors

    # Estimate viewBox from the primary <svg> element (or check each <svg> in order).
    for idx, m in enumerate(svg_matches):
        raw_attrs = m.group(1)
        start = m.end()
        end = raw.find("</svg>", start)
        if end == -1:
            errors.append(f"{path.name}: unclosed <svg> #{idx + 1}")
            continue
        if re.search(r"\bviewBox\s*=\s*\{", raw_attrs, re.IGNORECASE):
            # Dynamic Svelte viewBox expression: verified tag closure, skip static bounds arithmetic.
            continue
        attrs = parse_attrs(raw_attrs)
        vb = attrs.get("viewbox")
        if not vb:
            errors.append(f"{path.name}: <svg> #{idx + 1} missing viewBox")
            continue
        parts = vb.replace(",", " ").split()
        if len(parts) != 4:
            errors.append(f"{path.name}: invalid viewBox '{vb}'")
            continue
        try:
            vx, vy, vw, vh = [float(p) for p in parts]
        except ValueError:
            errors.append(f"{path.name}: non-numeric viewBox '{vb}'")
            continue
        if vw <= 0 or vh <= 0:
            errors.append(f"{path.name}: non-positive viewBox dimensions '{vb}'")
            continue

        body = raw[start:end]

        for r_idx, rm in enumerate(RECT_RE.finditer(body)):
            ra = parse_attrs(rm.group(1))
            rw = parse_num(ra.get("width"))
            rh = parse_num(ra.get("height"))
            rx = parse_num(ra.get("x"))
            ry = parse_num(ra.get("y"))
            if rw is not None and rw < 0:
                errors.append(f"{path.name}: <rect> #{r_idx + 1} negative width {rw}")
            if rh is not None and rh < 0:
                errors.append(f"{path.name}: <rect> #{r_idx + 1} negative height {rh}")
            if rx is not None and rw is not None and (rx < vx - 2 or rx + rw > vx + vw + 2):
                errors.append(
                    f"{path.name}: <rect> #{r_idx + 1} horizontal overflow [{rx}, {rx + rw}] vs [{vx}, {vx + vw}]"
                )
            if ry is not None and rh is not None and (ry < vy - 2 or ry + rh > vy + vh + 2):
                errors.append(
                    f"{path.name}: <rect> #{r_idx + 1} vertical overflow [{ry}, {ry + rh}] vs [{vy}, {vy + vh}]"
                )

        for t_idx, tm in enumerate(TEXT_RE.finditer(body)):
            ta = parse_attrs(tm.group(1))
            tx = parse_num(ta.get("x"))
            ty = parse_num(ta.get("y"))
            label_raw = HTML_TAG_RE.sub("", tm.group(2))
            if "{" in label_raw:
                # Dynamic interpolated Svelte text: skip geometric width check unless x/y static out-of-bounds.
                if ty is not None and (ty < vy - 2 or ty > vy + vh + 4):
                    errors.append(
                        f"{path.name}: <text> #{t_idx + 1} vertical overflow y={ty} vs [{vy}, {vy + vh}]"
                    )
                continue
            label = " ".join(label_raw.split())
            if not label or tx is None or ty is None:
                continue
            if ty < vy - 2 or ty > vy + vh + 4:
                errors.append(
                    f"{path.name}: <text> #{t_idx + 1} '{label[:24]}' y={ty} out of [{vy}, {vy + vh}]"
                )
            fs = parse_num(ta.get("font-size")) or 12.0
            est_w = len(label) * fs * 0.56
            anchor = ta.get("text-anchor", "start").lower()
            if anchor == "middle":
                left, right = tx - est_w / 2.0, tx + est_w / 2.0
            elif anchor == "end":
                left, right = tx - est_w, tx
            else:
                left, right = tx, tx + est_w
            if left < vx - 12 or right > vx + vw + 12:
                errors.append(
                    f"{path.name}: <text> #{t_idx + 1} '{label[:24]}' approx [{left:.1f}, {right:.1f}] overflows [{vx}, {vx + vw}]"
                )

    return len(svg_matches), errors


def main() -> int:
    targets: list[pathlib.Path] = []
    if DIAGRAMS_DIR.is_dir():
        targets.extend(sorted(DIAGRAMS_DIR.glob("*.svelte")))
    if PUBLIC_DIR.is_dir():
        targets.extend(sorted(PUBLIC_DIR.glob("*.svg")))

    total_svgs = 0
    all_errors: list[str] = []
    for target in targets:
        count, errs = audit_file(target)
        total_svgs += count
        all_errors.extend(errs)

    if all_errors:
        print(f"SVG geometry audit FAILED ({len(all_errors)} issues across {len(targets)} files):")
        for e in all_errors:
            print(f"  - {e}")
        return 1

    print(f"SVG geometry audit OK: {len(targets)} files checked, {total_svgs} <svg> elements, 0 errors.")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
