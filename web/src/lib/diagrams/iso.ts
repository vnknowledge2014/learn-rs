export interface IsoPoint {
  x: number;
  y: number;
}

export function projectIso(
  u: number,
  v: number,
  z = 0,
  originX = 360,
  originY = 120,
  scaleX = 28,
  scaleY = 14,
  scaleZ = 18,
): IsoPoint {
  return {
    x: originX + (u - v) * scaleX,
    y: originY + (u + v) * scaleY - z * scaleZ,
  };
}

export function pts(points: IsoPoint[]): string {
  return points.map((p) => `${p.x.toFixed(1)},${p.y.toFixed(1)}`).join(' ');
}

export interface CubeFaces {
  top: string;
  left: string;
  right: string;
  centerTop: IsoPoint;
  peak: IsoPoint;
  bottom: IsoPoint;
  topLeft: IsoPoint;
  topRight: IsoPoint;
  topFront: IsoPoint;
  topBack: IsoPoint;
}

export function buildIsoBox(
  u: number,
  v: number,
  z: number,
  du: number,
  dv: number,
  dz: number,
  originX = 360,
  originY = 120,
  scaleX = 28,
  scaleY = 14,
  scaleZ = 18,
): CubeFaces {
  const p = (uu: number, vv: number, zz: number) =>
    projectIso(uu, vv, zz, originX, originY, scaleX, scaleY, scaleZ);

  const t0 = p(u, v, z + dz);
  const t1 = p(u + du, v, z + dz);
  const t2 = p(u + du, v + dv, z + dz);
  const t3 = p(u, v + dv, z + dz);

  const b1 = p(u + du, v, z);
  const b2 = p(u + du, v + dv, z);
  const b3 = p(u, v + dv, z);

  return {
    top: pts([t0, t1, t2, t3]),
    left: pts([t3, t2, b2, b3]),
    right: pts([t2, t1, b1, b2]),
    centerTop: p(u + du / 2, v + dv / 2, z + dz),
    peak: t0,
    bottom: b2,
    topLeft: p(u, v + dv / 2, z + dz),
    topRight: p(u + du, v + dv / 2, z + dz),
    topFront: p(u + du / 2, v + dv, z + dz),
    topBack: p(u + du / 2, v, z + dz),
  };
}

export interface ExtrudedBarFaces {
  frontX: number;
  frontY: number;
  width: number;
  height: number;
  top: string;
  right: string;
  centerX: number;
  centerY: number;
}

export function buildExtrudedBar(
  x1: number,
  x2: number,
  y: number,
  height: number,
  dx = 11,
  dy = -10,
): ExtrudedBarFaces {
  const w = Math.max(12, x2 - x1);
  const rx = x1 + w;
  const top = pts([
    { x: x1, y },
    { x: x1 + dx, y: y + dy },
    { x: rx + dx, y: y + dy },
    { x: rx, y },
  ]);
  const right = pts([
    { x: rx, y },
    { x: rx + dx, y: y + dy },
    { x: rx + dx, y: y + height + dy },
    { x: rx, y: y + height },
  ]);
  return {
    frontX: x1,
    frontY: y,
    width: w,
    height,
    top,
    right,
    centerX: x1 + w / 2,
    centerY: y + height / 2,
  };
}

export function arrowHead(
  tipX: number,
  tipY: number,
  fromX: number,
  fromY: number,
  size = 7.5,
): string {
  const angle = Math.atan2(tipY - fromY, tipX - fromX);
  const spread = Math.PI / 6.2;
  const p1 = {
    x: tipX - size * Math.cos(angle - spread),
    y: tipY - size * Math.sin(angle - spread),
  };
  const p2 = {
    x: tipX - size * Math.cos(angle + spread),
    y: tipY - size * Math.sin(angle + spread),
  };
  return pts([{ x: tipX, y: tipY }, p1, p2]);
}

export function measurePillWidth(
  text: string,
  charW = 7.2,
  padX = 24,
  minW = 72,
  maxW = 240,
): number {
  return Math.max(minW, Math.min(maxW, Math.ceil(text.length * charW + padX)));
}

export function wrapSvgText(text: string, maxChars: number, maxLines = 2): string[] {
  const clean = text.trim().replace(/\s+/g, ' ');
  if (!clean) return [];
  if (clean.length <= maxChars || maxLines <= 1) {
    return [clean.length <= maxChars ? clean : `${clean.slice(0, maxChars - 1)}…`];
  }
  const words = clean.split(' ');
  const lines: string[] = [];
  let current = '';

  for (const word of words) {
    const candidate = current ? `${current} ${word}` : word;
    if (candidate.length <= maxChars) {
      current = candidate;
    } else {
      if (current) lines.push(current);
      if (lines.length >= maxLines - 1) {
        const restIdx = words.indexOf(word);
        const remainder = words.slice(restIdx).join(' ');
        current =
          remainder.length <= maxChars ? remainder : `${remainder.slice(0, maxChars - 1)}…`;
        break;
      }
      current = word;
    }
  }
  if (current && lines.length < maxLines) {
    lines.push(current);
  }
  return lines;
}

export function clipLabel(text: string, max = 12): string {
  return text.length <= max ? text : `${text.slice(0, max - 1)}…`;
}
