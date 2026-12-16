export type AsciiTopology =
  | 'comparison-grid'
  | 'flow-graph'
  | 'tree'
  | 'pipeline'
  | 'layered-card';

export type AsciiNodeAccent =
  | 'primary'
  | 'memory'
  | 'success'
  | 'warn'
  | 'danger'
  | 'neutral';

export interface AsciiNode {
  id: string;
  title: string;
  subtitle?: string;
  lines: string[];
  x: number;
  y: number;
  w: number;
  h: number;
  layer: number;
  accent: AsciiNodeAccent;
  stepOrder: number;
  group?: string;
}

export interface AsciiEdge {
  id: string;
  from: string;
  to: string;
  label?: string;
  direction: 'forward' | 'backward' | 'bidirectional';
  stepOrder: number;
}

export interface ParsedAsciiScene {
  topology: AsciiTopology;
  title: string;
  subtitle?: string;
  nodes: AsciiNode[];
  edges: AsciiEdge[];
  columns?: { title: string; items: string[]; accent: AsciiNodeAccent }[];
  totalSteps: number;
  rawLineCount: number;
  maxColWidth: number;
}

interface RawBox {
  id: string;
  rStart: number;
  rEnd: number;
  cStart: number;
  cEnd: number;
  style: string;
  colJuncs: number[];
}

const OPEN_TL = new Set(['┌', '╔', '╭']);
const MATCH_TR: Record<string, string> = { '┌': '┐', '╔': '╗', '╭': '╮' };
const MATCH_BL: Record<string, string> = { '┌': '└', '╔': '╚', '╭': '╰' };
const MATCH_BR: Record<string, string> = { '┌': '┘', '╔': '╝', '╭': '╯' };
const WALL_LEFT: Record<string, Set<string>> = {
  '┌': new Set(['│', '├', '└', '╞', '┼']),
  '╔': new Set(['║', '╠', '╚']),
  '╭': new Set(['│', '├', '╰']),
};
const WALL_RIGHT: Record<string, Set<string>> = {
  '┌': new Set(['│', '┤', '┘', '╡', '┼']),
  '╔': new Set(['║', '╣', '╝']),
  '╭': new Set(['│', '┤', '╯']),
};

const PURE_RULE_RE = /^[\s┌┐└┘├┤┬┴┼─│═║╔╗╚╝╠╣╦╩╬╭╮╰╯╞╡+\-]+$/;
const TREE_BRANCH_RE = /^[\s│║]*[├└]─+/;
const HORIZ_ARROW_RE = /(?:─+►|─+▶|─+→|=+>|->)/;

function cleanText(s: string): string {
  return s
    .replace(/[\uFE0F\u200D]/g, '')
    .replace(/\s+/g, ' ')
    .trim();
}

function stripEdgeBorders(s: string): string {
  let out = s.trim();
  while (out.length > 0 && '┌┐└┘├┤┬┴┼─│═║╔╗╚╝╠╣╦╩╬╭╮╰╯╞╡'.includes(out[0])) {
    out = out.slice(1).trimStart();
  }
  while (
    out.length > 0 &&
    '┌┐└┘├┤┬┴┼─│═║╔╗╚╝╠╣╦╩╬╭╮╰╯╞╡'.includes(out[out.length - 1])
  ) {
    out = out.slice(0, -1).trimEnd();
  }
  return out.replace(/\s+/g, ' ').trim();
}

function clamp(n: number, lo: number, hi: number): number {
  if (!Number.isFinite(n)) return lo;
  return Math.max(lo, Math.min(hi, n));
}

export function inferAccent(text: string): AsciiNodeAccent {
  const low = text.toLowerCase();
  if (
    /(❌|\[x\]|\[stop\]|\[no\]|💥|\bpanic!|\berr\b|\berror\b|thất bại|\blỗi\b|\bchặn\b|từ chối|vùng chết|đã xóa|mất điện|bay sạch|xâm nhập|exploit|attack|unsafe|deadlock|overflow|leak|drop\b|e0\d{3})/i.test(
      low,
    )
  ) {
    return 'danger';
  }
  if (
    /(⚠|\[!\]|🔒|\bwarn\b|cảnh báo|dirty|chờ|wait|pending|mutex|rwlock|refcell|borrow_mut|lock|guard|hitl|retry|timeout|hạn mức|phóng|tách|evict|pin_count)/i.test(
      low,
    )
  ) {
    return 'warn';
  }
  if (
    /(✅|\[ok\]|\bok\b|\bpass\b|tinh khiết|thuần hàm|thuần|\bpure\b|hợp lệ|an toàn|\bsafe\b|thành công|kiểm chứng|xác nhận|verified|release|fsync|commit|zero-copy|khép kín)/i.test(
      low,
    )
  ) {
    return 'success';
  }
  if (
    /(\bstack\b|\bheap\b|rodata|flash|sram|\bram\b|\bcache\b|buffer|bufwriter|page\b|slot|offset|\bptr\b|\blen\b|\bcap\b|vtable|fat pointer|0x[0-9a-f]+|byte|kiB|mib|tensor|stride|linear memory|handle slab)/i.test(
      low,
    )
  ) {
    return 'memory';
  }
  if (
    /(\bcore\b|kernel|engine|scheduler|orchestrator|router|worker|agent|trait|struct|enum|pipeline|bộ điều phối|tầng|trạm|cổng|máy trạng thái)/i.test(
      low,
    )
  ) {
    return 'primary';
  }
  return 'neutral';
}

function detectBoxes(lines: string[]): RawBox[] {
  const boxes: RawBox[] = [];
  const R = lines.length;
  for (let r = 0; r < R; r++) {
    const row = lines[r];
    for (let c = 0; c < row.length; c++) {
      const ch = row[c];
      if (!OPEN_TL.has(ch)) continue;
      if (c + 1 >= row.length || !'─═'.includes(row[c + 1])) continue;
      const tr = MATCH_TR[ch];
      const bl = MATCH_BL[ch];
      const br = MATCH_BR[ch];
      const wl = WALL_LEFT[ch];
      const wr = WALL_RIGHT[ch];

      let cEnd = -1;
      const juncs: number[] = [];
      let hasUpTee = false;
      for (let k = c + 1; k < row.length; k++) {
        const ck = row[k];
        if (ck === tr) {
          cEnd = k;
          break;
        }
        if (ck === '┬' || ck === '╦') juncs.push(k);
        if (ck === '┴' || ck === '╩') hasUpTee = true;
        if ('┌╔╭│║'.includes(ck)) break;
      }
      if (cEnd < 0 || cEnd - c < 3) continue;

      // Ignore downward connector brackets (▼ right after vertical pipe)
      let isConnector = false;
      let rEnd = -1;
      for (let rk = r + 1; rk < R; rk++) {
        const lrk = lines[rk];
        const lch = c < lrk.length ? lrk[c] : ' ';
        const rch = cEnd < lrk.length ? lrk[cEnd] : ' ';
        const rNear =
          wr.has(rch) ||
          (cEnd > 0 && wr.has(lrk[cEnd - 1] ?? '')) ||
          wr.has(lrk[cEnd + 1] ?? '');
        if (rk === r + 1 && (!wl.has(lch) || !rNear)) {
          isConnector = true;
          break;
        }
        if (
          lch === bl ||
          (ch === '┌' &&
            lch === '┴' &&
            c > 0 &&
            '─═'.includes(lrk[c - 1] ?? '') &&
            '─═'.includes(lrk[c + 1] ?? ''))
        ) {
          // Verify matching bottom-right corner near cEnd
          const hasRightCorner =
            rch === br ||
            (cEnd - 1 >= 0 && lrk[cEnd - 1] === br) ||
            (cEnd + 1 < lrk.length && lrk[cEnd + 1] === br);
          if (hasRightCorner) {
            rEnd = rk;
            break;
          }
        }
        if (!wl.has(lch)) {
          if (lch === '▼' || lch === '↓' || lch === 'v') isConnector = true;
          break;
        }
      }
      if (isConnector || rEnd < 0) continue;
      if (hasUpTee && rEnd <= r + 1) continue;
      if (rEnd - r < 2) continue;

      boxes.push({
        id: `box-${boxes.length + 1}`,
        rStart: r,
        rEnd,
        cStart: c,
        cEnd,
        style: ch,
        colJuncs: juncs,
      });
    }
  }
  return boxes;
}

function isBoxInside(inner: RawBox, outer: RawBox): boolean {
  return (
    inner.id !== outer.id &&
    inner.rStart > outer.rStart &&
    inner.rEnd < outer.rEnd &&
    inner.cStart > outer.cStart &&
    inner.cEnd < outer.cEnd
  );
}

function sliceCols(line: string, start: number, endExclusive: number): string {
  if (start >= line.length) return '';
  return line.slice(start, Math.min(line.length, endExclusive));
}

function extractTitledTop(topLine: string): string | undefined {
  const trimmed = stripEdgeBorders(topLine);
  if (!trimmed || PURE_RULE_RE.test(trimmed)) return undefined;
  return trimmed;
}

function extractGlobalBanner(lines: string[]): { title?: string; bodyStartRow: number } {
  if (lines.length === 0) return { bodyStartRow: 0 };
  const l0 = lines[0].trim();
  const l1 = lines[1]?.trim() ?? '';
  if (
    l0.length > 0 &&
    !/[┌┐└┘╔╗╚╝╭╮╰╯│║]/.test(l0) &&
    /^─{5,}$|^═{5,}$/.test(l1)
  ) {
    return { title: cleanText(l0), bodyStartRow: 2 };
  }
  if (
    l0.length > 0 &&
    !/[┌┐└┘├┤┬┴┼─│═║╔╗╚╝╠╣╦╩╬╭╮╰╯▶►▼▲◄]/.test(l0) &&
    lines.length > 2 &&
    (l0 === l0.toUpperCase() || l0.endsWith(':'))
  ) {
    const cleanTitle = cleanText(l0.replace(/:$/, ''));
    if (cleanTitle.length >= 4 && cleanTitle.length <= 100) {
      return { title: cleanTitle, bodyStartRow: 1 };
    }
  }
  return { bodyStartRow: 0 };
}

function unwrapOuterContainer(
  lines: string[],
  boxes: RawBox[],
): {
  title?: string;
  innerBoxes: RawBox[];
  innerLines: string[];
  outerBox?: RawBox;
} {
  if (boxes.length === 0) {
    return { innerBoxes: [], innerLines: lines };
  }
  const sorted = [...boxes].sort(
    (a, b) => (b.rEnd - b.rStart) * (b.cEnd - b.cStart) - (a.rEnd - a.rStart) * (a.cEnd - a.cStart),
  );
  const biggest = sorted[0];
  const children = boxes.filter((b) => isBoxInside(b, biggest));
  const coversMost =
    biggest.rStart <= 2 &&
    biggest.rEnd >= lines.length - 3 &&
    children.length >= 2;

  // Also check if biggest is a titled outer single wrapper with ├────┤ header
  let headerTitle = extractTitledTop(lines[biggest.rStart]);
  if (!headerTitle && biggest.rEnd - biggest.rStart >= 4) {
    // Check if row rStart+2 is a full horizontal rule ├────┤ (without ┼)
    for (let rk = biggest.rStart + 2; rk <= Math.min(biggest.rEnd - 2, biggest.rStart + 4); rk++) {
      const mid = sliceCols(lines[rk], biggest.cStart, biggest.cEnd + 1).trim();
      if (/^[├╠╞][─═]+[┤╣╡]$/.test(mid)) {
        const hdrLines = [];
        for (let rj = biggest.rStart + 1; rj < rk; rj++) {
          const txt = cleanText(sliceCols(lines[rj], biggest.cStart + 1, biggest.cEnd));
          if (txt) hdrLines.push(txt);
        }
        if (hdrLines.length > 0) headerTitle = hdrLines.join(' — ');
        break;
      }
    }
  }

  if (coversMost) {
    // Remove only biggest wrapper so children form the flow-graph
    const topMostChildren = children.filter(
      (b) => !children.some((other) => isBoxInside(b, other)),
    );
    return {
      title: headerTitle,
      innerBoxes: topMostChildren,
      innerLines: lines,
      outerBox: biggest,
    };
  }

  // Keep only top-level non-nested boxes for graph layout
  const topBoxes = boxes.filter((b) => !boxes.some((other) => isBoxInside(b, other)));
  return {
    title: headerTitle,
    innerBoxes: topBoxes,
    innerLines: lines,
    outerBox: topBoxes.length === 1 ? topBoxes[0] : undefined,
  };
}

function buildComparisonGrid(
  lines: string[],
  box: RawBox,
  fallbackTitle: string,
  maxColWidth: number,
): ParsedAsciiScene | null {
  // Look for consistent column divider columns from top row or first ├┬┬┤ rule
  let splitCols: number[] = [...box.colJuncs];
  let title = extractTitledTop(lines[box.rStart]) ?? '';
  let contentStartRow = box.rStart + 1;

  for (let rk = box.rStart + 1; rk < box.rEnd; rk++) {
    const seg = sliceCols(lines[rk], box.cStart, box.cEnd + 1);
    if (/^[├╠][─═┬╦┼╬]+[┤╣]$/.test(seg.trim())) {
      const juncs: number[] = [];
      for (let i = 1; i < seg.length - 1; i++) {
        if ('┬╦┼╬'.includes(seg[i])) juncs.push(box.cStart + i);
      }
      if (juncs.length >= 1 && juncs.length <= 4) {
        if (!title && rk > box.rStart + 1) {
          const hdrParts: string[] = [];
          for (let rj = box.rStart + 1; rj < rk; rj++) {
            const t = cleanText(sliceCols(lines[rj], box.cStart + 1, box.cEnd));
            if (t) hdrParts.push(t);
          }
          if (hdrParts.length > 0 && splitCols.length === 0) {
            title = hdrParts.join(' — ');
            contentStartRow = rk + 1;
          }
        }
        if (splitCols.length === 0) {
          splitCols = juncs;
        }
        break;
      }
    }
  }

  if (splitCols.length < 1 || splitCols.length > 4) return null;

  // Verify at least 40% of body rows actually have vertical column wall chars near splitCols
  const bodyTotal = box.rEnd - contentStartRow;
  if (bodyTotal < 1) return null;
  let alignedRows = 0;
  for (let r = contentStartRow; r < box.rEnd; r++) {
    const lr = lines[r];
    if (splitCols.every((c) => '│║┼╬├┤┬┴'.includes(lr[c] ?? ''))) {
      alignedRows++;
    }
  }
  if (alignedRows / bodyTotal < 0.4) return null;

  const colBounds: [number, number][] = [];
  let prev = box.cStart + 1;
  for (const jc of splitCols) {
    colBounds.push([prev, jc]);
    prev = jc + 1;
  }
  colBounds.push([prev, box.cEnd]);

  const numCols = colBounds.length;
  const colLines: string[][] = Array.from({ length: numCols }, () => []);
  let dividerRowFound = false;

  for (let r = contentStartRow; r < box.rEnd; r++) {
    const lr = lines[r];
    const rowSlice = sliceCols(lr, box.cStart, box.cEnd + 1).trim();
    if (/^[├╠][─═┬╦┴╩┼╬]+[┤╣]$/.test(rowSlice)) {
      // If horizontal ├────┤ closes the columns above a footer summary band, stop or record separator
      const hasVertical = splitCols.some((c) => '┼╬┬╦'.includes(lr[c] ?? ''));
      if (!hasVertical) {
        // Bottom full-width span inside table: push as neutral divider note or stop if empty below
        break;
      }
      dividerRowFound = true;
      continue;
    }
    const isAligned = splitCols.every((c) => '│║┼╬├┤'.includes(lr[c] ?? ''));
    if (!isAligned) continue;
    for (let ci = 0; ci < numCols; ci++) {
      const [s, e] = colBounds[ci];
      const cell = cleanText(stripEdgeBorders(sliceCols(lr, s, e)));
      if (cell) colLines[ci].push(cell);
    }
  }
  void dividerRowFound;

  const validCols = colLines
    .map((items, ci) => {
      const colTitle = items[0] ?? `Cột ${ci + 1}`;
      const bodyItems = items.length > 1 ? items.slice(1) : items;
      const joined = items.join(' ');
      return {
        title: colTitle,
        items: bodyItems,
        accent: inferAccent(joined),
      };
    })
    .filter((c) => c.title.length > 0);

  if (validCols.length < 2) return null;

  const colWidth = clamp(Math.floor(82 / validCols.length), 18, 42);
  const gap = (92 - colWidth * validCols.length) / (validCols.length + 1);

  const nodes: AsciiNode[] = validCols.map((col, idx) => {
    const x = clamp(4 + gap * (idx + 1) + colWidth * (idx + 0.5), 10, 90);
    return {
      id: `col-${idx + 1}`,
      title: col.title,
      lines: col.items.slice(0, 10),
      x,
      y: 50,
      w: colWidth,
      h: 70,
      layer: idx,
      accent: col.accent,
      stepOrder: idx,
    };
  });

  const edges: AsciiEdge[] = [];
  for (let i = 0; i < nodes.length - 1; i++) {
    edges.push({
      id: `grid-edge-${i + 1}`,
      from: nodes[i].id,
      to: nodes[i + 1].id,
      label: '↔',
      direction: 'bidirectional',
      stepOrder: i,
    });
  }

  return {
    topology: 'comparison-grid',
    title: title || fallbackTitle,
    nodes,
    edges,
    columns: validCols,
    totalSteps: Math.max(1, nodes.length),
    rawLineCount: lines.length,
    maxColWidth,
  };
}

function buildFlowGraph(
  lines: string[],
  boxes: RawBox[],
  title: string,
  maxColWidth: number,
  outerBox?: RawBox,
): ParsedAsciiScene {
  const minR = Math.min(...boxes.map((b) => b.rStart));
  const maxR = Math.max(...boxes.map((b) => b.rEnd));
  const minC = Math.min(...boxes.map((b) => b.cStart));
  const maxC = Math.max(...boxes.map((b) => b.cEnd));
  const spanR = Math.max(1, maxR - minR);
  const spanC = Math.max(1, maxC - minC);

  // Assign layers by grouping boxes with similar center row
  const sorted = [...boxes].sort((a, b) => a.rStart - b.rStart || a.cStart - b.cStart);
  const layerCenters: number[] = [];
  const boxLayerMap = new Map<string, number>();

  for (const bx of sorted) {
    const cy = (bx.rStart + bx.rEnd) / 2;
    let foundLayer = layerCenters.findIndex((lc) => Math.abs(lc - cy) <= 2.2);
    if (foundLayer < 0) {
      foundLayer = layerCenters.length;
      layerCenters.push(cy);
    }
    boxLayerMap.set(bx.id, foundLayer);
  }

  // Re-sort layers top to bottom
  const orderOfLayers = layerCenters
    .map((cy, idx) => ({ cy, idx }))
    .sort((a, b) => a.cy - b.cy)
    .map((o) => o.idx);
  const layerRenumber = new Map<number, number>();
  orderOfLayers.forEach((oldIdx, newIdx) => layerRenumber.set(oldIdx, newIdx));

  // First extract node contents & raw normalized positions
  const nodes: AsciiNode[] = sorted.map((bx, idx) => {
    const rawLines: string[] = [];
    const titled = extractTitledTop(lines[bx.rStart]);
    if (titled) rawLines.push(titled);

    for (let r = bx.rStart + 1; r < bx.rEnd; r++) {
      const seg = sliceCols(lines[r], bx.cStart + 1, bx.cEnd);
      if (/^[\s─═┼┬┴╦╩]*$/.test(seg)) continue;
      // Split internal │ only if multiple clear cells cleanly
      const cleaned = cleanText(stripEdgeBorders(seg));
      if (cleaned) rawLines.push(cleaned);
    }

    const nodeTitle = rawLines[0] ?? `Khối ${idx + 1}`;
    const restLines = rawLines.slice(1, 8);
    const parentheticalSub =
      restLines.length > 0 && /^\(.*\)$/.test(restLines[0]) ? restLines[0] : undefined;
    const detailLines = parentheticalSub ? restLines.slice(1) : restLines;

    // Also include any inline annotation immediately to the right of rightmost box (outside outer wall if none)
    const xcRaw = ((bx.cStart + bx.cEnd) / 2 - minC) / spanC;
    const ycRaw = ((bx.rStart + bx.rEnd) / 2 - minR) / spanR;
    const wNorm = clamp(((bx.cEnd - bx.cStart + 1) / Math.max(spanC, 30)) * 78, 18, 44);
    const hNorm = clamp(((bx.rEnd - bx.rStart + 1) / Math.max(spanR, 8)) * 68, 14, 30);

    const layer = layerRenumber.get(boxLayerMap.get(bx.id) ?? 0) ?? 0;

    return {
      id: bx.id,
      title: nodeTitle,
      subtitle: parentheticalSub,
      lines: detailLines,
      x: clamp(12 + xcRaw * 76, 12, 88),
      y: clamp(14 + ycRaw * 72, 14, 86),
      w: wNorm,
      h: hNorm,
      layer,
      accent: inferAccent([nodeTitle, ...restLines].join(' ')),
      stepOrder: layer,
    };
  });

  // Ensure nodes within same layer spread evenly without overlapping X
  const byLayer = new Map<number, AsciiNode[]>();
  for (const n of nodes) {
    const arr = byLayer.get(n.layer) ?? [];
    arr.push(n);
    byLayer.set(n.layer, arr);
  }
  const layerCount = Math.max(1, byLayer.size);
  const sortedLayerKeys = [...byLayer.keys()].sort((a, b) => a - b);

  sortedLayerKeys.forEach((layerKey, li) => {
    const group = byLayer.get(layerKey)!;
    group.sort((a, b) => a.x - b.x);
    const yPos = layerCount === 1 ? 50 : clamp(14 + (li / (layerCount - 1)) * 72, 14, 86);
    if (group.length >= 2) {
      const slotW = 84 / group.length;
      group.forEach((n, gi) => {
        n.w = clamp(slotW - 4, 17, 42);
        n.x = clamp(8 + slotW * (gi + 0.5), 11, 89);
        n.y = yPos;
      });
    } else if (group.length === 1) {
      group[0].y = yPos;
      group[0].w = clamp(Math.max(group[0].w, 28), 22, 56);
    }
  });

  // Detect directional edges from gaps between boxes
  const edges: AsciiEdge[] = [];
  const edgeKeys = new Set<string>();
  const addEdge = (
    from: string,
    to: string,
    direction: AsciiEdge['direction'],
    label: string | undefined,
    stepOrder: number,
  ) => {
    if (from === to) return;
    const key = `${from}->${to}`;
    const rev = `${to}->${from}`;
    if (edgeKeys.has(key)) return;
    if (edgeKeys.has(rev)) {
      const existing = edges.find((e) => e.from === to && e.to === from);
      if (existing) existing.direction = 'bidirectional';
      return;
    }
    edgeKeys.add(key);
    edges.push({
      id: `edge-${edges.length + 1}`,
      from,
      to,
      label: label && label.length <= 28 ? label : undefined,
      direction,
      stepOrder,
    });
  };

  for (let i = 0; i < sorted.length; i++) {
    for (let j = i + 1; j < sorted.length; j++) {
      const a = sorted[i];
      const b = sorted[j];
      const na = nodes[i];
      const nb = nodes[j];

      // 1) Horizontal connection if row spans overlap
      const rOverlapStart = Math.max(a.rStart, b.rStart);
      const rOverlapEnd = Math.min(a.rEnd, b.rEnd);
      if (rOverlapEnd >= rOverlapStart) {
        const [left, right, nLeft, nRight] =
          a.cEnd < b.cStart ? [a, b, na, nb] : b.cEnd < a.cStart ? [b, a, nb, na] : [null, null, null, null];
        if (left && right && nLeft && nRight && right.cStart - left.cEnd <= 32) {
          let fwd = false;
          let bwd = false;
          const labels: string[] = [];
          for (let r = rOverlapStart; r <= rOverlapEnd; r++) {
            const gap = sliceCols(lines[r], left.cEnd, right.cStart + 1);
            if (/[►▶→]|--+►|==+>/.test(gap)) fwd = true;
            if (/[◄◀←]|◄--+/.test(gap)) bwd = true;
            const txt = cleanText(
              gap.replace(/[┌┐└┘├┤┬┴┼─│═║►▶→◄◀←\s]+/g, ' '),
            );
            if (txt && txt.length >= 2 && txt.length <= 24 && !/[│┌┐]/.test(txt)) {
              labels.push(txt);
            }
          }
          if (fwd || bwd) {
            const label = labels[0];
            if (fwd && bwd) {
              addEdge(nLeft.id, nRight.id, 'bidirectional', label, Math.min(nLeft.stepOrder, nRight.stepOrder));
            } else if (fwd) {
              addEdge(nLeft.id, nRight.id, 'forward', label, nLeft.stepOrder);
            } else {
              addEdge(nRight.id, nLeft.id, 'forward', label, nRight.stepOrder);
            }
          }
        }
      }

      // 2) Vertical connection if column spans overlap and b is below a
      const [upper, lower, nUp, nLo] = a.rEnd < b.rStart ? [a, b, na, nb] : b.rEnd < a.rStart ? [b, a, nb, na] : [null, null, null, null];
      if (upper && lower && nUp && nLo) {
        const cOvStart = Math.max(upper.cStart, lower.cStart);
        const cOvEnd = Math.min(upper.cEnd, lower.cEnd);
        if (cOvEnd >= cOvStart - 4 && lower.rStart - upper.rEnd <= 8) {
          let down = false;
          let up = false;
          let hasPipe = false;
          const labels: string[] = [];
          for (let r = upper.rEnd; r <= lower.rStart; r++) {
            const span = sliceCols(lines[r], Math.max(0, cOvStart - 2), cOvEnd + 3);
            if (/[▼↓]/.test(span)) down = true;
            if (/[▲↑]/.test(span)) up = true;
            if (/[│┬┴┼└┘┌┐]/.test(span)) hasPipe = true;
            const txt = cleanText(span.replace(/[┌┐└┘├┤┬┴┼─│═║▼▲↓↑►◄\s]+/g, ' '));
            if (txt && txt.length >= 2 && txt.length <= 26) labels.push(txt);
          }
          if (down || up || (hasPipe && lower.rStart - upper.rEnd <= 3)) {
            if (down && up) {
              addEdge(nUp.id, nLo.id, 'bidirectional', labels[0], nUp.stepOrder);
            } else if (up && !down) {
              addEdge(nLo.id, nUp.id, 'forward', labels[0], nLo.stepOrder);
            } else {
              addEdge(nUp.id, nLo.id, 'forward', labels[0], nUp.stepOrder);
            }
          }
        }
      }
    }
  }

  // Fallback edges when multi-box graph uses long bent routing not directly adjacent
  if (edges.length === 0 && nodes.length >= 2) {
    if (sortedLayerKeys.length >= 2) {
      for (let li = 0; li < sortedLayerKeys.length - 1; li++) {
        const curGroup = byLayer.get(sortedLayerKeys[li])!;
        const nxtGroup = byLayer.get(sortedLayerKeys[li + 1])!;
        for (const u of curGroup) {
          // Connect to nearest horizontal box in next layer
          const nearest = [...nxtGroup].sort(
            (a, b) => Math.abs(a.x - u.x) - Math.abs(b.x - u.x),
          )[0];
          if (nearest) addEdge(u.id, nearest.id, 'forward', undefined, u.stepOrder);
        }
      }
    } else {
      for (let i = 0; i < nodes.length - 1; i++) {
        addEdge(nodes[i].id, nodes[i + 1].id, 'forward', undefined, i);
      }
    }
  }

  // Assign fine-grained stepOrder across reading order when single layer has sequential flow
  let totalSteps = 1;
  if (sortedLayerKeys.length === 1 && nodes.length > 1) {
    nodes.forEach((n, idx) => {
      n.stepOrder = idx;
    });
    edges.forEach((e, idx) => {
      const src = nodes.find((n) => n.id === e.from);
      e.stepOrder = src ? src.stepOrder : idx;
    });
    totalSteps = nodes.length;
  } else {
    totalSteps = Math.max(
      1,
      ...nodes.map((n) => n.stepOrder + 1),
      ...edges.map((e) => e.stepOrder + 1),
    );
  }

  // Detect optional outer frame title if not already supplied
  let finalTitle = title;
  if (!finalTitle && outerBox) {
    finalTitle = extractTitledTop(lines[outerBox.rStart]) ?? '';
  }
  if (!finalTitle) {
    finalTitle =
      nodes.length >= 2
        ? `${nodes[0].title} → ${nodes[nodes.length - 1].title}`
        : nodes[0].title;
  }

  return {
    topology: 'flow-graph',
    title: cleanText(finalTitle),
    nodes,
    edges,
    totalSteps,
    rawLineCount: lines.length,
    maxColWidth,
  };
}

function buildTreeScene(
  lines: string[],
  title: string,
  maxColWidth: number,
): ParsedAsciiScene {
  const treeItems: { depth: number; label: string; rawIdx: number }[] = [];
  let rootLabel = '';

  for (let i = 0; i < lines.length; i++) {
    const line = lines[i];
    if (PURE_RULE_RE.test(line)) continue;
    const cleanedLine = stripEdgeBorders(line);
    if (!cleanedLine) continue;

    const m = line.match(/^([\s│║]*?)([├└]─+)\s*(.+)$/);
    if (m) {
      const prefix = m[1];
      const depth = Math.max(1, Math.round(prefix.length / 3) + 1);
      const label = cleanText(stripEdgeBorders(m[3]));
      if (label) {
        treeItems.push({ depth, label, rawIdx: i });
      }
    } else if (treeItems.length === 0 && !rootLabel) {
      rootLabel = cleanText(cleanedLine);
    }
  }

  if (treeItems.length === 0) {
    return buildLayeredCard(lines, [], title, maxColWidth);
  }

  // Normalize depths cleanly
  const minDepth = Math.min(...treeItems.map((t) => t.depth));
  const rawEntries: {
    id: string;
    label: string;
    depth: number;
    parentIdx: number;
  }[] = [];

  if (rootLabel && rootLabel !== title) {
    rawEntries.push({ id: 'tree-0', label: rootLabel, depth: 0, parentIdx: -1 });
  } else {
    rawEntries.push({
      id: 'tree-0',
      label: title || 'Cấu trúc gốc',
      depth: 0,
      parentIdx: -1,
    });
  }

  const lastAtDepth = new Map<number, number>();
  lastAtDepth.set(0, 0);

  for (const item of treeItems) {
    const d = clamp(item.depth - minDepth + 1, 1, 5);
    let pIdx = 0;
    for (let tryD = d - 1; tryD >= 0; tryD--) {
      if (lastAtDepth.has(tryD)) {
        pIdx = lastAtDepth.get(tryD)!;
        break;
      }
    }
    const idx = rawEntries.length;
    rawEntries.push({
      id: `tree-${idx}`,
      label: item.label,
      depth: d,
      parentIdx: pIdx,
    });
    lastAtDepth.set(d, idx);
    if (rawEntries.length >= 16) break;
  }

  const maxDepth = Math.max(1, ...rawEntries.map((e) => e.depth));
  const nodesByDepth = new Map<number, number[]>();
  rawEntries.forEach((e, idx) => {
    const arr = nodesByDepth.get(e.depth) ?? [];
    arr.push(idx);
    nodesByDepth.set(e.depth, arr);
  });

  const nodes: AsciiNode[] = rawEntries.map((entry, idx) => {
    const colonSplit = entry.label.split(/\s+[:—–-]\s+/);
    const head = colonSplit[0].trim();
    const detail = colonSplit.length > 1 ? colonSplit.slice(1).join(' — ').trim() : undefined;
    const siblings = nodesByDepth.get(entry.depth) ?? [idx];
    const sibPos = siblings.indexOf(idx);

    const x = clamp(14 + (entry.depth / Math.max(1, maxDepth)) * 70, 12, 86);
    const y =
      siblings.length === 1
        ? 50
        : clamp(12 + (sibPos / (siblings.length - 1)) * 76, 10, 90);

    return {
      id: entry.id,
      title: head,
      lines: detail ? [detail] : [],
      x,
      y,
      w: clamp(Math.floor(72 / (maxDepth + 1)), 20, 46),
      h: clamp(Math.floor(76 / Math.max(2, rawEntries.length)), 10, 22),
      layer: entry.depth,
      accent: inferAccent(entry.label),
      stepOrder: entry.depth,
    };
  });

  const edges: AsciiEdge[] = [];
  rawEntries.forEach((entry, idx) => {
    if (entry.parentIdx >= 0 && entry.parentIdx < nodes.length) {
      edges.push({
        id: `tree-edge-${idx}`,
        from: nodes[entry.parentIdx].id,
        to: entry.id,
        direction: 'forward',
        stepOrder: Math.max(0, entry.depth - 1),
      });
    }
  });

  const totalSteps = Math.max(1, maxDepth + 1);
  return {
    topology: 'tree',
    title: title || rawEntries[0].label,
    nodes,
    edges,
    totalSteps,
    rawLineCount: lines.length,
    maxColWidth,
  };
}

function buildPipelineScene(
  lines: string[],
  title: string,
  maxColWidth: number,
): ParsedAsciiScene | null {
  const stages: { label: string; detail?: string; edgeLabel?: string }[] = [];

  // 1) Check horizontal multi-stage pipeline line `[A] ──► [B] ──► [C]`
  for (const line of lines) {
    if (!HORIZ_ARROW_RE.test(line)) continue;
    const cleaned = stripEdgeBorders(line);
    const parts = cleaned
      .split(/\s*(?:─+►|─+▶|─+→|=+>|->)\s*/)
      .map((p) => cleanText(p))
      .filter((p) => p.length > 0 && !PURE_RULE_RE.test(p));
    if (parts.length >= 2) {
      for (const p of parts) {
        const cleanStage = p.replace(/^\[|\]$/g, '').trim();
        if (cleanStage) stages.push({ label: cleanStage });
      }
      break;
    }
  }

  // 2) Fallback: vertical pipeline split by downward arrow lines `▼` / `↓` / `|`
  if (stages.length < 2) {
    let curBlock: string[] = [];
    let pendingEdgeLabel: string | undefined;
    for (const line of lines) {
      const stripped = stripEdgeBorders(line);
      if (/^[\s│║▼↓]+(.*)$/.test(line) && /[▼↓]/.test(line)) {
        if (curBlock.length > 0) {
          stages.push({
            label: curBlock[0],
            detail: curBlock.slice(1, 4).join(' · ') || undefined,
            edgeLabel: pendingEdgeLabel,
          });
          curBlock = [];
          pendingEdgeLabel = undefined;
        }
        const lbl = cleanText(stripped.replace(/[│║▼↓┌┐└┘─\s]+/g, ' '));
        if (lbl.length >= 2 && lbl.length <= 28) pendingEdgeLabel = lbl;
      } else if (stripped && !PURE_RULE_RE.test(stripped)) {
        curBlock.push(cleanText(stripped));
      }
    }
    if (curBlock.length > 0) {
      stages.push({
        label: curBlock[0],
        detail: curBlock.slice(1, 4).join(' · ') || undefined,
        edgeLabel: pendingEdgeLabel,
      });
    }
  }

  if (stages.length < 2) return null;

  const capped = stages.slice(0, 10);
  const colsPerRow = Math.min(capped.length, 4);
  const rowCount = Math.ceil(capped.length / colsPerRow);

  const nodes: AsciiNode[] = capped.map((st, idx) => {
    const r = Math.floor(idx / colsPerRow);
    const c = idx % colsPerRow;
    const x =
      colsPerRow === 1
        ? 50
        : clamp(14 + (c / (colsPerRow - 1)) * 72, 12, 88);
    const y = rowCount === 1 ? 50 : clamp(22 + (r / (rowCount - 1)) * 56, 18, 82);
    return {
      id: `stage-${idx + 1}`,
      title: st.label,
      lines: st.detail ? [st.detail] : [],
      x,
      y,
      w: clamp(Math.floor(78 / colsPerRow), 18, 42),
      h: clamp(Math.floor(64 / rowCount), 18, 36),
      layer: idx,
      accent: inferAccent(`${st.label} ${st.detail ?? ''}`),
      stepOrder: idx,
    };
  });

  const edges: AsciiEdge[] = [];
  for (let i = 0; i < nodes.length - 1; i++) {
    edges.push({
      id: `pipe-edge-${i + 1}`,
      from: nodes[i].id,
      to: nodes[i + 1].id,
      label: capped[i + 1]?.edgeLabel,
      direction: 'forward',
      stepOrder: i,
    });
  }

  return {
    topology: 'pipeline',
    title: title || `${nodes[0].title} → ${nodes[nodes.length - 1].title}`,
    nodes,
    edges,
    totalSteps: Math.max(1, nodes.length),
    rawLineCount: lines.length,
    maxColWidth,
  };
}

function buildLayeredCard(
  lines: string[],
  boxes: RawBox[],
  title: string,
  maxColWidth: number,
): ParsedAsciiScene {
  const outer = boxes[0];
  const innerStart = outer ? outer.rStart + 1 : 0;
  const innerEnd = outer ? outer.rEnd : lines.length;
  const cLo = outer ? outer.cStart + 1 : 0;
  const cHi = outer ? outer.cEnd : maxColWidth;

  const groups: string[][] = [];
  let current: string[] = [];

  for (let r = innerStart; r < innerEnd; r++) {
    const raw = outer ? sliceCols(lines[r], cLo, cHi) : lines[r];
    const trimmed = raw.trim();
    const fullRow = lines[r].trim();

    if (
      /^[├╠╞][─═┬╦┴╩┼╬ -]+[┤╣╡]$/.test(fullRow) ||
      /^[\s─═-]+$/.test(trimmed)
    ) {
      if (current.length > 0) {
        groups.push(current);
        current = [];
      }
      continue;
    }

    const clean = cleanText(stripEdgeBorders(raw));
    if (!clean) {
      if (current.length >= 2) {
        groups.push(current);
        current = [];
      }
      continue;
    }

    // Start new layer on `[SECTION]` or numbered header if current already has lines
    if (/^(\[\d+[^\]]*\]|\[[A-Z0-9_.\s-]{2,}\])/.test(clean) && current.length > 0) {
      groups.push(current);
      current = [clean];
    } else {
      current.push(clean);
    }
  }
  if (current.length > 0) groups.push(current);

  // If first group matches extracted title or single banner line above divider, drop duplicate
  let layerGroups = groups;
  let cardTitle = title;
  if (!cardTitle && outer) {
    cardTitle = extractTitledTop(lines[outer.rStart]) ?? '';
  }
  if (layerGroups.length >= 2 && layerGroups[0].length === 1 && !cardTitle) {
    cardTitle = layerGroups[0][0];
    layerGroups = layerGroups.slice(1);
  } else if (
    layerGroups.length >= 2 &&
    layerGroups[0].length === 1 &&
    cleanText(layerGroups[0][0]) === cleanText(cardTitle)
  ) {
    layerGroups = layerGroups.slice(1);
  }

  if (layerGroups.length === 0) {
    const fallbackLines = lines.map((l) => cleanText(stripEdgeBorders(l))).filter(Boolean);
    layerGroups = [fallbackLines.length > 0 ? fallbackLines : [cardTitle || 'Sơ đồ kiến trúc']];
  }

  // Cap layers at 8 by merging tail lines cleanly if long
  if (layerGroups.length > 8) {
    const merged = layerGroups.slice(0, 7);
    merged.push(layerGroups.slice(7).flat().slice(0, 8));
    layerGroups = merged;
  }

  const nodes: AsciiNode[] = layerGroups.map((grp, idx) => {
    const head = grp[0] ?? `Tầng ${idx + 1}`;
    const rest = grp.slice(1, 9);
    const y =
      layerGroups.length === 1
        ? 50
        : clamp(14 + (idx / (layerGroups.length - 1)) * 72, 12, 88);
    return {
      id: `layer-${idx + 1}`,
      title: head,
      lines: rest,
      x: 50,
      y,
      w: 78,
      h: clamp(Math.floor(72 / layerGroups.length), 14, 48),
      layer: idx,
      accent: inferAccent(grp.join(' ')),
      stepOrder: idx,
    };
  });

  const edges: AsciiEdge[] = [];
  for (let i = 0; i < nodes.length - 1; i++) {
    edges.push({
      id: `layer-edge-${i + 1}`,
      from: nodes[i].id,
      to: nodes[i + 1].id,
      direction: 'forward',
      stepOrder: i,
    });
  }

  return {
    topology: 'layered-card',
    title: cardTitle || nodes[0].title,
    nodes,
    edges,
    totalSteps: Math.max(1, nodes.length),
    rawLineCount: lines.length,
    maxColWidth,
  };
}

export function parseAsciiDiagram(rawCode: string): ParsedAsciiScene {
  const rawLines = rawCode.replace(/\r\n/g, '\n').replace(/\t/g, '    ').split('\n');
  const trimmedLines = rawLines.map((l) => l.replace(/\s+$/, ''));
  let start = 0;
  while (start < trimmedLines.length && trimmedLines[start].trim() === '') start++;
  let end = trimmedLines.length - 1;
  while (end >= start && trimmedLines[end].trim() === '') end--;

  const lines = start <= end ? trimmedLines.slice(start, end + 1) : [];
  const maxColWidth = Math.max(1, ...lines.map((l) => l.length));

  if (lines.length === 0) {
    return {
      topology: 'layered-card',
      title: 'Sơ đồ hệ thống',
      nodes: [
        {
          id: 'layer-1',
          title: 'Sơ đồ hệ thống',
          lines: [],
          x: 50,
          y: 50,
          w: 72,
          h: 40,
          layer: 0,
          accent: 'neutral',
          stepOrder: 0,
        },
      ],
      edges: [],
      totalSteps: 1,
      rawLineCount: 1,
      maxColWidth: 1,
    };
  }

  const banner = extractGlobalBanner(lines);
  const effectiveLines = lines.slice(banner.bodyStartRow);
  const workLines = effectiveLines.length > 0 ? effectiveLines : lines;

  const boxes = detectBoxes(workLines);
  const unwrapped = unwrapOuterContainer(workLines, boxes);
  const sceneTitle = unwrapped.title || banner.title || '';

  // 1) Comparison grid check: single top-level box with column junctions ┬/┼/┴
  if (unwrapped.innerBoxes.length === 1 && unwrapped.innerLines.length > 0) {
    const grid = buildComparisonGrid(
      workLines,
      unwrapped.innerBoxes[0],
      sceneTitle || 'Đối chiếu cấu trúc',
      maxColWidth,
    );
    if (grid) return grid;
  }

  // 2) Flow graph check: >= 2 top-level or unwrapped inner boxes
  if (unwrapped.innerBoxes.length >= 2) {
    return buildFlowGraph(
      unwrapped.innerLines,
      unwrapped.innerBoxes,
      sceneTitle,
      maxColWidth,
      unwrapped.outerBox,
    );
  }

  // 3) Tree hierarchy check: count tree branch lines
  const treeCount = workLines.filter((l) => TREE_BRANCH_RE.test(l)).length;
  if (treeCount >= 2) {
    return buildTreeScene(workLines, sceneTitle, maxColWidth);
  }

  // 4) Boxless or arrow-driven pipeline check
  const pipeArrows = workLines.filter(
    (l) => HORIZ_ARROW_RE.test(l) || /^[\s│║]*[▼↓]/.test(l),
  ).length;
  if (unwrapped.innerBoxes.length === 0 && pipeArrows >= 1) {
    const pipe = buildPipelineScene(workLines, sceneTitle, maxColWidth);
    if (pipe) return pipe;
  }

  // 5) Fallback layered architectural card / stack
  return buildLayeredCard(workLines, unwrapped.innerBoxes, sceneTitle, maxColWidth);
}
