#!/usr/bin/env python3
"""Kiểm tra và sửa lỗi căn lề/khung sơ đồ ASCII (box-drawing) trong giáo trình Markdown.

    python3 scripts/check-ascii.py              # kiểm tra toàn bộ sách (thoát 1 nếu có lỗi)
    python3 scripts/check-ascii.py --fix        # tự động căn chỉnh hộp đơn, bảng và emoji trong khung
    python3 scripts/check-ascii.py --verbose    # in chi tiết từng dòng lỗi

Kiểm tra các lỗi thật làm vỡ giao diện trên terminal / mdBook / Web Lab:
1. Ký tự Tab (`\\t`) bên trong khối sơ đồ.
2. Emoji rộng 2 cột (✅, ❌, ⚠, 🚀...) nằm bên trong khung `│ ... │` gây lệch font monospace.
3. Lệch tường phải (`outer_right_drift`) hoặc mất tường phải (`missing_right_wall`) trên hộp `┌─┐`/`╔═╗`/`╭─╮`.
4. Lệch vách cột bên trong (`inner_col_drift`) giữa `┬`/`┼`/`┴` và thân `│`.
5. Vách phân chia ngang dùng nhầm `│───...───│` thay vì `├───...───┤`.
"""
import argparse
import glob
import os
import re
import sys
import unicodedata

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))

BOX_CHARS = set("┌┐└┘├┤┬┴┼─│═║╔╗╚╝╠╣╦╩╬╭╮╰╯")
DIAG_LANGS = {"", "text", "ascii", "plaintext", "txt", "diagram"}
EMOJI_WIDE = set(
    "✅❌⚡⚠🔴🟢🟡🟠🔵🟣⚫⚪⛔🚫🛑🔥💡🎯📦🛡🔒🔓🔑🦀🚀🧠⚙⭐✨💥🎉📌📍🔍🔎📊📈📉🧪🧰🔧🔨💻🖥🌐📁📄📜🗂📋✏📝"
)

EMOJI_REPLACEMENTS = [
    ("❌", "[X]"),
    ("✅", "[OK]"),
    ("⚠️", "[!]"),
    ("⚠", "[!]"),
    ("🚀", "[*]"),
    ("🔒", "[LOCK]"),
    ("🔓", "[OPEN]"),
    ("🔑", "[KEY]"),
    ("🛡", "[SHIELD]"),
    ("🛡️", "[SHIELD]"),
    ("🔥", "[HOT]"),
    ("💡", "[TIP]"),
    ("🎯", "[GOAL]"),
    ("📦", "[PKG]"),
    ("⚡", "[ZAP]"),
    ("⚡️", "[ZAP]"),
    ("📌", "[PIN]"),
    ("📍", "[AT]"),
    ("🧪", "[TEST]"),
    ("🧠", "[AI]"),
    ("🦀", "[RUST]"),
    ("🟢", "(G)"),
    ("🔴", "(R)"),
    ("🟡", "(Y)"),
    ("🔵", "(B)"),
    ("⭕", "(O)"),
    ("⭐", "[*]"),
    ("✨", "[*]"),
    ("🔍", "[FIND]"),
    ("🔎", "[FIND]"),
    ("⚙", "[CFG]"),
    ("⚙️", "[CFG]"),
    ("⛔", "[STOP]"),
    ("🚫", "[NO]"),
    ("🛑", "[STOP]"),
    ("🛑", "[STOP]"),
    ("💥", "[BOOM]"),
    ("🧰", "[KIT]"),
    ("🔧", "[FIX]"),
    ("🔨", "[BLD]"),
    ("📝", "[NOTE]"),
    ("📋", "[LIST]"),
    ("🗂", "[DIR]"),
    ("📁", "[DIR]"),
    ("📄", "[DOC]"),
    ("📜", "[LOG]"),
    ("💻", "[CPU]"),
    ("🖥", "[PC]"),
    ("🌐", "[NET]"),
    ("📊", "[STAT]"),
    ("📈", "[UP]"),
    ("📉", "[DN]"),
    ("✏", "[EDIT]"),
]


def char_width(ch: str) -> int:
    cp = ord(ch)
    if cp in (0xFE0F, 0xFE0E, 0x200D):
        return 0
    if unicodedata.category(ch) in ("Mn", "Me", "Cf"):
        return 0
    if ch in EMOJI_WIDE or (0x1F000 <= cp <= 0x1FAFF):
        return 2
    if unicodedata.east_asian_width(ch) in ("W", "F"):
        return 2
    return 1


def disp_width(s: str) -> int:
    return sum(char_width(c) for c in s)


def to_col_map(line: str):
    m = {}
    c = 0
    for ch in line:
        w = char_width(ch)
        if w > 0:
            m[c] = ch
            c += w
    return m, c


def target_files():
    chs = sorted(glob.glob(os.path.join(ROOT, "chuong_*.md")))
    for extra in ("PHU_LUC_A_FANTASY_LAND.md", "ROADMAP.md", "README.md"):
        p = os.path.join(ROOT, extra)
        if os.path.exists(p):
            chs.append(p)
    return chs


def replace_emoji_in_box_line(line: str) -> str:
    # Only normalize wide emojis inside lines that have vertical box walls │ or ║
    if not ("│" in line or "║" in line):
        return line
    out = line
    for em, repl in EMOJI_REPLACEMENTS:
        if em in out:
            out = out.replace(em, repl)
    return out


def pad_to_disp(s: str, width: int) -> str:
    cur = disp_width(s)
    if cur < width:
        return s + " " * (width - cur)
    return s


def is_rule_body(s: str, style: str) -> bool:
    h_ok = set("─┬┴┼═╦╩╬")
    return len(s) >= 3 and all(c in h_ok for c in s)


def _is_pure_rule(inner: str) -> bool:
    return len(inner) >= 1 and all(c in "─═" for c in inner)


def _has_real_child_box(body_rows: list[str], ind_len: int) -> bool:
    for row in body_rows[1:-1]:
        mid = row[ind_len + 1 : -1]
        if re.search(r"[┌╔╭][─═]+[┐╗╮]|[└╚╰][─═]+[┘╝╯]", mid):
            return True
    return False


def _align_outer_right_wall(
    out: list[str],
    i: int,
    closed_idx: int,
    ind: str,
    open_c: str,
    close_c: str,
    bot_l: str,
    bot_r: str,
    mid_l: str,
    mid_r: str,
    is_pure_top: bool,
) -> None:
    h_bar = "═" if open_c == "╔" else "─"
    v_bar = "║" if open_c == "╔" else "│"
    orig_w = disp_width(out[i])
    bot_w = disp_width(out[closed_idx])
    max_row_w = max(orig_w, bot_w)
    for k in range(i + 1, closed_idx):
        rk = out[k]
        l_w = rk[len(ind)]
        r_w = rk[-1]
        rk_in = rk[len(ind) + 1 : -1]
        if l_w == mid_l and r_w == mid_r and is_rule_body(rk_in, open_c):
            if not _is_pure_rule(rk_in):
                max_row_w = max(max_row_w, disp_width(rk))
            continue
        tr = rk[:-1].rstrip(" ")
        tr_w = disp_width(tr)
        if tr == ind + v_bar or tr_w + 1 == orig_w or tr.endswith(("┐", "┘", "┤", "╗", "╝", "╣", "╮", "╯")):
            req = tr_w + 1
        else:
            req = tr_w + 2
        max_row_w = max(max_row_w, req)

    target_in = max_row_w - len(ind) - 2
    if is_pure_top:
        out[i] = f"{ind}{open_c}{h_bar * target_in}{close_c}"
    else:
        inner_t = out[i][len(ind) + 1 : -1]
        cur_in = disp_width(inner_t)
        if cur_in < target_in:
            m_t = re.match(rf"^({re.escape(h_bar)}+)(.*?)({re.escape(h_bar)}+)$", inner_t)
            if m_t:
                core_t = m_t.group(2)
                rem = target_in - disp_width(core_t)
                out[i] = f"{ind}{open_c}{h_bar * (rem // 2)}{core_t}{h_bar * (rem - rem // 2)}{close_c}"
            else:
                out[i] = f"{ind}{open_c}{inner_t}{h_bar * (target_in - cur_in)}{close_c}"

    bot_mid = out[closed_idx][len(ind) + 1 : -1]
    if len(bot_mid) and all(c in "─═" for c in bot_mid):
        out[closed_idx] = f"{ind}{bot_l}{h_bar * target_in}{bot_r}"
    else:
        cur_b = disp_width(bot_mid)
        if cur_b < target_in:
            out[closed_idx] = f"{ind}{bot_l}{bot_mid}{h_bar * (target_in - cur_b)}{bot_r}"

    for k in range(i + 1, closed_idx):
        rk = out[k]
        l_w = rk[len(ind)]
        r_w = rk[-1]
        rk_in = rk[len(ind) + 1 : -1]
        if l_w == mid_l and r_w == mid_r and is_rule_body(rk_in, open_c):
            if _is_pure_rule(rk_in):
                out[k] = f"{ind}{mid_l}{h_bar * target_in}{mid_r}"
            else:
                cur_m = disp_width(rk_in)
                if cur_m < target_in:
                    out[k] = f"{ind}{mid_l}{rk_in}{h_bar * (target_in - cur_m)}{mid_r}"
        elif l_w == v_bar and r_w == v_bar:
            inner_b = rk_in.rstrip(" ")
            out[k] = f"{ind}{v_bar}{pad_to_disp(inner_b, target_in)}{v_bar}"


def _split_body_by_juncs(inner: str, v_bar: str, kcols: int, exp_junc_cols: list[int] | None) -> list[str] | None:
    raw_cells = inner.split(v_bar)
    if len(raw_cells) == kcols:
        return raw_cells
    if len(raw_cells) < kcols or not exp_junc_cols or len(exp_junc_cols) != kcols - 1:
        return None
    # Pick kcols - 1 occurrences of v_bar closest to exp_junc_cols (allowing extra │ arrows inside cells)
    pipe_positions = []
    col = 0
    for idx_ch, ch in enumerate(inner):
        if ch == v_bar:
            pipe_positions.append((idx_ch, col))
        col += char_width(ch)
    chosen = []
    min_pos_idx = -1
    for ej in exp_junc_cols:
        cands = [(pi, idx_ch, pcol) for pi, (idx_ch, pcol) in enumerate(pipe_positions) if pi > min_pos_idx and abs(pcol - ej) <= 6]
        if not cands:
            return None
        best_pi, best_idx, _ = min(cands, key=lambda x: abs(x[2] - ej))
        chosen.append(best_idx)
        min_pos_idx = best_pi
    parts = []
    prev = 0
    for bidx in chosen:
        parts.append(inner[prev:bidx])
        prev = bidx + 1
    parts.append(inner[prev:])
    return parts


def _col_to_char_idx(line: str, target_col: int) -> int | None:
    c = 0
    for idx, ch in enumerate(line):
        if c == target_col:
            return idx
        w = char_width(ch)
        if c > target_col:
            return None
        c += w
    if c == target_col:
        return len(line)
    return None


def _fix_single_outer_pass(lines: list[str]) -> list[str]:
    out = list(lines)
    i = 0
    while i < len(out):
        m_top = re.match(r"^(\s*)([┌╔╭])(.*)([┐╗╮])\s*$", out[i])
        if m_top and not any(c in out[i][len(m_top.group(1)) + 1 : -1] for c in "┌╔╭┐╗╮│║"):
            ind, open_c, close_c = m_top.group(1), m_top.group(2), m_top.group(4)
            bot_l = {"┌": "└", "╔": "╚", "╭": "╰"}[open_c]
            bot_r = {"┌": "┘", "╔": "╝", "╭": "╯"}[open_c]
            mid_l = "╠" if open_c == "╔" else "├"
            mid_r = "╣" if open_c == "╔" else "┤"
            wall_chars = {"┌": set("│├└"), "╔": set("║╠╚"), "╭": set("│├╰")}[open_c]

            j = i + 1
            closed_idx = None
            while j < len(out):
                rj = out[j]
                if not rj.startswith(ind) or len(rj) <= len(ind) or rj[len(ind)] not in wall_chars:
                    break
                if rj[len(ind)] == bot_l and re.search(rf"{re.escape(bot_r)}\s*$", rj):
                    closed_idx = j
                    break
                j += 1

            if closed_idx is not None and closed_idx - i >= 2:
                for k in range(i + 1, closed_idx):
                    rk = out[k]
                    inner = rk[len(ind) + 1 :]
                    if rk[len(ind)] in ("│", "║") and len(inner) >= 4 and inner[-1] in ("│", "║"):
                        core = inner[:-1]
                        if all(c in "─═┼┬┴╦╩" for c in core) and any(c in "─═" for c in core):
                            out[k] = f"{ind}{mid_l}{core}{mid_r}"

                body_rows = out[i : closed_idx + 1]
                has_child_box = _has_real_child_box(body_rows, len(ind))
                has_trailing_outside = any(
                    row.rstrip()[-1] not in "│║┤╣┐╗╮┘╝╯" for row in body_rows
                )
                top_mid = out[i][len(ind) + 1 : -1]
                is_pure_top = all(c in "─═┬╦" for c in top_mid)
                if not has_trailing_outside:
                    h_bar = "═" if open_c == "╔" else "─"
                    v_bar = "║" if open_c == "╔" else "│"

                    if has_child_box:
                        _align_outer_right_wall(
                            out, i, closed_idx, ind, open_c, close_c, bot_l, bot_r, mid_l, mid_r, is_pure_top
                        )
                        i = closed_idx + 1
                        continue

                    div_indices = []
                    for idx_r, row in enumerate(body_rows):
                        inner = row[len(ind) + 1 : -1]
                        if idx_r == 0 or idx_r == len(body_rows) - 1:
                            div_indices.append(idx_r)
                        elif row[len(ind)] == mid_l and row[-1] == mid_r and is_rule_body(inner, open_c):
                            div_indices.append(idx_r)

                    simple_split_safe = True
                    row_specs = []
                    for idx_r, row in enumerate(body_rows):
                        if idx_r == 0:
                            inner = row[len(ind) + 1 : -1]
                            if all(c in "─═┬╦" for c in inner):
                                segs = [disp_width(s) for s in re.split(r"[┬╦]", inner)]
                                row_specs.append(("top", (segs, inner)))
                            else:
                                row_specs.append(("top_title", inner))
                        elif idx_r == len(body_rows) - 1:
                            inner = row[len(ind) + 1 : -1]
                            if all(c in "─═┴╩" for c in inner):
                                segs = [disp_width(s) for s in re.split(r"[┴╩]", inner)]
                                row_specs.append(("bot", (segs, inner)))
                            else:
                                simple_split_safe = False
                        elif idx_r in div_indices:
                            inner = row[len(ind) + 1 : -1]
                            row_specs.append(("div", inner))
                        else:
                            if not (row[len(ind)] == v_bar and row[-1] == v_bar):
                                simple_split_safe = False
                                break
                            row_specs.append(("raw_body", row[len(ind) + 1 : -1]))

                    if simple_split_safe:
                        spans = []
                        cur = []
                        for item in zip(range(len(body_rows)), row_specs):
                            idx_r, spec = item
                            if spec[0] == "div" and not any(c in spec[1] for c in "┼╬┬┴╦╩"):
                                if cur:
                                    spans.append(cur)
                                spans.append([item])
                                cur = []
                            else:
                                cur.append(item)
                        if cur:
                            spans.append(cur)

                        rebuilt = [None] * len(body_rows)
                        span_widths = []
                        can_rebuild_columns = True
                        span_plans = []

                        for sp in spans:
                            if len(sp) == 1 and sp[0][1][0] == "div":
                                span_plans.append(("pure_div", sp[0][0], None))
                                continue

                            # Determine expected column count & junction positions from rule lines if any
                            rule_kcols = set()
                            exp_junc_cols = None
                            has_top_title = False
                            for _, (rk_kind, rk_val) in sp:
                                if rk_kind == "top_title":
                                    has_top_title = True
                                elif rk_kind == "top":
                                    segs, raw_top = rk_val
                                    rule_kcols.add(len(segs))
                                    if len(segs) > 1 and exp_junc_cols is None:
                                        exp_junc_cols = []
                                        pos = 0
                                        for s in re.split(r"([┬╦])", raw_top):
                                            if s in ("┬", "╦"):
                                                exp_junc_cols.append(pos)
                                            pos += disp_width(s)
                                elif rk_kind == "bot":
                                    segs, _ = rk_val
                                    rule_kcols.add(len(segs))
                                elif rk_kind == "div":
                                    parts = re.split(r"[┼╬┬┴╦╩]", rk_val)
                                    rule_kcols.add(len(parts))
                                    if len(parts) > 1 and exp_junc_cols is None:
                                        exp_junc_cols = []
                                        pos = 0
                                        for s in re.split(r"([┼╬┬┴╦╩])", rk_val):
                                            if s in "┼╬┬┴╦╩":
                                                exp_junc_cols.append(pos)
                                            pos += disp_width(s)

                            if len(rule_kcols) == 1 and not has_top_title:
                                kcols = next(iter(rule_kcols))
                                col_max = [0] * kcols
                                parsed_sp = []
                                ok_sp = True
                                for idx_r, (rk_kind, rk_val) in sp:
                                    if rk_kind in ("top", "bot"):
                                        segs, _ = rk_val
                                        for ci, w in enumerate(segs):
                                            col_max[ci] = max(col_max[ci], w)
                                        parsed_sp.append((idx_r, rk_kind, segs))
                                    elif rk_kind == "div":
                                        parts = re.split(r"[┼╬┬┴╦╩]", rk_val)
                                        for ci, p in enumerate(parts):
                                            col_max[ci] = max(col_max[ci], disp_width(p))
                                        parsed_sp.append((idx_r, "div", rk_val))
                                    elif rk_kind == "raw_body":
                                        if kcols == 1:
                                            cells = [rk_val]
                                        else:
                                            cells = _split_body_by_juncs(rk_val, v_bar, kcols, exp_junc_cols)
                                        if cells is None:
                                            ok_sp = False
                                            break
                                        for ci, cell in enumerate(cells):
                                            trimmed_r = cell.rstrip(" ")
                                            w = disp_width(trimmed_r) + (1 if trimmed_r else 0)
                                            col_max[ci] = max(col_max[ci], w)
                                        parsed_sp.append((idx_r, "body", cells))
                                if not ok_sp:
                                    can_rebuild_columns = False
                                    break
                                total_w = sum(col_max) + (kcols - 1)
                                span_plans.append(("cols", parsed_sp, col_max))
                                span_widths.append(total_w)
                            elif has_top_title and (not rule_kcols or rule_kcols == {1}):
                                max_w = 0
                                parsed_sp = []
                                for idx_r, (rk_kind, rk_val) in sp:
                                    if rk_kind == "top_title":
                                        max_w = max(max_w, disp_width(rk_val))
                                        parsed_sp.append((idx_r, "top_title", rk_val))
                                    elif rk_kind == "raw_body":
                                        tr = rk_val.rstrip(" ")
                                        max_w = max(max_w, disp_width(tr) + (1 if tr else 0))
                                        parsed_sp.append((idx_r, "body", [rk_val]))
                                    elif rk_kind == "bot":
                                        segs, _ = rk_val
                                        max_w = max(max_w, sum(segs) + len(segs) - 1)
                                        parsed_sp.append((idx_r, "bot", segs))
                                span_plans.append(("single", parsed_sp, max_w))
                                span_widths.append(max_w)
                            else:
                                can_rebuild_columns = False
                                break

                        if can_rebuild_columns and span_widths:
                            orig_outer_inner_w = disp_width(out[i][len(ind) + 1 : -1])
                            target_inner_w = max(orig_outer_inner_w, max(span_widths))

                            for pkind, sp_data, meta in span_plans:
                                if pkind == "pure_div":
                                    rebuilt[sp_data] = f"{ind}{mid_l}{h_bar * target_inner_w}{mid_r}"
                                elif pkind == "single":
                                    for idx_r, kind, val in sp_data:
                                        if kind == "top_title":
                                            cur_w = disp_width(val)
                                            if cur_w < target_inner_w:
                                                m_t = re.match(rf"^({re.escape(h_bar)}+)(.*?)({re.escape(h_bar)}+)$", val)
                                                if m_t:
                                                    core_t = m_t.group(2)
                                                    rem = target_inner_w - disp_width(core_t)
                                                    val = (h_bar * (rem // 2)) + core_t + (h_bar * (rem - rem // 2))
                                                else:
                                                    val = val + h_bar * (target_inner_w - cur_w)
                                            rebuilt[idx_r] = f"{ind}{open_c}{val}{close_c}"
                                        elif kind == "body":
                                            raw_inner = v_bar.join(val).rstrip(" ")
                                            rebuilt[idx_r] = f"{ind}{v_bar}{pad_to_disp(raw_inner, target_inner_w)}{v_bar}"
                                        elif kind == "bot":
                                            rebuilt[idx_r] = f"{ind}{bot_l}{h_bar * target_inner_w}{bot_r}"
                                elif pkind == "cols":
                                    col_max = list(meta)
                                    cur_total = sum(col_max) + (len(col_max) - 1)
                                    extra = target_inner_w - cur_total
                                    if extra > 0:
                                        per, rem = divmod(extra, len(col_max))
                                        for ci in range(len(col_max)):
                                            col_max[ci] += per + (1 if ci < rem else 0)
                                    for idx_r, kind, val in sp_data:
                                        if kind == "top":
                                            junc = "╦" if open_c == "╔" else "┬"
                                            rebuilt[idx_r] = f"{ind}{open_c}{junc.join(h_bar * w for w in col_max)}{close_c}"
                                        elif kind == "bot":
                                            junc = "╩" if open_c == "╔" else "┴"
                                            rebuilt[idx_r] = f"{ind}{bot_l}{junc.join(h_bar * w for w in col_max)}{bot_r}"
                                        elif kind == "div":
                                            juncs = re.findall(r"[┼╬┬┴╦╩]", val)
                                            pieces = [h_bar * col_max[0]]
                                            for ci, jch in enumerate(juncs):
                                                pieces.append(jch)
                                                pieces.append(h_bar * col_max[ci + 1])
                                            rebuilt[idx_r] = f"{ind}{mid_l}{''.join(pieces)}{mid_r}"
                                        elif kind == "body":
                                            cells_out = [
                                                pad_to_disp(val[ci].rstrip(" "), col_max[ci])
                                                for ci in range(len(col_max))
                                            ]
                                            rebuilt[idx_r] = f"{ind}{v_bar}{v_bar.join(cells_out)}{v_bar}"

                            if all(r is not None for r in rebuilt):
                                out[i : closed_idx + 1] = rebuilt
                                i = closed_idx + 1
                                continue

                    _align_outer_right_wall(
                        out, i, closed_idx, ind, open_c, close_c, bot_l, bot_r, mid_l, mid_r, is_pure_top
                    )

                i = closed_idx + 1
                continue
        i += 1
    return out


def _fix_nested_or_rightmost_boxes(lines: list[str]) -> list[str]:
    """Normalize nested child boxes (before outer right wall) and rightmost parallel boxes."""
    out = list(lines)
    for _ in range(3):
        changed = False
        # Find closed sub-boxes at col L > 0 from bottom-most/innermost first
        cands = []
        for i, row in enumerate(out):
            rs = row.rstrip()
            cm, _ = to_col_map(rs)
            idx = 0
            c = 0
            while idx < len(rs):
                ch = rs[idx]
                if ch in "┌╔╭" and idx + 1 < len(rs) and rs[idx + 1] in "─═" and c > 0:
                    end_ch = {"┌": "┐", "╔": "╗", "╭": "╮"}[ch]
                    bot_l = {"┌": "└", "╔": "╚", "╭": "╰"}[ch]
                    bot_r = {"┌": "┘", "╔": "╝", "╭": "╯"}[ch]
                    wall_l = {"┌": set("│├└"), "╔": set("║╠╚"), "╭": set("│├╰")}[ch]
                    # Check if this sub-box is followed only by spaces (+ optional single outer wall at end)
                    j = idx + 1
                    jc = c + char_width(ch)
                    found_r = None
                    while j < len(rs):
                        if rs[j] == end_ch:
                            found_r = jc
                            break
                        if rs[j] in "┌╔╭│║":
                            break
                        jc += char_width(rs[j])
                        j += 1
                    if found_r is not None:
                        tail = rs[j + 1 :].strip()
                        if tail in ("", "│", "║"):
                            # Scan downward rows matching col c until bot_l..bot_r with tail in ("", "│", "║")
                            end_row = None
                            k = i + 1
                            while k < len(out):
                                rks = out[k].rstrip()
                                kcm, _ = to_col_map(rks)
                                lc = kcm.get(c)
                                if lc not in wall_l:
                                    break
                                if lc == bot_l:
                                    # verify closes with bot_r + tail in ("", "│", "║")
                                    tail_m = re.match(rf"^.*{re.escape(bot_r)}\s*([│║])?\s*$", rks)
                                    if tail_m:
                                        end_row = k
                                    break
                                k += 1
                            if end_row is not None and end_row - i >= 2:
                                cands.append((c, i, end_row, tail))
                c += char_width(ch)
                idx += 1

        # Process deepest L first (inside-out)
        for L, srow, erow, _ in sorted(cands, key=lambda x: (-x[0], x[1])):
            prefs = []
            subs = []
            outers = []
            valid = True
            for k in range(srow, erow + 1):
                rks = out[k].rstrip()
                cidx = _col_to_char_idx(rks, L)
                if cidx is None:
                    valid = False
                    break
                pref = rks[:cidx]
                rest = rks[cidx:]
                # Check if rest ends with <child_right_wall><spaces><outer_v_bar>
                m_out = re.match(r"^(.*[│║┐╗╮┘╝╯┤╣])(\s+[│║])$", rest)
                if m_out:
                    subs.append(m_out.group(1))
                    outers.append(m_out.group(2).lstrip(" "))
                elif re.match(r"^.*[│║┐╗╮┘╝╯┤╣]$", rest):
                    subs.append(rest)
                    outers.append("")
                else:
                    valid = False
                    break
            if not valid or len(set(bool(o) for o in outers)) != 1:
                continue
            fixed_sub = _fix_single_outer_pass(subs)
            if fixed_sub != subs:
                outer_wall = outers[0]
                for idx_off, fs in enumerate(fixed_sub):
                    r_k = srow + idx_off
                    if outer_wall:
                        out[r_k] = f"{prefs[idx_off] if idx_off < len(prefs) else out[r_k][:_col_to_char_idx(out[r_k].rstrip(), L)]}{fs}  {outer_wall}"
                    else:
                        cidx = _col_to_char_idx(out[r_k].rstrip(), L)
                        out[r_k] = f"{out[r_k][:cidx]}{fs}"
                changed = True
                break
        if not changed:
            break
    return out


def fix_single_outer_boxes_in_block(buf: list[str]) -> list[str]:
    """Deterministically normalize single outer boxes, nested/rightmost boxes, and emoji inside boxes."""
    lines = [replace_emoji_in_box_line(l.replace("\t", "    ").rstrip()) for l in buf]
    out = _fix_single_outer_pass(lines)
    out = _fix_nested_or_rightmost_boxes(out)
    out = _fix_single_outer_pass(out)
    return out


def audit_block(rel: str, fence_start: int, buf: list[str]):
    issues = []

    # 1. Tabs
    for off, l in enumerate(buf):
        if "\t" in l:
            issues.append(("tab_char", fence_start + 1 + off, "Tab character inside ASCII diagram"))

    # 2. Width-2 emojis inside vertical box walls
    for off, l in enumerate(buf):
        rs = l.rstrip()
        walls = [i for i, ch in enumerate(rs) if ch in "│║"]
        if len(walls) >= 2:
            ems = [c for c in rs[walls[0] + 1 : walls[-1]] if char_width(c) == 2]
            if ems:
                issues.append(("emoji_in_box", fence_start + 1 + off, f"Wide emoji {ems} inside │...│: {rs[:88]}"))

    # 3. Box geometry & inner column alignment
    active = []
    for off, l in enumerate(buf):
        ln = fence_start + 1 + off
        rs = l.rstrip()
        cmap, tot_w = to_col_map(rs)

        # Check faux inner dividers like │──────│ inside open boxes
        for bx in active:
            L, R = bx["L"], bx["R"]
            lch = cmap.get(L)
            rch = cmap.get(R)
            if lch in ("│", "║") and rch in ("│", "║"):
                span = "".join(cmap.get(k, " ") for k in range(L + 1, R))
                if len(span) >= 4 and all(c in "─═┼┬┴╦╩" for c in span) and any(c in "─═" for c in span):
                    issues.append(("faux_divider", ln, f"Use ├───┤ instead of │───│ at cols {L}..{R}"))

        # Detect new top borders
        c = 0
        i = 0
        while i < len(rs):
            ch = rs[i]
            if ch in "┌╔╭" and i + 1 < len(rs) and rs[i + 1] in "─═":
                end_ch = {"┌": "┐", "╔": "╗", "╭": "╮"}[ch]
                j = i + 1
                jc = c + char_width(ch)
                juncs = set()
                found_end = None
                while j < len(rs):
                    if rs[j] == end_ch:
                        found_end = jc
                        break
                    if rs[j] in "┌╔╭│║":
                        break
                    if rs[j] in "┬╦":
                        juncs.add(jc)
                    jc += char_width(rs[j])
                    j += 1
                if found_end is not None and (found_end - c) >= 4:
                    wall_c = {"┌": set("│├└"), "╔": set("║╠╚"), "╭": set("│├╰")}[ch]
                    wall_r = {"┌": set("│┤┘┼"), "╔": set("║╣╝╬"), "╭": set("│┤╯┼")}[ch]
                    next_ok = False
                    if off + 1 < len(buf):
                        ncm, _ = to_col_map(buf[off + 1].rstrip())
                        if ncm.get(c) in wall_c and ncm.get(found_end) in wall_r:
                            # Ignore downward tree/connector brackets like ┌───┼───┐ / │   │   │ / ▼   ▼   ▼
                            rk = off + 1
                            is_connector = False
                            while rk < len(buf):
                                rcm, _ = to_col_map(buf[rk].rstrip())
                                ch_k = rcm.get(c)
                                if ch_k in wall_c:
                                    rk += 1
                                    continue
                                if ch_k in ("▼", "↓", "v"):
                                    is_connector = True
                                break
                            if not is_connector and any(ch2 in "┴╩" for ch2 in rs[i + 1 : j]):
                                bot_l_ch = {"┌": "└", "╔": "╚", "╭": "╰"}[ch]
                                has_bot_corner = any(
                                    to_col_map(buf[rk2].rstrip())[0].get(c) == bot_l_ch
                                    for rk2 in range(off + 1, len(buf))
                                )
                                if not has_bot_corner:
                                    is_connector = True
                            if not is_connector:
                                next_ok = True
                    if next_ok:
                        active.append(
                            {"start": ln, "L": c, "R": found_end, "style": ch, "cur_juncs": set(juncs)}
                        )
                        i = j + 1
                        c = found_end + char_width(end_ch)
                        continue
            c += char_width(ch)
            i += 1

        nxt_active = []
        for bx in active:
            if bx["start"] == ln:
                nxt_active.append(bx)
                continue
            L, R = bx["L"], bx["R"]
            lch = cmap.get(L)
            wall_l = {"┌": set("│├└╞"), "╔": set("║╠╚"), "╭": set("│├╰")}[bx["style"]]
            bot_l = {"┌": "└", "╔": "╚", "╭": "╰"}[bx["style"]]
            bot_r = {"┌": "┘", "╔": "╝", "╭": "╯"}[bx["style"]]

            sib_lefts = [b2["L"] for b2 in active if b2["L"] > L and b2["L"] >= R]
            max_search = min(sib_lefts) if sib_lefts else (tot_w + 1)

            is_incoming_bot = (
                lch == "┴"
                and bx["style"] == "┌"
                and cmap.get(L - 1) in ("─", "═")
                and cmap.get(L + 1) in ("─", "═")
            )

            if lch not in wall_l and not is_incoming_bot:
                issues.append(("broken_frame", ln, f"Box started at line {bx['start']} (cols {L}..{R}) lost left wall"))
                continue

            if lch == bot_l or is_incoming_bot:
                found_r = None
                c2 = L + 1
                bot_allowed = "─═┴╩┬╦┼╬▲▼◄►" + (" ." if "..." in rs else "")
                while c2 < max_search:
                    ch2 = cmap.get(c2, " ")
                    if ch2 == bot_r:
                        found_r = c2
                        break
                    if ch2 not in bot_allowed:
                        break
                    c2 += 1
                if found_r is None:
                    issues.append(("broken_frame", ln, f"Box@{bx['start']} unclosed bottom border"))
                else:
                    if found_r != R:
                        issues.append(("outer_right_drift", ln, f"Bottom drift {found_r - R:+d} (exp col {R}, got {found_r})"))
                    if bx["cur_juncs"]:
                        bj = {c3 for c3 in range(L + 1, found_r) if cmap.get(c3) in "┴╩┼╬"}
                        if bj and bj != bx["cur_juncs"]:
                            issues.append(("inner_col_drift", ln, f"Bottom junctions {sorted(bj)} != {sorted(bx['cur_juncs'])}"))
                continue

            if lch in "├╠╞":
                found_r = None
                c2 = L + 1
                while c2 < max_search:
                    ch2 = cmap.get(c2, " ")
                    if ch2 in "┤╣╡":
                        found_r = c2
                        break
                    if ch2 not in "─═┼╬┬┴╦╩":
                        break
                    c2 += 1
                if found_r is not None:
                    if found_r != R:
                        issues.append(("outer_right_drift", ln, f"Divider drift {found_r - R:+d} (exp col {R}, got {found_r})"))
                    down_j = {c3 for c3 in range(L + 1, found_r) if cmap.get(c3) in "┬╦┼╬"}
                    up_j = {c3 for c3 in range(L + 1, found_r) if cmap.get(c3) in "┴╩┼╬"}
                    if bx["cur_juncs"] and up_j and up_j != bx["cur_juncs"]:
                        issues.append(("inner_col_drift", ln, f"Divider junctions {sorted(up_j)} != {sorted(bx['cur_juncs'])}"))
                    bx["cur_juncs"] = down_j
                nxt_active.append(bx)
                continue

            # Body row: allow side arrow exit (`┼`/`├` followed by `─`/`►`) on right wall R
            r_at_expected = cmap.get(R)
            if r_at_expected in set("│║┤╣├╠") or (
                r_at_expected == "┼" and cmap.get(R + 1) in ("─", "═", "►", "→")
            ):
                found_r = R
            else:
                child_cols = set()
                for b2 in active:
                    if b2["L"] > L and b2["R"] < R:
                        child_cols.add(b2["L"])
                        child_cols.add(b2["R"])
                cands = [
                    c3
                    for c3 in range(L + 1, max_search)
                    if cmap.get(c3) in set("│║┤╣├╠") and c3 not in child_cols and c3 not in bx["cur_juncs"]
                ]
                if cands:
                    best = min(cands, key=lambda c3: abs(c3 - R))
                    if abs(best - R) <= 24:
                        found_r = best
                        issues.append(
                            (
                                "outer_right_drift",
                                ln,
                                f"Drift {found_r - R:+d} (exp col {R}, got {found_r}): {rs[:88]}",
                            )
                        )
                    else:
                        found_r = None
                        issues.append(
                            ("missing_right_wall", ln, f"Missing right wall near col {R}: {rs[:88]}")
                        )
                else:
                    found_r = None
                    issues.append(
                        ("missing_right_wall", ln, f"Missing right wall near col {R}: {rs[:88]}")
                    )

            if found_r is not None and bx["cur_juncs"]:
                child_cols = set()
                for b2 in active:
                    if b2["L"] > L and b2["R"] < found_r:
                        child_cols.add(b2["L"])
                        child_cols.add(b2["R"])
                actual_inner = [c3 for c3 in range(L + 1, found_r) if cmap.get(c3) in "│║" and c3 not in child_cols]
                missing_j = sorted(j for j in bx["cur_juncs"] if cmap.get(j) not in "│║├┤┼╬")
                if actual_inner and missing_j:
                    issues.append(
                        ("inner_col_drift", ln, f"Inner col {actual_inner} missing {missing_j} vs {sorted(bx['cur_juncs'])}: {rs[:88]}")
                    )

            nxt_active.append(bx)
        active = nxt_active

    for bx in active:
        issues.append(("broken_frame", bx["start"], f"Unclosed box at cols {bx['L']}..{bx['R']}"))

    return issues


def process_file(path: str, fix: bool) -> tuple[int, list]:
    raw = open(path, encoding="utf-8").read()
    lines = raw.splitlines()
    had_trailing_nl = raw.endswith("\n")
    rel = os.path.basename(path)

    in_f = False
    lang = ""
    fstart = 0
    buf = []
    out_lines = []
    file_issues = []
    fixed_blocks = 0

    for idx, line in enumerate(lines, 1):
        st = line.strip()
        if st.startswith("```"):
            if not in_f:
                in_f = True
                lang = st[3:].strip()
                fstart = idx
                buf = []
                out_lines.append(line)
            else:
                in_f = False
                is_diag = lang in DIAG_LANGS and any(c in BOX_CHARS for c in "\n".join(buf))
                if fix and is_diag:
                    new_buf = fix_single_outer_boxes_in_block(buf)
                    if new_buf != buf:
                        fixed_blocks += 1
                    buf = new_buf
                if is_diag:
                    file_issues.extend(audit_block(rel, fstart, buf))
                out_lines.extend(buf)
                out_lines.append(line)
        elif in_f:
            buf.append(line)
        else:
            out_lines.append(line)

    if fix and fixed_blocks > 0:
        new_text = "\n".join(out_lines) + ("\n" if had_trailing_nl else "")
        with open(path, "w", encoding="utf-8") as fh:
            fh.write(new_text)

    return fixed_blocks, file_issues


def main():
    parser = argparse.ArgumentParser(description="Kiểm tra/sửa căn lề sơ đồ ASCII")
    parser.add_argument("--fix", action="store_true", help="Tự động sửa các hộp/bảng/emoji trong khung")
    parser.add_argument("--verbose", action="store_true", help="In chi tiết từng dòng lỗi")
    args = parser.parse_args()

    files = target_files()
    total_fixed = 0
    total_issues = 0
    failed_files = []

    for path in files:
        fixed_blocks, issues = process_file(path, args.fix)
        total_fixed += fixed_blocks
        if issues:
            total_issues += len(issues)
            failed_files.append((os.path.basename(path), issues))

    if args.fix:
        print(f"Đã chuẩn hóa tự động {total_fixed} khối sơ đồ trên {len(files)} tệp.")

    if not failed_files:
        print(f"Đã kiểm tra {len(files)} tệp Markdown (toàn bộ sơ đồ ASCII): 0 lỗi.")
        return 0

    print(f"Còn {total_issues} lỗi sơ đồ ASCII trên {len(failed_files)} / {len(files)} tệp:")
    for rel, issues in failed_files:
        print(f"  {rel}: {len(issues)} lỗi -> {issues[0][0]}@L{issues[0][1]}")
        if args.verbose:
            for kind, ln, msg in issues:
                print(f"    L{ln} [{kind}] {msg}")
    return 1


if __name__ == "__main__":
    sys.exit(main())
