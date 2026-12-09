export type InlineSpan =
  | { kind: 'text'; text: string }
  | { kind: 'code'; text: string }
  | { kind: 'strong'; text: string }
  | { kind: 'em'; text: string }
  | { kind: 'link'; text: string; href: string };

export type TableAlign = 'left' | 'center' | 'right';

export type MarkdownBlock =
  | { kind: 'heading'; level: 1 | 2 | 3; spans: InlineSpan[] }
  | { kind: 'paragraph'; spans: InlineSpan[] }
  | { kind: 'code'; lang: string; code: string }
  | { kind: 'list'; ordered: boolean; items: InlineSpan[][] }
  | { kind: 'blockquote'; spans: InlineSpan[] }
  | { kind: 'table'; headers: InlineSpan[][]; rows: InlineSpan[][][]; alignments: TableAlign[] };

function isSafeHref(raw: string): boolean {
  const trimmed = raw.trim();
  return (
    trimmed.startsWith('https://') ||
    trimmed.startsWith('http://') ||
    trimmed.startsWith('#/')
  );
}

function normalizeInlineArrows(text: string): string {
  return text
    .replace(/(?:\$\s*)?\\leftrightarrow(?:\s*\$)?(?![a-zA-Z])/g, '↔')
    .replace(/(?:\$\s*)?\\rightarrow(?:\s*\$)?(?![a-zA-Z])/g, '→')
    .replace(/(?:\$\s*)?\\leftarrow(?:\s*\$)?(?![a-zA-Z])/g, '←')
    .replace(/(?:\$\s*)?\\Rightarrow(?:\s*\$)?(?![a-zA-Z])/g, '⇒')
    .replace(/(?:\$\s*)?\\Leftarrow(?:\s*\$)?(?![a-zA-Z])/g, '⇐');
}

export function parseInlineSpans(input: string): InlineSpan[] {
  const spans: InlineSpan[] = [];
  let i = 0;
  let buf = '';

  const flush = () => {
    if (buf) {
      spans.push({ kind: 'text', text: normalizeInlineArrows(buf) });
      buf = '';
    }
  };

  while (i < input.length) {
    if (input[i] === '`') {
      const end = input.indexOf('`', i + 1);
      if (end !== -1) {
        flush();
        spans.push({ kind: 'code', text: input.slice(i + 1, end) });
        i = end + 1;
        continue;
      }
    }

    if (input[i] === '[') {
      const closeBracket = input.indexOf(']', i + 1);
      if (closeBracket !== -1 && input[closeBracket + 1] === '(') {
        const closeParen = input.indexOf(')', closeBracket + 2);
        if (closeParen !== -1) {
          const label = input.slice(i + 1, closeBracket);
          const href = input.slice(closeBracket + 2, closeParen).trim();
          flush();
          if (isSafeHref(href)) {
            spans.push({ kind: 'link', text: normalizeInlineArrows(label), href });
          } else {
            spans.push({ kind: 'text', text: normalizeInlineArrows(label) });
          }
          i = closeParen + 1;
          continue;
        }
      }
    }

    if (input[i] === '*' && input[i + 1] === '*') {
      const end = input.indexOf('**', i + 2);
      if (end !== -1) {
        flush();
        spans.push({ kind: 'strong', text: normalizeInlineArrows(input.slice(i + 2, end)) });
        i = end + 2;
        continue;
      }
    }

    if (input[i] === '*' && input[i + 1] !== ' ') {
      const end = input.indexOf('*', i + 1);
      if (end !== -1 && end > i + 1) {
        flush();
        spans.push({ kind: 'em', text: normalizeInlineArrows(input.slice(i + 1, end)) });
        i = end + 1;
        continue;
      }
    }

    buf += input[i];
    i++;
  }

  flush();
  return spans;
}

function splitTableRow(line: string): string[] {
  const trimmed = line.trim();
  const stripped = trimmed.replace(/^\|/, '').replace(/(?<!\\)\|$/, '');
  const cells: string[] = [];
  let cur = '';
  let inCode = false;

  for (let i = 0; i < stripped.length; i++) {
    const ch = stripped[i];
    if (ch === '`') {
      inCode = !inCode;
      cur += ch;
      continue;
    }
    if (ch === '\\' && stripped[i + 1] === '|') {
      cur += '|';
      i++;
      continue;
    }
    if (ch === '|' && !inCode) {
      cells.push(cur.trim());
      cur = '';
      continue;
    }
    cur += ch;
  }
  cells.push(cur.trim());
  return cells;
}

function isTableSeparatorLine(line: string): boolean {
  const trimmed = line.trim();
  if (!trimmed.includes('|') || !trimmed.includes('-')) return false;
  const cells = splitTableRow(trimmed);
  if (cells.length === 0) return false;
  if (cells.length === 1 && !(trimmed.startsWith('|') && trimmed.endsWith('|'))) return false;
  return cells.every((cell) => /^:?-{2,}:?$/.test(cell));
}

function parseTableAlignments(line: string): TableAlign[] {
  return splitTableRow(line).map((cell) => {
    const left = cell.startsWith(':');
    const right = cell.endsWith(':');
    if (left && right) return 'center';
    if (right) return 'right';
    return 'left';
  });
}

function isTableStart(lines: string[], idx: number): boolean {
  if (idx + 1 >= lines.length) return false;
  const headerLine = lines[idx].trim();
  if (!headerLine.includes('|')) return false;
  if (!isTableSeparatorLine(lines[idx + 1])) return false;
  return splitTableRow(headerLine).length >= 1;
}

export function parseMarkdownBlocks(raw: string): MarkdownBlock[] {
  const lines = raw.replace(/\r\n/g, '\n').split('\n');
  const blocks: MarkdownBlock[] = [];
  let idx = 0;

  while (idx < lines.length) {
    const line = lines[idx];

    if (line.trim() === '') {
      idx++;
      continue;
    }

    const fence = line.match(/^```([\w-]*)\s*$/);
    if (fence) {
      const lang = fence[1] ?? '';
      const codeLines: string[] = [];
      idx++;
      while (idx < lines.length && !/^```\s*$/.test(lines[idx])) {
        codeLines.push(lines[idx]);
        idx++;
      }
      if (idx < lines.length) idx++;
      blocks.push({ kind: 'code', lang, code: codeLines.join('\n') });
      continue;
    }

    const heading = line.match(/^(#{1,3})\s+(.+)$/);
    if (heading) {
      const level = Math.min(3, heading[1].length) as 1 | 2 | 3;
      blocks.push({ kind: 'heading', level, spans: parseInlineSpans(heading[2].trim()) });
      idx++;
      continue;
    }

    if (line.startsWith('>')) {
      const quoteLines: string[] = [];
      while (idx < lines.length && lines[idx].startsWith('>')) {
        quoteLines.push(lines[idx].replace(/^>\s?/, ''));
        idx++;
      }
      blocks.push({ kind: 'blockquote', spans: parseInlineSpans(quoteLines.join(' ').trim()) });
      continue;
    }

    if (isTableStart(lines, idx)) {
      const rawHeaders = splitTableRow(lines[idx]);
      const rawAligns = parseTableAlignments(lines[idx + 1]);
      const colCount = Math.max(rawHeaders.length, rawAligns.length);
      const headers: InlineSpan[][] = Array.from({ length: colCount }, (_, c) =>
        parseInlineSpans(rawHeaders[c] ?? ''),
      );
      const alignments: TableAlign[] = Array.from(
        { length: colCount },
        (_, c) => rawAligns[c] ?? 'left',
      );
      idx += 2;

      const rows: InlineSpan[][][] = [];
      while (
        idx < lines.length &&
        lines[idx].trim() !== '' &&
        lines[idx].includes('|') &&
        !/^```/.test(lines[idx]) &&
        !/^#{1,3}\s+/.test(lines[idx]) &&
        !lines[idx].startsWith('>')
      ) {
        const rawCells = splitTableRow(lines[idx]);
        rows.push(
          Array.from({ length: colCount }, (_, c) => parseInlineSpans(rawCells[c] ?? '')),
        );
        idx++;
      }
      blocks.push({ kind: 'table', headers, rows, alignments });
      continue;
    }

    const ulMatch = line.match(/^\s*[-*•]\s+(.+)$/);
    const olMatch = line.match(/^\s*\d+\.\s+(.+)$/);
    if (ulMatch || olMatch) {
      const ordered = Boolean(olMatch);
      const items: InlineSpan[][] = [];
      while (idx < lines.length) {
        const cur = lines[idx];
        const m = ordered ? cur.match(/^\s*\d+\.\s+(.+)$/) : cur.match(/^\s*[-*•]\s+(.+)$/);
        if (!m) break;
        items.push(parseInlineSpans(m[1].trim()));
        idx++;
      }
      blocks.push({ kind: 'list', ordered, items });
      continue;
    }

    const paraLines: string[] = [];
    while (
      idx < lines.length &&
      lines[idx].trim() !== '' &&
      !/^```/.test(lines[idx]) &&
      !/^#{1,3}\s+/.test(lines[idx]) &&
      !lines[idx].startsWith('>') &&
      !/^\s*[-*•]\s+/.test(lines[idx]) &&
      !/^\s*\d+\.\s+/.test(lines[idx]) &&
      !isTableStart(lines, idx)
    ) {
      paraLines.push(lines[idx].trim());
      idx++;
    }
    if (paraLines.length > 0) {
      blocks.push({ kind: 'paragraph', spans: parseInlineSpans(paraLines.join(' ')) });
    } else {
      idx++;
    }
  }

  return blocks;
}
