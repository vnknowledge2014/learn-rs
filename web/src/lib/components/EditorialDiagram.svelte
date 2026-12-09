<script lang="ts">
  import type { DiagramEdgeSpec, DiagramNodeSpec, DiagramSpec } from '../ai/types';
  import { appStore } from '../state/store.svelte';

  interface Props {
    spec: DiagramSpec;
  }

  let { spec }: Props = $props();

  let svgEl = $state<SVGSVGElement | null>(null);
  let lightboxSvgEl = $state<SVGSVGElement | null>(null);
  let dialogEl = $state<HTMLDialogElement | null>(null);
  let zoomPct = $state<number>(100);
  let isLightboxOpen = $state<boolean>(false);

  const MAX_NODES = 9;
  const MAX_FOCAL = 2;

  interface PositionedNode {
    node: DiagramNodeSpec;
    effectiveRole: NonNullable<DiagramNodeSpec['role']>;
    x: number;
    y: number;
    w: number;
    h: number;
    layer: number;
    row: number;
    labelLines: string[];
    subLines: string[];
  }

  interface RoutedEdge {
    edge: DiagramEdgeSpec;
    pathD: string;
    labelText: string;
    labelW: number;
    labelH: number;
    labelX: number;
    labelY: number;
    endPoint: { x: number; y: number };
    endAngle: number;
  }

  interface RectBox {
    x1: number;
    y1: number;
    x2: number;
    y2: number;
  }

  function rectsOverlap(a: RectBox, b: RectBox, pad = 4): boolean {
    return !(
      a.x2 + pad <= b.x1 ||
      b.x2 + pad <= a.x1 ||
      a.y2 + pad <= b.y1 ||
      b.y2 + pad <= a.y1
    );
  }

  function wrapLines(text: string | undefined, maxChars: number, maxLines: number): string[] {
    if (!text) return [];
    const clean = text.trim().replace(/\s+/g, ' ');
    if (!clean) return [];
    const words = clean.split(' ');
    const lines: string[] = [];
    let current = '';

    for (const word of words) {
      const candidate = current ? `${current} ${word}` : word;
      if (candidate.length <= maxChars) {
        current = candidate;
      } else {
        if (current) lines.push(current);
        current = word.length > maxChars ? `${word.slice(0, maxChars - 1)}…` : word;
        if (lines.length >= maxLines - 1) break;
      }
    }
    if (current && lines.length < maxLines) lines.push(current);
    if (lines.length === maxLines && words.join(' ').length > lines.join(' ').length + 2) {
      const last = lines[maxLines - 1];
      if (!last.endsWith('…')) {
        lines[maxLines - 1] = `${last.slice(0, Math.max(4, maxChars - 1))}…`;
      }
    }
    return lines;
  }

  function buildRoundedOrthoPath(points: Array<{ x: number; y: number }>, radius = 8): string {
    if (points.length === 0) return '';
    if (points.length === 1) return `M ${points[0].x} ${points[0].y}`;

    const pts: Array<{ x: number; y: number }> = [points[0]];
    for (let i = 1; i < points.length; i++) {
      const prev = pts[pts.length - 1];
      if (Math.hypot(points[i].x - prev.x, points[i].y - prev.y) > 0.5) {
        pts.push(points[i]);
      }
    }
    if (pts.length < 2) return '';
    if (pts.length === 2) {
      return `M ${pts[0].x.toFixed(1)} ${pts[0].y.toFixed(1)} L ${pts[1].x.toFixed(1)} ${pts[1].y.toFixed(1)}`;
    }

    let d = `M ${pts[0].x.toFixed(1)} ${pts[0].y.toFixed(1)}`;
    for (let i = 1; i < pts.length - 1; i++) {
      const p0 = pts[i - 1];
      const p1 = pts[i];
      const p2 = pts[i + 1];
      const v1x = p1.x - p0.x;
      const v1y = p1.y - p0.y;
      const len1 = Math.hypot(v1x, v1y);
      const v2x = p2.x - p1.x;
      const v2y = p2.y - p1.y;
      const len2 = Math.hypot(v2x, v2y);

      if (len1 < 1 || len2 < 1) {
        d += ` L ${p1.x.toFixed(1)} ${p1.y.toFixed(1)}`;
        continue;
      }

      const r = Math.min(radius, len1 * 0.45, len2 * 0.45);
      const bx = p1.x - (v1x / len1) * r;
      const by = p1.y - (v1y / len1) * r;
      const ax = p1.x + (v2x / len2) * r;
      const ay = p1.y + (v2y / len2) * r;
      d += ` L ${bx.toFixed(1)} ${by.toFixed(1)} Q ${p1.x.toFixed(1)} ${p1.y.toFixed(1)} ${ax.toFixed(1)} ${ay.toFixed(1)}`;
    }
    const last = pts[pts.length - 1];
    d += ` L ${last.x.toFixed(1)} ${last.y.toFixed(1)}`;
    return d;
  }

  function assignTopologicalLayers(
    nodes: DiagramNodeSpec[],
    edges: DiagramEdgeSpec[],
  ): Map<string, number> {
    const ids = new Set(nodes.map((n) => n.id));
    const inDeg = new Map<string, number>();
    const adj = new Map<string, string[]>();

    for (const n of nodes) {
      inDeg.set(n.id, 0);
      adj.set(n.id, []);
    }
    for (const e of edges) {
      if (!ids.has(e.from) || !ids.has(e.to) || e.from === e.to) continue;
      adj.get(e.from)!.push(e.to);
      inDeg.set(e.to, (inDeg.get(e.to) ?? 0) + 1);
    }

    const layerOf = new Map<string, number>();
    const queue: string[] = [];
    for (const n of nodes) {
      if ((inDeg.get(n.id) ?? 0) === 0) {
        layerOf.set(n.id, 0);
        queue.push(n.id);
      }
    }
    if (queue.length === 0 && nodes.length > 0) {
      layerOf.set(nodes[0].id, 0);
      queue.push(nodes[0].id);
    }

    const visitedCount = new Map<string, number>();
    let idx = 0;
    while (idx < queue.length) {
      const cur = queue[idx++];
      const curLayer = layerOf.get(cur) ?? 0;
      for (const next of adj.get(cur) ?? []) {
        const visits = (visitedCount.get(next) ?? 0) + 1;
        if (visits > nodes.length) continue;
        visitedCount.set(next, visits);
        const proposed = curLayer + 1;
        if ((layerOf.get(next) ?? -1) < proposed) {
          layerOf.set(next, proposed);
          queue.push(next);
        }
      }
    }
    for (const n of nodes) {
      if (!layerOf.has(n.id)) layerOf.set(n.id, 0);
    }
    return layerOf;
  }

  const layout = $derived.by(() => {
    const rawNodes = (spec.nodes ?? []).slice(0, MAX_NODES);
    const nodeIds = new Set(rawNodes.map((n) => n.id));
    const rawEdges = (spec.edges ?? []).filter((e) => nodeIds.has(e.from) && nodeIds.has(e.to));

    let focalUsed = 0;
    const effectiveRoles = new Map<string, NonNullable<DiagramNodeSpec['role']>>();
    for (const n of rawNodes) {
      const rawRole = n.role ?? 'default';
      if (rawRole === 'focal') {
        if (focalUsed < MAX_FOCAL) {
          focalUsed++;
          effectiveRoles.set(n.id, 'focal');
        } else {
          effectiveRoles.set(n.id, 'default');
        }
      } else {
        effectiveRoles.set(n.id, rawRole);
      }
    }

    const padX = 48;
    const topReserve = 42;
    const maxEdgeLabelLen = rawEdges.reduce(
      (max, e) => Math.max(max, e.label ? Math.min(26, e.label.trim().length) : 0),
      0,
    );
    const hasEdgeLabels = maxEdgeLabelLen > 0;
    const gapX = hasEdgeLabels
      ? Math.max(96, Math.min(176, Math.ceil(maxEdgeLabelLen * 6.8 + 38)))
      : 72;
    const gapY = hasEdgeLabels ? 64 : 48;

    if (rawNodes.length === 0) {
      return {
        nodes: [] as PositionedNode[],
        edges: [] as RoutedEdge[],
        calloutLines: [] as string[],
        calloutH: 0,
        width: 560,
        height: 220,
        shiftY: 0,
      };
    }

    const isStack = spec.visualType === 'layer-stack';
    const isSequence = spec.visualType === 'steps' || spec.visualType === 'timeline';

    const nodeMeta = new Map<
      string,
      { labelLines: string[]; subLines: string[]; w: number; h: number }
    >();

    for (const n of rawNodes) {
      const labelChars = isStack ? 46 : 24;
      const subChars = isStack ? 54 : 26;
      const labelLines = wrapLines(n.label, labelChars, 2);
      const subLines = wrapLines(n.sublabel, subChars, 2);
      const maxLen = Math.max(
        ...labelLines.map((l) => l.length),
        ...subLines.map((l) => l.length),
        10,
      );
      const tagExtraW = n.tag ? Math.min(120, n.tag.slice(0, 14).length * 6.5 + (isSequence ? 54 : 30)) : 0;
      const baseW = isStack
        ? Math.max(380, Math.min(580, maxLen * 8.1 + 64))
        : Math.max(180, tagExtraW, Math.min(256, maxLen * 8.1 + 42));
      const w = Math.ceil(baseW / 4) * 4;
      const hasHeaderRow = Boolean(n.tag) || isSequence;
      const headerH = hasHeaderRow ? 22 : 0;
      const textH = labelLines.length * 18 + (subLines.length > 0 ? 8 + subLines.length * 15 : 0);
      const h = Math.ceil((28 + headerH + textH) / 4) * 4;
      nodeMeta.set(n.id, { labelLines, subLines, w, h });
    }

    const positioned: PositionedNode[] = [];

    if (isStack) {
      const stackW = Math.max(...Array.from(nodeMeta.values()).map((m) => m.w));
      let curY = topReserve;
      for (let i = 0; i < rawNodes.length; i++) {
        const n = rawNodes[i];
        const meta = nodeMeta.get(n.id)!;
        positioned.push({
          node: n,
          effectiveRole: effectiveRoles.get(n.id) ?? 'default',
          x: padX,
          y: curY,
          w: stackW,
          h: meta.h,
          layer: i,
          row: 0,
          labelLines: meta.labelLines,
          subLines: meta.subLines,
        });
        curY += meta.h + gapY;
      }
    } else if (isSequence) {
      const cols = rawNodes.length <= 4 ? rawNodes.length : 3;
      const colWidths = Array.from({ length: cols }, () => 176);
      const rows = Math.ceil(rawNodes.length / cols);
      const rowHeights = Array.from({ length: rows }, () => 72);

      rawNodes.forEach((n, idx) => {
        const meta = nodeMeta.get(n.id)!;
        const r = Math.floor(idx / cols);
        const c = idx % cols;
        colWidths[c] = Math.max(colWidths[c], meta.w);
        rowHeights[r] = Math.max(rowHeights[r], meta.h);
      });

      const colXs: number[] = [];
      let cx = padX;
      for (let c = 0; c < cols; c++) {
        colXs.push(cx);
        cx += colWidths[c] + gapX;
      }

      const rowYs: number[] = [];
      let ry = topReserve;
      for (let r = 0; r < rows; r++) {
        rowYs.push(ry);
        ry += rowHeights[r] + gapY;
      }

      rawNodes.forEach((n, idx) => {
        const meta = nodeMeta.get(n.id)!;
        const r = Math.floor(idx / cols);
        const c = idx % cols;
        positioned.push({
          node: n,
          effectiveRole: effectiveRoles.get(n.id) ?? 'default',
          x: colXs[c],
          y: rowYs[r],
          w: colWidths[c],
          h: rowHeights[r],
          layer: c,
          row: r,
          labelLines: meta.labelLines,
          subLines: meta.subLines,
        });
      });
    } else {
      const layerMap = assignTopologicalLayers(rawNodes, rawEdges);
      const buckets = new Map<number, DiagramNodeSpec[]>();
      for (const n of rawNodes) {
        const l = layerMap.get(n.id) ?? 0;
        if (!buckets.has(l)) buckets.set(l, []);
        buckets.get(l)!.push(n);
      }

      const sortedLayerKeys = Array.from(buckets.keys()).sort((a, b) => a - b);
      const columns: DiagramNodeSpec[][] = [];
      for (const lk of sortedLayerKeys) {
        const items = buckets.get(lk)!;
        for (let i = 0; i < items.length; i += 3) {
          columns.push(items.slice(i, i + 3));
        }
      }

      if (columns.length === 1 && columns[0].length > 2) {
        const all = columns.shift()!;
        const half = Math.ceil(all.length / 2);
        columns.push(all.slice(0, half), all.slice(half));
      }

      const colWidths = columns.map((col) => Math.max(...col.map((n) => nodeMeta.get(n.id)!.w), 172));
      const colHeights = columns.map(
        (col) =>
          col.reduce((sum, n) => sum + nodeMeta.get(n.id)!.h, 0) +
          Math.max(0, col.length - 1) * gapY,
      );
      const maxColHeight = Math.max(...colHeights, 100);

      let curX = padX;
      columns.forEach((col, cIdx) => {
        const colH = colHeights[cIdx];
        let curY = topReserve + Math.round((maxColHeight - colH) / 2);
        const colW = colWidths[cIdx];

        col.forEach((n, rIdx) => {
          const meta = nodeMeta.get(n.id)!;
          positioned.push({
            node: n,
            effectiveRole: effectiveRoles.get(n.id) ?? 'default',
            x: curX,
            y: curY,
            w: colW,
            h: meta.h,
            layer: cIdx,
            row: rIdx,
            labelLines: meta.labelLines,
            subLines: meta.subLines,
          });
          curY += meta.h + gapY;
        });

        curX += colW + gapX;
      });
    }

    const minY = Math.min(...positioned.map((p) => p.y));
    const maxY = Math.max(...positioned.map((p) => p.y + p.h));
    const maxX = Math.max(...positioned.map((p) => p.x + p.w));
    const byId = new Map(positioned.map((p) => [p.node.id, p]));

    const outPortCount = new Map<string, number>();
    const inPortCount = new Map<string, number>();
    const totalOut = new Map<string, number>();
    const totalIn = new Map<string, number>();

    for (const e of rawEdges) {
      totalOut.set(e.from, (totalOut.get(e.from) ?? 0) + 1);
      totalIn.set(e.to, (totalIn.get(e.to) ?? 0) + 1);
    }

    const nextPortOffset = (
      map: Map<string, number>,
      totals: Map<string, number>,
      id: string,
      span = 22,
    ): number => {
      const total = totals.get(id) ?? 1;
      const idx = map.get(id) ?? 0;
      map.set(id, idx + 1);
      if (total <= 1) return 0;
      const step = Math.min(12, span / (total - 1));
      return (idx - (total - 1) / 2) * step;
    };

    let topLaneCounter = 0;
    let bottomLaneCounter = 0;
    const placedLabelRects: RectBox[] = [];
    const nodeRects: RectBox[] = positioned.map((p) => ({
      x1: p.x,
      y1: p.y,
      x2: p.x + p.w,
      y2: p.y + p.h,
    }));
    const routedEdges: RoutedEdge[] = [];

    for (const e of rawEdges) {
      const a = byId.get(e.from);
      const b = byId.get(e.to);
      if (!a || !b) continue;

      const outOff = nextPortOffset(outPortCount, totalOut, e.from);
      const inOff = nextPortOffset(inPortCount, totalIn, e.to);

      let pts: Array<{ x: number; y: number }> = [];
      let labelPos = { x: 0, y: 0 };
      let endAngle = 0;

      if (a.node.id === b.node.id) {
        const sx = a.x + a.w * 0.35;
        const ex = a.x + a.w * 0.65;
        const loopY = a.y - 24;
        pts = [
          { x: sx, y: a.y },
          { x: sx, y: loopY },
          { x: ex, y: loopY },
          { x: ex, y: a.y },
        ];
        labelPos = { x: (sx + ex) / 2, y: loopY - 4 };
        endAngle = 90;
      } else if (isStack) {
        if (b.layer === a.layer + 1) {
          const sx = a.x + a.w / 2 + outOff;
          const sy = a.y + a.h;
          const ex = b.x + b.w / 2 + inOff;
          const ey = b.y;
          const midY = (sy + ey) / 2;
          pts = [
            { x: sx, y: sy },
            { x: sx, y: midY },
            { x: ex, y: midY },
            { x: ex, y: ey },
          ];
          labelPos = { x: (sx + ex) / 2, y: midY };
          endAngle = 90;
        } else {
          const rightGutter = maxX + 28 + bottomLaneCounter * 18;
          bottomLaneCounter++;
          const sy = a.y + a.h / 2;
          const ey = b.y + b.h / 2;
          pts = [
            { x: a.x + a.w, y: sy },
            { x: rightGutter, y: sy },
            { x: rightGutter, y: ey },
            { x: b.x + b.w, y: ey },
          ];
          labelPos = { x: rightGutter, y: (sy + ey) / 2 };
          endAngle = 180;
        }
      } else if (a.layer < b.layer && b.layer - a.layer === 1 && a.row === b.row) {
        const sx = a.x + a.w;
        const sy = a.y + a.h / 2 + outOff;
        const ex = b.x;
        const ey = b.y + b.h / 2 + inOff;
        const midX = (sx + ex) / 2;
        pts = [
          { x: sx, y: sy },
          { x: midX, y: sy },
          { x: midX, y: ey },
          { x: ex, y: ey },
        ];
        labelPos = { x: midX, y: (sy + ey) / 2 - 10 };
        endAngle = 0;
      } else if (a.layer < b.layer && b.layer - a.layer === 1) {
        const sx = a.x + a.w;
        const sy = a.y + a.h / 2 + outOff;
        const ex = b.x;
        const ey = b.y + b.h / 2 + inOff;
        const corridorMid = sx + (ex - sx) * 0.5 + (a.row - b.row) * 7;
        pts = [
          { x: sx, y: sy },
          { x: corridorMid, y: sy },
          { x: corridorMid, y: ey },
          { x: ex, y: ey },
        ];
        labelPos = { x: corridorMid, y: (sy + ey) / 2 };
        endAngle = 0;
      } else if (a.layer === b.layer) {
        const goingDown = a.y < b.y;
        const verticalDist = Math.abs(a.row - b.row);
        if (verticalDist === 1) {
          const sx = a.x + a.w / 2 + outOff;
          const sy = goingDown ? a.y + a.h : a.y;
          const ex = b.x + b.w / 2 + inOff;
          const ey = goingDown ? b.y : b.y + b.h;
          const midY = (sy + ey) / 2;
          pts = [
            { x: sx, y: sy },
            { x: sx, y: midY },
            { x: ex, y: midY },
            { x: ex, y: ey },
          ];
          labelPos = { x: (sx + ex) / 2, y: midY };
          endAngle = goingDown ? 90 : -90;
        } else {
          const gutterX = a.x - 24 - (topLaneCounter % 2) * 14;
          topLaneCounter++;
          const sy = a.y + a.h / 2;
          const ey = b.y + b.h / 2;
          pts = [
            { x: a.x, y: sy },
            { x: gutterX, y: sy },
            { x: gutterX, y: ey },
            { x: b.x, y: ey },
          ];
          labelPos = { x: gutterX, y: (sy + ey) / 2 };
          endAngle = 0;
        }
      } else if (a.layer < b.layer && b.layer - a.layer > 1) {
        const laneY = Math.max(16, minY - 22 - topLaneCounter * 18);
        topLaneCounter++;
        const sx = a.x + a.w / 2 + outOff;
        const ex = b.x + b.w / 2 + inOff;
        pts = [
          { x: sx, y: a.y },
          { x: sx, y: laneY },
          { x: ex, y: laneY },
          { x: ex, y: b.y },
        ];
        labelPos = { x: (sx + ex) / 2, y: laneY - 2 };
        endAngle = 90;
      } else {
        const laneY = maxY + 24 + bottomLaneCounter * 20;
        bottomLaneCounter++;
        const sx = a.x + a.w / 2 + outOff;
        const ex = b.x + b.w / 2 + inOff;
        pts = [
          { x: sx, y: a.y + a.h },
          { x: sx, y: laneY },
          { x: ex, y: laneY },
          { x: ex, y: b.y + b.h },
        ];
        labelPos = { x: (sx + ex) / 2, y: laneY };
        endAngle = -90;
      }

      const labelText = e.label ? e.label.trim().slice(0, 26) : '';
      const labelW = labelText ? Math.max(40, Math.ceil(labelText.length * 6.5 + 16)) : 0;
      const labelH = labelText ? 21 : 0;

      if (labelText) {
        labelPos = { x: Math.max(labelW / 2 + 12, labelPos.x), y: labelPos.y };
        const makeBox = (cx: number, cy: number): RectBox => ({
          x1: cx - labelW / 2,
          y1: cy - labelH / 2,
          x2: cx + labelW / 2,
          y2: cy + labelH / 2,
        });
        const collides = (cx: number, cy: number): boolean => {
          const box = makeBox(cx, cy);
          return (
            placedLabelRects.some((r) => rectsOverlap(box, r, 5)) ||
            nodeRects.some((r) => rectsOverlap(box, r, 4))
          );
        };

        if (collides(labelPos.x, labelPos.y)) {
          const offsets = [0, -24, 24, -48, 48, -72, 72];
          let resolved = false;
          for (const dy of offsets) {
            if (!collides(labelPos.x, labelPos.y + dy)) {
              labelPos = { x: labelPos.x, y: labelPos.y + dy };
              resolved = true;
              break;
            }
          }
          if (!resolved) {
            for (const dy of offsets) {
              if (!placedLabelRects.some((r) => rectsOverlap(makeBox(labelPos.x, labelPos.y + dy), r, 5))) {
                labelPos = { x: labelPos.x, y: labelPos.y + dy };
                break;
              }
            }
          }
        }
        placedLabelRects.push(makeBox(labelPos.x, labelPos.y));
      }

      const endPoint = pts[pts.length - 1];
      routedEdges.push({
        edge: e,
        pathD: buildRoundedOrthoPath(pts, 8),
        labelText,
        labelW,
        labelH,
        labelX: labelPos.x,
        labelY: labelPos.y,
        endPoint,
        endAngle,
      });
    }

    const labelMinY =
      placedLabelRects.length > 0 ? Math.min(...placedLabelRects.map((r) => r.y1)) : topReserve;
    const labelMaxY =
      placedLabelRects.length > 0 ? Math.max(...placedLabelRects.map((r) => r.y2)) : maxY;
    const labelMaxX =
      placedLabelRects.length > 0 ? Math.max(...placedLabelRects.map((r) => r.x2)) : maxX;

    const minTopUsed = Math.min(
      topLaneCounter > 0 ? minY - 22 - topLaneCounter * 18 : topReserve,
      labelMinY,
    );
    const shiftY = minTopUsed < 24 ? 24 - minTopUsed : 0;

    const totalWidth = Math.max(
      540,
      Math.max(maxX, labelMaxX) + (isStack ? padX + bottomLaneCounter * 20 + 28 : padX),
    );
    const calloutMaxChars = Math.max(46, Math.floor((totalWidth - 80) / 6.6));
    const calloutLines = spec.callout ? wrapLines(spec.callout, calloutMaxChars, 3) : [];
    const calloutH = calloutLines.length > 0 ? 18 + calloutLines.length * 16 : 0;
    const bottomReserve = calloutH > 0 ? calloutH + 46 : 44;

    const lowestEdgeY = Math.max(
      bottomLaneCounter > 0 ? maxY + 24 + bottomLaneCounter * 20 : maxY,
      labelMaxY,
    );
    const totalHeight = Math.max(240, lowestEdgeY + bottomReserve + shiftY);

    return {
      nodes: positioned,
      edges: routedEdges,
      calloutLines,
      calloutH,
      width: totalWidth,
      height: totalHeight,
      shiftY,
    };
  });

  function nodeColors(role: NonNullable<DiagramNodeSpec['role']>): {
    fill: string;
    stroke: string;
    tagFill: string;
    tagText: string;
  } {
    switch (role) {
      case 'focal':
        return {
          fill: 'var(--accent-tint)',
          stroke: 'var(--accent)',
          tagFill: 'var(--accent)',
          tagText: '#ffffff',
        };
      case 'store':
        return {
          fill: 'var(--paper-elevated)',
          stroke: 'var(--ink)',
          tagFill: 'var(--ink)',
          tagText: 'var(--paper)',
        };
      default:
        return {
          fill: 'var(--paper-card)',
          stroke: 'var(--rule-strong)',
          tagFill: 'var(--paper-elevated)',
          tagText: 'var(--muted)',
        };
    }
  }

  function openLightbox() {
    if (!dialogEl) return;
    zoomPct = 100;
    isLightboxOpen = true;
    if (!dialogEl.open) dialogEl.showModal();
  }

  function closeLightbox() {
    isLightboxOpen = false;
    if (dialogEl?.open) dialogEl.close();
  }

  function adjustZoom(delta: number) {
    zoomPct = Math.max(50, Math.min(250, zoomPct + delta));
  }

  function handleStageWheel(e: WheelEvent) {
    if (e.ctrlKey || e.metaKey) {
      e.preventDefault();
      adjustZoom(e.deltaY < 0 ? 15 : -15);
    }
  }

  $effect(() => {
    const dlg = dialogEl;
    if (!dlg) return;

    const onClose = () => {
      isLightboxOpen = false;
    };
    dlg.addEventListener('close', onClose);

    if ('closedBy' in HTMLDialogElement.prototype) {
      return () => dlg.removeEventListener('close', onClose);
    }

    const onBackdropClick = (e: MouseEvent) => {
      if (e.target !== dlg) return;
      const rect = dlg.getBoundingClientRect();
      const inside =
        e.clientX >= rect.left &&
        e.clientX <= rect.right &&
        e.clientY >= rect.top &&
        e.clientY <= rect.bottom;
      if (!inside) dlg.close();
    };
    dlg.addEventListener('click', onBackdropClick);
    return () => {
      dlg.removeEventListener('close', onClose);
      dlg.removeEventListener('click', onBackdropClick);
    };
  });

  function serializeSvgString(): string | null {
    const targetSvg = lightboxSvgEl ?? svgEl;
    if (!targetSvg) return null;
    const clone = targetSvg.cloneNode(true) as SVGSVGElement;
    clone.setAttribute('xmlns', 'http://www.w3.org/2000/svg');
    const style = document.createElementNS('http://www.w3.org/2000/svg', 'style');
    style.textContent = `
      text { font-family: system-ui, -apple-system, sans-serif; }
      svg { background: #f7f6f4; color: #171a1f;
        --paper: #f7f6f4; --paper-card: #ffffff; --paper-elevated: #efedea;
        --ink: #171a1f; --muted: #4a525d;
        --rule: rgba(23, 26, 31, 0.14); --rule-strong: rgba(23, 26, 31, 0.28);
        --accent: #b03d12; --accent-fill: #d65a2a; --accent-tint: rgba(176, 61, 18, 0.10);
      }
    `;
    clone.insertBefore(style, clone.firstChild);
    return new XMLSerializer().serializeToString(clone);
  }

  function downloadSvg() {
    const svgText = serializeSvgString();
    if (!svgText) return;
    const blob = new Blob([svgText], { type: 'image/svg+xml;charset=utf-8' });
    triggerDownload(blob, `${slugify(spec.title)}.svg`);
  }

  function downloadHtml() {
    const svgText = serializeSvgString();
    if (!svgText) return;
    const html = `<!doctype html>
<html lang="${appStore.locale}">
<head>
<meta charset="utf-8" />
<meta name="viewport" content="width=device-width, initial-scale=1.0" />
<title>${escapeHtml(spec.title)} — Rust Masterclass Lab</title>
<style>
  :root {
    --paper:#f7f6f4; --paper-card:#ffffff; --paper-elevated:#efedea;
    --ink:#171a1f; --muted:#4a525d; --rule:rgba(23,26,31,0.14);
    --rule-strong:rgba(23,26,31,0.28); --accent:#b03d12; --accent-tint:rgba(176,61,18,0.10);
  }
  @media (prefers-color-scheme: dark) {
    :root {
      --paper:#0c0f12; --paper-card:#14181e; --paper-elevated:#1c222b;
      --ink:#edf2f6; --muted:#a5b3bf; --rule:rgba(237,242,246,0.12);
      --rule-strong:rgba(237,242,246,0.26); --accent:#f08252; --accent-tint:rgba(240,130,82,0.14);
    }
  }
  body { margin:0; padding:32px; background:var(--paper); color:var(--ink); font-family: system-ui, -apple-system, sans-serif; }
  main { max-width:1080px; margin:0 auto; background:var(--paper-card); border:1px solid var(--rule); border-radius:8px; padding:28px; }
  h1 { margin:0 0 6px; font-size:1.35rem; letter-spacing:-0.02em; }
  p.desc { margin:0 0 20px; color:var(--muted); font-size:0.95rem; }
  svg { width:100%; height:auto; display:block; background:transparent; }
  p.callout { margin:18px 0 0; padding:12px 14px; border-left:3px solid var(--accent); background:var(--accent-tint); border-radius:0 6px 6px 0; font-size:0.9rem; }
  footer { margin-top:16px; color:var(--muted); font-size:0.78rem; }
</style>
</head>
<body>
<main>
  <h1>${escapeHtml(spec.title)}</h1>
  <p class="desc">${escapeHtml(spec.desc)}</p>
  ${svgText}
  ${spec.callout ? `<p class="callout">${escapeHtml(spec.callout)}</p>` : ''}
  <footer>Rust Masterclass Lab · diagram-design</footer>
</main>
</body>
</html>`;
    const blob = new Blob([html], { type: 'text/html;charset=utf-8' });
    triggerDownload(blob, `${slugify(spec.title)}.html`);
  }

  function triggerDownload(blob: Blob, filename: string) {
    const url = URL.createObjectURL(blob);
    const a = document.createElement('a');
    a.href = url;
    a.download = filename;
    document.body.appendChild(a);
    a.click();
    a.remove();
    URL.revokeObjectURL(url);
  }

  function slugify(s: string): string {
    return (s || 'diagram').toLowerCase().replace(/[^a-z0-9]+/g, '-').replace(/^-|-$/g, '') || 'diagram';
  }

  function escapeHtml(s: string): string {
    return s.replace(/[&<>"']/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' }[c] || c));
  }
</script>

{#snippet svgBody()}
  <g>
    <g transform={layout.shiftY ? `translate(0, ${layout.shiftY})` : undefined}>
    <!-- Layer 1: Edge paths & arrowheads -->
    {#each layout.edges as re, idx (`edge-path-${re.edge.from}-${re.edge.to}-${idx}`)}
      {@const isAccent = re.edge.style === 'accent'}
      {@const isDashed = re.edge.style === 'dashed'}
      <path
        d={re.pathD}
        fill="none"
        stroke={isAccent ? 'var(--accent)' : 'var(--muted)'}
        stroke-width={isAccent ? '2' : '1.5'}
        stroke-dasharray={isDashed ? '5 4' : undefined}
        stroke-linecap="round"
        stroke-linejoin="round"
      />
      {#if re.edge.style !== 'link'}
        <polygon
          points="-7,-3.5 0,0 -7,3.5"
          transform={`translate(${re.endPoint.x}, ${re.endPoint.y}) rotate(${re.endAngle})`}
          fill={isAccent ? 'var(--accent)' : 'var(--muted)'}
        />
      {/if}
    {/each}

    <!-- Layer 2: Nodes -->
    {#each layout.nodes as item, idx (item.node.id)}
      {@const colors = nodeColors(item.effectiveRole)}
      {@const isSeq = spec.visualType === 'steps' || spec.visualType === 'timeline'}
      {@const hasHeaderRow = Boolean(item.node.tag) || isSeq}
      {@const labelStartY = hasHeaderRow ? 40 : 26}
      <g transform={`translate(${item.x}, ${item.y})`}>
        <rect
          width={item.w}
          height={item.h}
          rx="7"
          fill={colors.fill}
          stroke={colors.stroke}
          stroke-width={item.effectiveRole === 'focal' ? '1.8' : '1.25'}
        />

        {#if isSeq}
          <text x="12" y="18" font-size="10" font-family="var(--font-mono)" font-weight="700" fill={colors.stroke}>
            {String(idx + 1).padStart(2, '0')}
          </text>
        {/if}

        {#if item.node.tag}
          {@const tagStr = item.node.tag.slice(0, 14)}
          {@const maxTagW = item.w - (isSeq ? 44 : 20)}
          {@const tagW = Math.min(maxTagW, Math.max(36, tagStr.length * 6.2 + 14))}
          <rect x={item.w - tagW - 8} y="7" width={tagW} height="17" rx="3.5" fill={colors.tagFill} />
          <text x={item.w - tagW / 2 - 8} y="18.5" text-anchor="middle" font-size="9.5" font-family="var(--font-mono)" font-weight="600" fill={colors.tagText}>
            {tagStr}
          </text>
        {/if}

        {#each item.labelLines as line, li (li)}
          <text x="12" y={labelStartY + li * 18} font-size="12.5" font-weight="650" fill="var(--ink)">
            {line}
          </text>
        {/each}

        {#each item.subLines as sline, si (si)}
          <text x="12" y={labelStartY + item.labelLines.length * 18 + 4 + si * 15} font-size="10.5" font-family="var(--font-mono)" fill="var(--muted)">
            {sline}
          </text>
        {/each}
      </g>
    {/each}

    <!-- Layer 3: Edge label pills on top so nodes never clip them -->
    {#each layout.edges as re, idx (`edge-lbl-${re.edge.from}-${re.edge.to}-${idx}`)}
      {#if re.labelText}
        {@const isAccent = re.edge.style === 'accent'}
        <rect
          x={re.labelX - re.labelW / 2}
          y={re.labelY - re.labelH / 2}
          width={re.labelW}
          height={re.labelH}
          rx="4.5"
          fill="var(--paper-card)"
          stroke={isAccent ? 'var(--accent)' : 'var(--rule-strong)'}
          stroke-width="1"
        />
        <text
          x={re.labelX}
          y={re.labelY + 3.5}
          text-anchor="middle"
          font-size="10.5"
          font-family="var(--font-mono)"
          font-weight="600"
          fill={isAccent ? 'var(--accent)' : 'var(--ink)'}
        >
          {re.labelText}
        </text>
      {/if}
    {/each}
  </g>

    {#if layout.calloutLines.length > 0}
      <g transform={`translate(24, ${layout.height - layout.calloutH - 16})`}>
        <rect width={layout.width - 48} height={layout.calloutH} rx="6" fill="var(--accent-tint)" stroke="var(--accent)" stroke-width="1" />
        {#each layout.calloutLines as cline, ci (ci)}
          <text x="14" y={20 + ci * 16} font-size="11.5" font-weight="500" fill="var(--ink)">
            {cline}
          </text>
        {/each}
      </g>
    {/if}
  </g>
{/snippet}

<figure class="editorial-diagram">
  <header class="ed-head">
    <div>
      <h4 class="ed-title">{spec.title}</h4>
      {#if spec.desc}
        <p class="ed-desc">{spec.desc}</p>
      {/if}
    </div>
    <div class="ed-head-actions">
      <span class="ed-kind mono">{spec.visualType}</span>
      <button type="button" class="ed-zoom-btn" onclick={openLightbox} aria-label={appStore.locale === 'vi' ? `Phóng to ${spec.title}` : `Zoom ${spec.title}`}>
        <span>{appStore.locale === 'vi' ? 'Phóng to' : 'Zoom'}</span>
      </button>
    </div>
  </header>

  <button type="button" class="ed-preview-trigger" onclick={openLightbox} aria-label={`${appStore.locale === 'vi' ? 'Mở rộng sơ đồ' : 'Expand diagram'}: ${spec.title}`}>
    <svg bind:this={svgEl} class="ed-svg" viewBox={`0 0 ${layout.width} ${layout.height}`} role="img" aria-labelledby={`diag-${slugify(spec.title)}`}>
      <title id={`diag-${slugify(spec.title)}`}>{spec.title}: {spec.desc}</title>
      {@render svgBody()}
    </svg>
    <span class="ed-zoom-hint">{appStore.locale === 'vi' ? 'Mở rộng sơ đồ' : 'Expand diagram'}</span>
  </button>

  <figcaption class="ed-foot">
    <span class="mono">{layout.nodes.length} nodes · {layout.edges.length} edges</span>
    <div class="ed-actions">
      <button type="button" class="ed-btn" onclick={downloadSvg}>SVG</button>
      <button type="button" class="ed-btn" onclick={downloadHtml}>HTML</button>
    </div>
  </figcaption>
</figure>

<dialog bind:this={dialogEl} class="ed-lightbox" closedby="any" aria-labelledby={`ed-lb-title-${slugify(spec.title)}`}>
  {#if isLightboxOpen}
    <div class="ed-lb-shell">
      <header class="ed-lb-head">
        <div class="ed-lb-meta">
          <h3 id={`ed-lb-title-${slugify(spec.title)}`}>{spec.title}</h3>
          {#if spec.desc}<p>{spec.desc}</p>{/if}
        </div>
        <div class="ed-lb-controls">
          <div class="ed-zoom-group" role="group" aria-label="Zoom">
            <button type="button" class="ed-ctrl-btn" onclick={() => adjustZoom(-25)} disabled={zoomPct <= 50}>−</button>
            <button type="button" class="ed-ctrl-btn mono tabular" onclick={() => (zoomPct = 100)}>{zoomPct}%</button>
            <button type="button" class="ed-ctrl-btn" onclick={() => adjustZoom(25)} disabled={zoomPct >= 250}>+</button>
          </div>
          <button type="button" class="ed-ctrl-btn" onclick={downloadSvg}>SVG</button>
          <button type="button" class="ed-ctrl-btn" onclick={downloadHtml}>HTML</button>
          <button type="button" class="ed-ctrl-btn close-btn" onclick={closeLightbox}>
            {appStore.locale === 'vi' ? 'Đóng' : 'Close'}
          </button>
        </div>
      </header>
      <div class="ed-lb-stage" onwheel={handleStageWheel}>
        <div
          class="ed-lb-canvas"
          style={zoomPct <= 100
            ? `width: min(100%, ${Math.round((Math.max(layout.width, 640) * 1.15 * zoomPct) / 100)}px)`
            : `width: ${Math.round((Math.max(layout.width, 640) * 1.15 * zoomPct) / 100)}px`}
        >
          <svg bind:this={lightboxSvgEl} class="ed-svg" viewBox={`0 0 ${layout.width} ${layout.height}`} role="img" aria-labelledby={`diag-lb-${slugify(spec.title)}`}>
            <title id={`diag-lb-${slugify(spec.title)}`}>{spec.title}: {spec.desc}</title>
            {@render svgBody()}
          </svg>
        </div>
      </div>
      <footer class="ed-lb-foot">
        <span class="mono">{layout.nodes.length} nodes · {layout.edges.length} edges · {spec.visualType}</span>
        <span>{appStore.locale === 'vi' ? 'Ctrl/⌘ + cuộn chuột để thu phóng · Esc để đóng' : 'Ctrl/⌘ + scroll to zoom · Esc to close'}</span>
      </footer>
    </div>
  {/if}
</dialog>

<style>
  .editorial-diagram { margin: 10px 0; border: 1px solid var(--rule-strong); border-radius: var(--radius-md); background: var(--paper-elevated); overflow: hidden; }
  .ed-head { display: flex; justify-content: space-between; align-items: flex-start; gap: 10px; padding: 10px 12px 8px; border-bottom: 1px solid var(--rule); background: var(--paper-card); }
  .ed-title { margin: 0; font-size: 0.88rem; font-weight: 700; color: var(--ink); }
  .ed-desc { margin: 2px 0 0; font-size: 0.77rem; color: var(--muted); line-height: 1.4; }
  .ed-head-actions { display: inline-flex; align-items: center; gap: 6px; flex-shrink: 0; }
  .ed-kind { font-size: 0.68rem; padding: 2px 6px; border-radius: 3px; border: 1px solid var(--rule); color: var(--muted); }
  .ed-zoom-btn { padding: 3px 8px; font-size: 0.72rem; font-weight: 600; border-radius: 4px; border: 1px solid var(--accent); background: var(--accent-tint); color: var(--accent); }
  .ed-zoom-btn:hover { background: var(--accent-btn); border-color: var(--accent-btn); color: var(--accent-btn-text); }
  .ed-preview-trigger { position: relative; display: block; width: 100%; padding: 10px; border: none; background: var(--paper); text-align: left; cursor: zoom-in; }
  .ed-preview-trigger:hover { background: var(--paper-elevated); }
  .ed-zoom-hint { position: absolute; right: 10px; bottom: 8px; padding: 2px 7px; border-radius: 4px; font-size: 0.68rem; font-weight: 600; background: var(--paper-card); border: 1px solid var(--rule); color: var(--muted); opacity: 0.85; pointer-events: none; }
  .ed-svg { display: block; width: 100%; height: auto; max-height: 360px; }
  .ed-foot { display: flex; align-items: center; justify-content: space-between; padding: 6px 12px; border-top: 1px solid var(--rule); font-size: 0.72rem; color: var(--muted); background: var(--paper-card); }
  .ed-actions { display: flex; gap: 6px; }
  .ed-btn { padding: 3px 8px; font-size: 0.72rem; font-weight: 600; border-radius: 4px; border: 1px solid var(--rule-strong); background: var(--paper-elevated); color: var(--ink); }
  .ed-btn:hover { border-color: var(--accent); color: var(--accent); }
  .ed-lightbox { margin: auto; padding: 0; width: min(1140px, 95vw); height: min(86dvh, 840px); max-width: none; max-height: none; border: 1px solid var(--rule-strong); border-radius: var(--radius-lg); background: var(--paper-card); color: var(--ink); overflow: hidden; }
  .ed-lightbox::backdrop { background: rgba(12, 15, 18, 0.72); backdrop-filter: blur(4px); }
  .ed-lb-shell { display: flex; flex-direction: column; height: 100%; }
  .ed-lb-head { display: flex; align-items: center; justify-content: space-between; gap: 16px; padding: 12px 18px; border-bottom: 1px solid var(--rule); background: var(--paper-elevated); flex-wrap: wrap; }
  .ed-lb-meta h3 { margin: 0; font-size: 1.05rem; color: var(--ink); }
  .ed-lb-meta p { margin: 2px 0 0; font-size: 0.82rem; color: var(--muted); }
  .ed-lb-controls { display: flex; align-items: center; gap: 8px; flex-wrap: wrap; }
  .ed-zoom-group { display: inline-flex; border: 1px solid var(--rule-strong); border-radius: 6px; overflow: hidden; }
  .ed-ctrl-btn { padding: 5px 10px; border: 1px solid var(--rule-strong); border-radius: 6px; background: var(--paper-card); color: var(--ink); font-size: 0.78rem; font-weight: 600; }
  .ed-zoom-group .ed-ctrl-btn { border: none; border-right: 1px solid var(--rule); border-radius: 0; }
  .ed-zoom-group .ed-ctrl-btn:last-child { border-right: none; }
  .close-btn { background: var(--accent-tint); border-color: var(--accent); color: var(--accent); }
  .ed-lb-stage { flex: 1; min-height: 0; overflow: auto; padding: 24px; background: var(--paper); display: flex; }
  .ed-lb-canvas { flex-shrink: 0; margin: auto; }
  .ed-lb-canvas .ed-svg { width: 100%; height: auto; max-height: none; }
  .ed-lb-foot { display: flex; justify-content: space-between; padding: 8px 18px; border-top: 1px solid var(--rule); font-size: 0.75rem; color: var(--muted); background: var(--paper-elevated); }
</style>
