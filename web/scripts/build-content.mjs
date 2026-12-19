#!/usr/bin/env node
import { readFileSync, writeFileSync, mkdirSync, existsSync } from 'node:fs';
import { join, dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import katex from 'katex';

const __dirname = dirname(fileURLToPath(import.meta.url));
const WEB_ROOT = resolve(__dirname, '..');
const REPO_ROOT = resolve(WEB_ROOT, '..');
const GENERATED_DIR = join(WEB_ROOT, 'src/lib/curriculum/generated');
const CHAPTERS_OUT_DIR = join(WEB_ROOT, 'public/content/chapters');

mkdirSync(GENERATED_DIR, { recursive: true });
mkdirSync(CHAPTERS_OUT_DIR, { recursive: true });

// ---------------------------------------------------------------------------
// Helpers: Markdown & KaTeX
// ---------------------------------------------------------------------------

function stripHtmlTags(s) {
  return s
    .replace(/<br\s*\/?>/gi, ' ')
    .replace(/<\/?[^>]+>/g, '')
    .replace(/\s+/g, ' ')
    .trim();
}

function stripMarkdown(s) {
  return stripHtmlTags(s)
    .replace(/`([^`]+)`/g, '$1')
    .replace(/\*\*([^*]+)\*\*/g, '$1')
    .replace(/\*([^*]+)\*/g, '$1')
    .replace(/\[([^\]]+)\]\([^)]+\)/g, '$1')
    .replace(/\\\$/g, '$')
    .trim();
}

function hasVietnameseDiacritics(s) {
  return /[àáạảãâầấậẩẫăằắặẳẵèéẹẻẽêềếệểễìíịỉĩòóọỏõôồốộổỗơờớợởỡùúụủũưừứựửữỳýỵỷỹđÀÁẠẢÃÂẦẤẬẨẪĂẰẮẶẲẴÈÉẸẺẼÊỀẾỆỂỄÌÍỊỈĨÒÓỌỎÕÔỒỐỘỔỖƠỜỚỢỞỠÙÚỤỦŨƯỪỨỰỬỮỲÝỴỶỸĐ]/.test(
    s,
  );
}

function splitBilingualTitle(raw) {
  const clean = raw.replace(/\*\*/g, '').trim();
  const match = clean.match(/^(.+?)\s*\(([^()]+)\)\s*$/);
  if (match) {
    const before = match[1].trim();
    const inner = match[2].trim();
    if (
      inner.length >= 6 &&
      inner.includes(' ') &&
      !hasVietnameseDiacritics(inner) &&
      !/^OpenAlgo|^LeetCPU|^LeetGPU|^Phần II$/i.test(inner)
    ) {
      return { vi: before, en: inner };
    }
  }
  return { vi: clean, en: clean };
}

function splitTableRow(line) {
  let trimmed = line.trim();
  if (trimmed.startsWith('|')) trimmed = trimmed.slice(1);
  if (trimmed.endsWith('|') && !trimmed.endsWith('\\|')) trimmed = trimmed.slice(0, -1);

  const cells = [];
  let current = '';
  let backtickTicks = 0;
  let inMath = false;

  for (let i = 0; i < trimmed.length; i++) {
    const ch = trimmed[i];
    if (ch === '\\' && i + 1 < trimmed.length) {
      const next = trimmed[i + 1];
      if (next === '|') {
        current += '|';
        i++;
        continue;
      }
      current += ch + next;
      i++;
      continue;
    }

    if (ch === '`') {
      let count = 1;
      while (i + count < trimmed.length && trimmed[i + count] === '`') count++;
      const run = '`'.repeat(count);
      if (backtickTicks === 0) {
        backtickTicks = count;
      } else if (backtickTicks === count) {
        backtickTicks = 0;
      }
      current += run;
      i += count - 1;
      continue;
    }

    if (ch === '$' && backtickTicks === 0) {
      if (trimmed[i + 1] === '$') {
        current += '$$';
        i++;
        continue;
      }
      inMath = !inMath;
      current += ch;
      continue;
    }

    if (ch === '|' && backtickTicks === 0 && !inMath) {
      cells.push(current.trim());
      current = '';
      continue;
    }

    current += ch;
  }

  cells.push(current.trim());
  return cells;
}

function isTableSeparator(line) {
  const t = line.trim();
  if (!t.includes('|') || !t.includes('-')) return false;
  return /^\|?(\s*:?-{2,}:?\s*\|)+\s*:?-{2,}:?\s*\|?$/.test(t);
}

function rewriteHref(rawHref) {
  const href = rawHref.trim();
  const lower = href.toLowerCase();
  if (
    lower.startsWith('javascript:') ||
    lower.startsWith('data:') ||
    lower.startsWith('vbscript:')
  ) {
    return { href: '#', external: false, safe: false };
  }
  if (lower.startsWith('http://') || lower.startsWith('https://')) {
    return { href, external: true, safe: true };
  }
  if (lower.startsWith('#')) {
    return { href, external: false, safe: true };
  }

  const filePart = href.split('#')[0].replace(/^\.\//, '');
  const chapMatch = filePart.match(/^chuong_(\d+)\.md$/);
  if (chapMatch) {
    const n = Number(chapMatch[1]);
    const id = n < 100 ? `ch${String(n).padStart(2, '0')}` : `ch${n}`;
    return { href: `#/chapter/${id}`, external: false, safe: true };
  }
  if (filePart === 'PHU_LUC_A_FANTASY_LAND.md') {
    return { href: '#/chapter/phu-luc-a', external: false, safe: true };
  }
  if (filePart === 'GLOSSARY.md') {
    return { href: '#/reference', external: false, safe: true };
  }
  if (filePart === 'ROADMAP.md') {
    return { href: '#/roadmap', external: false, safe: true };
  }
  if (filePart === 'README.md' || filePart === 'SUMMARY.md') {
    return { href: '#/chapter/ch01', external: false, safe: true };
  }
  if (filePart.startsWith('code/') || filePart.startsWith('docs/')) {
    return {
      href: `https://github.com/vnknowledge2014/learn-rs/blob/main/${filePart}`,
      external: true,
      safe: true,
    };
  }
  return { href: `#${filePart}`, external: false, safe: true };
}

function renderKatexMathml(tex, displayMode) {
  try {
    return katex.renderToString(tex, {
      output: 'mathml',
      displayMode,
      throwOnError: false,
      strict: false,
    });
  } catch {
    return '';
  }
}

function parseInline(input) {
  const nodes = [];
  let i = 0;
  let buf = '';

  const flush = () => {
    if (buf) {
      nodes.push({ kind: 'text', text: buf });
      buf = '';
    }
  };

  while (i < input.length) {
    // Escaped dollar \$ -> literal $
    if (input[i] === '\\' && input[i + 1] === '$') {
      buf += '$';
      i += 2;
      continue;
    }

    // HTML <br> / <br/>
    if (input[i] === '<') {
      const brMatch = input.slice(i).match(/^<br\s*\/?>/i);
      if (brMatch) {
        flush();
        nodes.push({ kind: 'br' });
        i += brMatch[0].length;
        continue;
      }
    }

    // Backtick code span (handles `...` and ``...``)
    if (input[i] === '`') {
      let tickLen = 1;
      while (i + tickLen < input.length && input[i + tickLen] === '`') tickLen++;
      const delim = '`'.repeat(tickLen);
      const end = input.indexOf(delim, i + tickLen);
      if (end !== -1) {
        // Ensure exact delimiter match (not longer run)
        let validEnd = end;
        while (validEnd !== -1) {
          const beforeOk = validEnd === 0 || input[validEnd - 1] !== '`';
          const afterOk =
            validEnd + tickLen >= input.length || input[validEnd + tickLen] !== '`';
          if (beforeOk && afterOk) break;
          validEnd = input.indexOf(delim, validEnd + 1);
        }
        if (validEnd !== -1) {
          flush();
          let codeText = input.slice(i + tickLen, validEnd);
          if (tickLen > 1 && codeText.startsWith(' ') && codeText.endsWith(' ')) {
            codeText = codeText.slice(1, -1);
          }
          nodes.push({ kind: 'code', text: codeText });
          i = validEnd + tickLen;
          continue;
        }
      }
    }

    // Inline math $...$ (avoid $$ display or $ followed by space or currency like $100)
    if (input[i] === '$' && input[i + 1] !== '$' && input[i + 1] !== ' ') {
      let end = i + 1;
      let found = -1;
      while (end < input.length) {
        if (input[end] === '\\') {
          end += 2;
          continue;
        }
        if (input[end] === '$' && input[end - 1] !== ' ') {
          found = end;
          break;
        }
        if (input[end] === '\n') break;
        end++;
      }
      if (found !== -1 && found > i + 1) {
        const tex = input.slice(i + 1, found).trim();
        const isUnescapedCurrencySpan =
          /^\d[\d.,]*\s+(?:so với|và|hoặc|tới|đến|cho|and|or|to|vs\.?|per)\b/i.test(tex);
        if (tex && !isUnescapedCurrencySpan) {
          flush();
          nodes.push({
            kind: 'math',
            tex,
            mathml: renderKatexMathml(tex, false),
          });
          i = found + 1;
          continue;
        }
      }
    }

    // Markdown link [label](url)
    if (input[i] === '[') {
      const closeBracket = input.indexOf(']', i + 1);
      if (closeBracket !== -1 && input[closeBracket + 1] === '(') {
        const closeParen = input.indexOf(')', closeBracket + 2);
        if (closeParen !== -1) {
          const label = input.slice(i + 1, closeBracket);
          const rawUrl = input.slice(closeBracket + 2, closeParen).trim();
          const rewritten = rewriteHref(rawUrl);
          flush();
          if (rewritten.safe) {
            nodes.push({
              kind: 'link',
              text: label.replace(/`/g, ''),
              href: rewritten.href,
              external: rewritten.external,
            });
          } else {
            nodes.push({ kind: 'text', text: label });
          }
          i = closeParen + 1;
          continue;
        }
      }
    }

    // Bold **...**
    if (input[i] === '*' && input[i + 1] === '*') {
      const end = input.indexOf('**', i + 2);
      if (end !== -1) {
        flush();
        nodes.push({ kind: 'strong', text: input.slice(i + 2, end) });
        i = end + 2;
        continue;
      }
    }

    // Italic *...*
    if (input[i] === '*' && input[i + 1] !== ' ' && input[i + 1] !== '*') {
      const end = input.indexOf('*', i + 1);
      if (end !== -1 && end > i + 1) {
        flush();
        nodes.push({ kind: 'em', text: input.slice(i + 1, end) });
        i = end + 1;
        continue;
      }
    }

    buf += input[i];
    i++;
  }

  flush();
  return nodes;
}

const BOX_DRAWING_RE = /[┌┐└┘├┤│─┬┴┼▶►▼▲◄═║╔╗╚╝╠╣╦╩╬╭╮╰╯]/;
const DIAGRAM_LANGS = new Set(['', 'text', 'ascii', 'plaintext', 'txt', 'diagram']);

function isSpecialBlockStart(lines, idx) {
  const line = lines[idx];
  const trimmed = line.trim();
  if (trimmed === '') return true;
  if (/^\s*(`{3,}|~{3,})/.test(line)) return true;
  if (/^\s*<details\b/i.test(line)) return true;
  if (/^\s*\$\$/.test(line)) return true;
  if (/^#{1,6}\s+/.test(trimmed)) return true;
  if (/^(-{3,}|\*{3,})\s*$/.test(trimmed)) return true;
  if (trimmed.startsWith('>')) return true;
  if (/^\s*[-*•]\s+/.test(line) || /^\s*\d+\.\s+/.test(line)) return true;
  if (line.includes('|') && idx + 1 < lines.length && isTableSeparator(lines[idx + 1])) {
    return true;
  }
  return false;
}

function parseBlocks(lines) {
  const blocks = [];
  let idx = 0;

  while (idx < lines.length) {
    const line = lines[idx];
    const trimmed = line.trim();

    if (trimmed === '') {
      idx++;
      continue;
    }

    // Fenced code block
    const fenceMatch = line.match(/^\s*(`{3,}|~{3,})(.*)$/);
    if (fenceMatch) {
      const fence = fenceMatch[1];
      const fenceChar = fence[0];
      const fenceLen = fence.length;
      const info = fenceMatch[2].trim();
      const lang = info.split(/\s+/)[0]?.toLowerCase() ?? '';
      const codeLines = [];
      idx++;
      const closeRe = new RegExp(`^\\s*${fenceChar}{${fenceLen},}\\s*$`);
      while (idx < lines.length && !closeRe.test(lines[idx])) {
        codeLines.push(lines[idx]);
        idx++;
      }
      if (idx < lines.length) idx++;
      const code = codeLines.join('\n');
      const isCompileFail =
        info.includes('compile_fail') ||
        code.includes('❌') ||
        /\/\/\s*(LỖI|ERROR|BÁO LỖI|KHÔNG BIÊN DỊCH)/i.test(code);
      const isAsciiDiagram =
        DIAGRAM_LANGS.has(lang) && BOX_DRAWING_RE.test(code);
      const runnable =
        lang === 'rust' &&
        !isCompileFail &&
        (/\bfn\s+main\s*\(/.test(code) ||
          /\bprintln!\s*\(/.test(code) ||
          /\blet\s+/.test(code) ||
          /\bassert/.test(code));

      blocks.push({
        kind: 'code',
        lang: lang || 'text',
        code,
        isAsciiDiagram,
        isCompileFail,
        runnable,
      });
      continue;
    }

    // <details>...</details>
    if (/^\s*<details\b/i.test(line)) {
      const innerLines = [];
      let summary = 'Xem thêm';
      let depth = 1;
      let inFence = null;

      // Capture anything after <details...> on the opening line
      const firstRest = line.replace(/^\s*<details\b[^>]*>/i, '');
      const sumSameLine = firstRest.match(/<summary[^>]*>([\s\S]*?)<\/summary>/i);
      if (sumSameLine) {
        summary = stripHtmlTags(sumSameLine[1]);
        const afterSum = firstRest.slice(sumSameLine.index + sumSameLine[0].length).trim();
        if (afterSum) innerLines.push(afterSum);
      } else if (firstRest.trim()) {
        innerLines.push(firstRest);
      }

      idx++;
      while (idx < lines.length && depth > 0) {
        const cur = lines[idx];
        const fOpen = cur.match(/^\s*(`{3,}|~{3,})/);
        if (inFence) {
          const closeRe = new RegExp(`^\\s*${inFence[0]}{${inFence.length},}\\s*$`);
          if (closeRe.test(cur)) inFence = null;
          innerLines.push(cur);
          idx++;
          continue;
        } else if (fOpen) {
          inFence = fOpen[1];
          innerLines.push(cur);
          idx++;
          continue;
        }

        const sumMatch = cur.match(/<summary[^>]*>([\s\S]*?)<\/summary>/i);
        if (sumMatch && summary === 'Xem thêm') {
          summary = stripHtmlTags(sumMatch[1]);
          const remainder = cur.replace(sumMatch[0], '').trim();
          if (remainder) innerLines.push(remainder);
          idx++;
          continue;
        }

        if (/<details\b/i.test(cur)) depth++;
        if (/<\/details>/i.test(cur)) {
          depth--;
          if (depth === 0) {
            const beforeClose = cur.replace(/<\/details>.*$/i, '').trim();
            if (beforeClose) innerLines.push(beforeClose);
            idx++;
            break;
          }
        }
        innerLines.push(cur);
        idx++;
      }

      blocks.push({
        kind: 'details',
        summary,
        blocks: parseBlocks(innerLines),
      });
      continue;
    }

    // Display math $$...$$
    if (trimmed.startsWith('$$')) {
      const single = trimmed.match(/^\$\$(.+)\$\$$/);
      if (single) {
        const tex = single[1].trim();
        blocks.push({
          kind: 'math',
          tex,
          mathml: renderKatexMathml(tex, true),
        });
        idx++;
        continue;
      }
      const mathLines = [trimmed.slice(2)];
      idx++;
      while (idx < lines.length && !lines[idx].trim().endsWith('$$')) {
        mathLines.push(lines[idx]);
        idx++;
      }
      if (idx < lines.length) {
        mathLines.push(lines[idx].trim().slice(0, -2));
        idx++;
      }
      const tex = mathLines.join('\n').trim();
      blocks.push({
        kind: 'math',
        tex,
        mathml: renderKatexMathml(tex, true),
      });
      continue;
    }

    // Horizontal rule
    if (/^(-{3,}|\*{3,})\s*$/.test(trimmed)) {
      blocks.push({ kind: 'hr' });
      idx++;
      continue;
    }

    // Heading
    const headingMatch = trimmed.match(/^(#{3,6})\s+(.+)$/);
    if (headingMatch) {
      const level = Math.min(4, Math.max(3, headingMatch[1].length));
      blocks.push({
        kind: 'heading',
        level,
        spans: parseInline(headingMatch[2].trim()),
      });
      idx++;
      continue;
    }

    // Pipe Table
    if (line.includes('|') && idx + 1 < lines.length && isTableSeparator(lines[idx + 1])) {
      const headers = splitTableRow(line).map((c) => parseInline(c));
      idx += 2;
      const rows = [];
      while (idx < lines.length && lines[idx].trim().includes('|') && lines[idx].trim() !== '') {
        rows.push(splitTableRow(lines[idx]).map((c) => parseInline(c)));
        idx++;
      }
      blocks.push({ kind: 'table', headers, rows });
      continue;
    }

    // Blockquote
    if (trimmed.startsWith('>')) {
      const quoteLines = [];
      while (idx < lines.length && lines[idx].trim().startsWith('>')) {
        quoteLines.push(lines[idx].trim().replace(/^>\s?/, ''));
        idx++;
      }
      blocks.push({
        kind: 'blockquote',
        blocks: parseBlocks(quoteLines),
      });
      continue;
    }

    // List (unordered or ordered)
    const ulMatch = line.match(/^(\s*)[-*•]\s+(.+)$/);
    const olMatch = line.match(/^(\s*)\d+\.\s+(.+)$/);
    if (ulMatch || olMatch) {
      const ordered = Boolean(olMatch);
      const baseIndent = (ulMatch ?? olMatch)[1].length;
      const items = [];

      while (idx < lines.length) {
        const cur = lines[idx];
        const m = ordered
          ? cur.match(/^(\s*)\d+\.\s+(.+)$/)
          : cur.match(/^(\s*)[-*•]\s+(.+)$/);
        if (!m || m[1].length < baseIndent) break;

        if (m[1].length > baseIndent && items.length > 0) {
          // Nested sub-bullet appended to previous item cleanly
          items[items.length - 1].subItems.push(parseInline(m[2].trim()));
          idx++;
          continue;
        }

        const itemLines = [m[2].trim()];
        const nestedCode = [];
        idx++;

        // Consume indented continuation lines or indented code block inside list item
        while (idx < lines.length) {
          const nxt = lines[idx];
          if (nxt.trim() === '') {
            // Check if next non-empty line is deeply indented continuation
            let look = idx + 1;
            while (look < lines.length && lines[look].trim() === '') look++;
            if (look < lines.length && /^\s{2,}/.test(lines[look]) && !/^\s{0,1}[-*•\d]/.test(lines[look])) {
              idx++;
              continue;
            }
            break;
          }
          if (/^\s{2,}(`{3,}|~{3,})/.test(nxt)) {
            const parsedSub = parseBlocks(lines.slice(idx));
            // Extract just one fenced block cleanly
            const fMatch = nxt.match(/^\s*(`{3,}|~{3,})(.*)$/);
            const fence = fMatch[1];
            const rawLang = (fMatch[2].trim().split(/\s+/)[0] ?? '').toLowerCase();
            const closeRe = new RegExp(`^\\s*${fence[0]}{${fence.length},}\\s*$`);
            const cLines = [];
            idx++;
            while (idx < lines.length && !closeRe.test(lines[idx])) {
              cLines.push(lines[idx].replace(/^\s{2,3}/, ''));
              idx++;
            }
            if (idx < lines.length) idx++;
            const code = cLines.join('\n');
            const isAsciiDiagram = DIAGRAM_LANGS.has(rawLang) && BOX_DRAWING_RE.test(code);
            const effectiveLang = rawLang || (isAsciiDiagram ? 'text' : 'rust');
            nestedCode.push({
              kind: 'code',
              lang: effectiveLang,
              code,
              isAsciiDiagram,
              isCompileFail: code.includes('❌') || /LỖI/i.test(code),
              runnable: !isAsciiDiagram && effectiveLang === 'rust' && /\b(fn|let|println!)/.test(code),
            });
            void parsedSub;
            continue;
          }
          if (/^\s*[-*•]\s+/.test(nxt) || /^\s*\d+\.\s+/.test(nxt) || isSpecialBlockStart(lines, idx)) {
            break;
          }
          if (/^\s{2,}\S/.test(nxt)) {
            itemLines.push(nxt.trim());
            idx++;
          } else {
            break;
          }
        }

        items.push({
          spans: parseInline(itemLines.join(' ')),
          subItems: [],
          blocks: nestedCode,
        });
      }

      blocks.push({ kind: 'list', ordered, items });
      continue;
    }

    // Paragraph
    const paraLines = [];
    while (idx < lines.length && !isSpecialBlockStart(lines, idx)) {
      paraLines.push(lines[idx].trim());
      idx++;
    }
    if (paraLines.length > 0) {
      blocks.push({
        kind: 'paragraph',
        spans: parseInline(paraLines.join(' ')),
      });
    } else {
      idx++;
    }
  }

  return blocks;
}

// ---------------------------------------------------------------------------
// Section Classification & Metadata Extraction
// ---------------------------------------------------------------------------

function classifySectionKind(title) {
  const lower = title.toLowerCase();
  if (lower.includes('giới thiệu') || lower.includes('mục tiêu')) return 'intro';
  if (lower.includes('hình tượng') || lower.includes('đời sống') || lower.includes('analogy'))
    return 'analogy';
  if (
    lower.includes('bảng tra cứu lỗi') ||
    lower.includes('lỗi biên dịch') ||
    lower.includes('compiler error')
  )
    return 'errors';
  if (lower.includes('tóm tắt') || lower.includes('bài tập')) return 'exercises';
  if (
    lower.includes('mã nguồn minh họa') ||
    lower.includes('mã nguồn minh hoạ') ||
    lower.includes('idiomatic') ||
    lower.includes('xây dựng')
  )
    return 'code';
  if (
    lower.includes('khái niệm') ||
    lower.includes('cơ chế') ||
    lower.includes('bất biến') ||
    lower.includes('mô hình dữ liệu') ||
    lower.includes('kiểm chứng')
  )
    return 'mechanics';
  return 'other';
}

function diagramKindForChapter(num, id) {
  if (id === 'phu-luc-a') return 'iterator-fp';
  if ((num >= 1 && num <= 5) || num === 25 || num === 26 || num === 37 || num === 64 || num === 66 || num === 67 || num === 74 || (num >= 79 && num <= 81)) {
    return 'memory-stack-heap';
  }
  if (num === 6 || num === 27 || num === 38 || num === 39) return 'ownership-move';
  if (num === 7 || num === 15 || num === 28 || num === 30) return 'borrow-checker';
  if (num === 8 || num === 9 || num === 12 || (num >= 21 && num <= 24) || num === 29) return 'lifetimes-nll';
  if (num === 10 || num === 11 || num === 13 || num === 14 || (num >= 16 && num <= 20) || num === 58 || num === 60) {
    return 'iterator-fp';
  }
  if ((num >= 43 && num <= 47) || num === 56 || (num >= 86 && num <= 124)) return 'agent-pure-core';
  if (num === 125 || num === 128) return 'async-actor-system';
  if (num === 126) return 'iterator-fp';
  if (num === 127) return 'agent-pure-core';
  if (num === 129) return 'ownership-move';
  if (num === 130 || num === 131 || num === 133 || num === 134) return 'agent-pure-core';
  if (num === 132) return 'async-actor-system';
  return 'async-actor-system';
}

function stageForTopic(topicId) {
  if (topicId <= 5) return 1;
  if (topicId <= 21) return 2;
  return 3;
}

const CAPSTONE_NUMS = new Set([36, 47, 54, 85, 91, 97, 104, 105, 112, 120, 124, 133]);

function texToReadable(tex) {
  return String(tex ?? '')
    .replace(/\\(?:text|mathrm|textbf|mathit|mathsf|mathbf)\{([^}]*)\}/g, '$1')
    .replace(/\\mathcal\{O\}/g, 'O')
    .replace(/\\mathbb\{([A-Z])\}/g, '$1')
    .replace(/\\approx/g, '≈')
    .replace(/\\le(?:q)?/g, '≤')
    .replace(/\\ge(?:q)?/g, '≥')
    .replace(/\\ne(?:q)?/g, '≠')
    .replace(/\\times/g, '×')
    .replace(/\\cdot/g, '·')
    .replace(/\\leftrightarrow/g, '↔')
    .replace(/\\(?:to|rightarrow)/g, '→')
    .replace(/\\leftarrow/g, '←')
    .replace(/\\in/g, '∈')
    .replace(/\\notin/g, '∉')
    .replace(/\\sum/g, '∑')
    .replace(/\\prod/g, '∏')
    .replace(/\\infty/g, '∞')
    .replace(/\\alpha/g, 'α')
    .replace(/\\beta/g, 'β')
    .replace(/\\gamma/g, 'γ')
    .replace(/\\theta/g, 'θ')
    .replace(/\\lambda/g, 'λ')
    .replace(/\\mu/g, 'μ')
    .replace(/\\sigma/g, 'σ')
    .replace(/\\pm/g, '±')
    .replace(/\\log/g, 'log')
    .replace(/\\frac\{([^}]*)\}\{([^}]*)\}/g, '($1)/($2)')
    .replace(/\\sqrt\{([^}]*)\}/g, 'sqrt($1)')
    .replace(/\^2\b/g, '²')
    .replace(/\^3\b/g, '³')
    .replace(/\^\{([^}]*)\}/g, '^$1')
    .replace(/_\{([^}]*)\}/g, '_$1')
    .replace(/\\([a-zA-Z]+)/g, '$1')
    .replace(/[{}]/g, '')
    .replace(/\s+/g, ' ')
    .trim();
}

function sanitizeEnSte100(text) {
  return text
    .replace(/\bParadigms\b/g, 'Models')
    .replace(/\bparadigms\b/g, 'models')
    .replace(/\bParadigm\b/g, 'Model')
    .replace(/\bparadigm\b/g, 'model')
    .replace(/\bUtilize\b/g, 'Use')
    .replace(/\butilize\b/g, 'use')
    .replace(/\bLeverage\b/g, 'Use')
    .replace(/\bleverage\b/g, 'use')
    .replace(/\bFacilitate\b/g, 'Help')
    .replace(/\bfacilitate\b/g, 'help')
    .replace(/\bEnsure\b/g, 'Make sure')
    .replace(/\bensure\b/g, 'make sure')
    .replace(/\bSeamless\b/g, 'Direct')
    .replace(/\bseamless\b/g, 'direct')
    .replace(/\bRobust\b/g, 'Reliable')
    .replace(/\brobust\b/g, 'reliable');
}

function finalizeSentence(s) {
  const trimmed = s.trim().replace(/[,:;—–-]+$/, '').trim();
  if (!trimmed) return '';
  return /[.!?]$/.test(trimmed) ? trimmed : `${trimmed}.`;
}

function summarizeSteSentence(text, maxWords = 28) {
  const clean = stripMarkdown(text)
    .replace(/…+/g, '.')
    .replace(/\.{2,}/g, '.')
    .replace(/\s+([:;,.)!?])(?=\s|$)/g, '$1')
    .replace(/\s+/g, ' ')
    .trim();
  if (!clean) return '';

  const sentences = clean.split(/(?<=[.!?])\s+/).filter(Boolean);
  const first = sentences[0] ?? clean;
  if (first.split(' ').length <= maxWords) {
    return finalizeSentence(first);
  }

  const withoutParens = first.replace(/\s*\([^)]{8,}\)/g, '').replace(/\s+/g, ' ').trim();
  if (withoutParens.split(' ').length <= maxWords) {
    return finalizeSentence(withoutParens);
  }

  const words = withoutParens.split(' ');
  const prefix = words.slice(0, maxWords).join(' ');
  const clauseMatch = prefix.match(/^(.{20,}?)(?:[;:—–]|,\s+)(?=[^;:—–,]+$)/);
  if (clauseMatch && clauseMatch[1].split(' ').length >= 6) {
    return finalizeSentence(clauseMatch[1]);
  }
  return finalizeSentence(prefix);
}

function truncateWords(text, maxWords = 24) {
  return summarizeSteSentence(text, maxWords);
}

function collectObjectivesList(introSections) {
  for (const sec of introSections) {
    // Check if there is a list after a paragraph/heading mentioning "Mục tiêu"
    let sawGoalHint = false;
    let firstList = null;
    for (const blk of sec.blocks) {
      if (blk.kind === 'heading' || blk.kind === 'paragraph') {
        const plain = spansToPlain(blk.spans).toLowerCase();
        if (plain.includes('mục tiêu') || plain.includes('sau chương này') || plain.includes('bạn có thể')) {
          sawGoalHint = true;
        }
      } else if (blk.kind === 'list') {
        if (!firstList) firstList = blk;
        if (sawGoalHint) return blk;
      }
    }
    if (firstList) return firstList;
  }
  return null;
}

function buildSte100Summary(meta, sections, errorRows) {
  const viPoints = [];
  const introSecs = sections.filter((s) => s.kind === 'intro');
  const objList = collectObjectivesList(introSecs);
  if (objList) {
    for (const item of objList.items) {
      if (viPoints.length >= 3) break;
      const plain = spansToPlain(item.spans);
      if (plain.length > 12) viPoints.push(summarizeSteSentence(plain, 28));
    }
  }

  if (viPoints.length < 2) {
    for (const sec of sections) {
      if (sec.kind === 'exercises' || sec.kind === 'errors') continue;
      for (const blk of sec.blocks) {
        if (viPoints.length >= 3) break;
        if (blk.kind === 'paragraph') {
          const plain = spansToPlain(blk.spans);
          if (plain.length > 24 && !/^(lưu ý|note|tip)/i.test(plain)) {
            const summaryLine = summarizeSteSentence(plain, 26);
            if (summaryLine && !viPoints.includes(summaryLine)) {
              viPoints.push(summaryLine);
            }
          }
        }
      }
      if (viPoints.length >= 3) break;
    }
  }

  if (viPoints.length === 0) {
    viPoints.push(summarizeSteSentence(`${meta.titleVi}: nắm vững cơ chế và chạy mẫu kiểm chứng.`, 26));
  }
  if (meta.cargoCmd) {
    viPoints.push(`Chạy \`${meta.cargoCmd}\` trong thư mục \`code/\` để kiểm chứng.`);
  }
  if (errorRows.length > 0) {
    const codes = errorRows.slice(0, 3).map((e) => e.code).join(', ');
    viPoints.push(`Kiểm tra các mã lỗi \`rustc\` trọng tâm: ${codes}.`);
  }

  const enPoints = [
    sanitizeEnSte100(summarizeSteSentence(`Goal: Master ${meta.titleEn}.`, 24)),
    meta.cargoCmd
      ? `Run \`${meta.cargoCmd}\` inside \`code/\` to execute the verified example.`
      : `Inspect every code block directly inside the Rust Lab.`,
    errorRows.length > 0
      ? `Watch for compiler errors: ${errorRows.slice(0, 4).map((e) => e.code).join(', ')}.`
      : `Use \`cargo test\` to prove invariants instead of guessing.`,
  ];

  return { vi: viPoints.slice(0, 5), en: enPoints };
}

function extractObjectives(sections) {
  const introSecs = sections.filter((s) => s.kind === 'intro');
  const objList = collectObjectivesList(introSecs);
  if (!objList) return [];
  return objList.items
    .map((item) => spansToPlain(item.spans))
    .filter(Boolean)
    .slice(0, 5)
    .map((t) => truncateWords(t, 28));
}

function spansToPlain(spans) {
  return stripMarkdown(
    spans
      .map((sp) => {
        if (sp.kind === 'br') return ' ';
        if (sp.kind === 'math') return texToReadable(sp.tex);
        if (sp.kind === 'code') return `\`${sp.text}\``;
        return sp.text ?? '';
      })
      .join(''),
  );
}

function extractChapterErrors(sections, chapterId) {
  const found = [];
  const seen = new Set();

  for (const sec of sections) {
    for (const blk of sec.blocks) {
      if (blk.kind !== 'table') continue;
      for (const row of blk.rows) {
        if (row.length < 3) continue;
        const c0 = spansToPlain(row[0]);
        const codeMatch = c0.match(/\b(E0\d{3})\b/);
        if (!codeMatch) continue;
        const code = codeMatch[1];
        if (seen.has(code)) continue;
        seen.add(code);
        found.push({
          code,
          sample: row.length >= 4 ? spansToPlain(row[1]) : '',
          cause: spansToPlain(row.length >= 4 ? row[2] : row[1]),
          fix: spansToPlain(row.length >= 4 ? row[3] : row[2]),
          chapterId,
        });
      }
    }
  }
  return found;
}

// ---------------------------------------------------------------------------
// Parse SUMMARY.md, Cargo.toml, GLOSSARY.md, and all chapters
// ---------------------------------------------------------------------------

const summaryMd = readFileSync(join(REPO_ROOT, 'SUMMARY.md'), 'utf8');
const cargoToml = readFileSync(join(REPO_ROOT, 'code/Cargo.toml'), 'utf8');
const glossaryMd = readFileSync(join(REPO_ROOT, 'GLOSSARY.md'), 'utf8');

const workspaceMembers = Array.from(
  cargoToml
    .split('members')[1]
    .split(']')[0]
    .matchAll(/"([^"]+)"/g),
).map((m) => m[1]);

const memberSet = new Set(workspaceMembers);

function readCrateSource(crateName) {
  if (!crateName || !memberSet.has(crateName)) return null;
  const mainPath = join(REPO_ROOT, 'code', crateName, 'src/main.rs');
  const libPath = join(REPO_ROOT, 'code', crateName, 'src/lib.rs');
  if (existsSync(mainPath)) {
    return {
      name: crateName,
      path: `code/${crateName}/src/main.rs`,
      source: readFileSync(mainPath, 'utf8'),
    };
  }
  if (existsSync(libPath)) {
    return {
      name: crateName,
      path: `code/${crateName}/src/lib.rs`,
      source: readFileSync(libPath, 'utf8'),
    };
  }
  return null;
}

const topics = [];
const chapters = [];
let currentTopic = null;

const summaryLines = summaryMd.split('\n');
for (let i = 0; i < summaryLines.length; i++) {
  const line = summaryLines[i];
  const topicMatch = line.match(/^#\s+Chủ đề\s+(\d+):\s+(.+?)(?:\s+—\s+Chương.*)?$/);
  if (topicMatch) {
    const topicId = Number(topicMatch[1]);
    const titleParts = splitBilingualTitle(topicMatch[2].replace(/\s+—\s+Chương.*$/, '').trim());
    let description = '';
    for (let j = i + 1; j < Math.min(summaryLines.length, i + 5); j++) {
      const cMatch = summaryLines[j].match(/^<!--\s*(.+?)\s*-->$/);
      if (cMatch) {
        description = cMatch[1].trim();
        break;
      }
    }
    currentTopic = {
      id: topicId,
      code: String(topicId).padStart(2, '0'),
      stage: stageForTopic(topicId),
      titleVi: titleParts.vi,
      titleEn: titleParts.en,
      description,
      chapterIds: [],
    };
    topics.push(currentTopic);
    continue;
  }

  const chapMatch = line.match(/^-\s+\[Chương\s+(\d+):\s+([^\]]+)\]\((chuong_\d+\.md)\)/);
  if (chapMatch && currentTopic) {
    const num = Number(chapMatch[1]);
    const id = num < 100 ? `ch${String(num).padStart(2, '0')}` : `ch${num}`;
    const file = chapMatch[3];
    const parsedTitle = splitBilingualTitle(chapMatch[2]);
    const shortRaw = parsedTitle.vi.split(/[—:]/)[0].trim();
    const crateName = memberSet.has(id) ? id : null;
    currentTopic.chapterIds.push(id);

    chapters.push({
      id,
      number: num,
      file,
      topicId: currentTopic.id,
      stage: currentTopic.stage,
      titleVi: parsedTitle.vi,
      titleEn: parsedTitle.en,
      shortTitle: shortRaw.length > 36 ? `${shortRaw.slice(0, 34)}…` : shortRaw,
      isCapstone: CAPSTONE_NUMS.has(num),
      isAppendix: false,
      diagramKind: diagramKindForChapter(num, id),
      crateName,
      cargoCmd: crateName ? `cargo run -p ${crateName}` : null,
      testCmd: crateName ? `cargo test -p ${crateName}` : null,
    });
  }
}

// Add Appendix A (Fantasy Land)
const appendixMeta = {
  id: 'phu-luc-a',
  number: chapters.length + 1,
  file: 'PHU_LUC_A_FANTASY_LAND.md',
  topicId: 3,
  stage: 1,
  titleVi: 'Phụ lục A: Bản đồ đầy đủ 24 Cấu trúc Đại số Fantasy Land trong Rust',
  titleEn: 'Appendix A: All 24 Fantasy Land Algebraic Structures in Rust',
  shortTitle: 'Phụ lục A: Fantasy Land',
  isCapstone: false,
  isAppendix: true,
  diagramKind: 'iterator-fp',
  crateName: memberSet.has('phu_luc_a') ? 'phu_luc_a' : null,
  cargoCmd: 'cargo run -p phu_luc_a',
  testCmd: 'cargo test -p phu_luc_a',
};
const topic3 = topics.find((t) => t.id === 3);
if (topic3) topic3.chapterIds.push('phu-luc-a');
chapters.push(appendixMeta);

// Map companion crates
const COMPANIONS = {
  ch16: ['ch16_mo_rong'],
  ch23: ['ch23_macros'],
  ch24: ['ch24_macros'],
  ch47: ['ch47_cli_prod'],
  ch49: ['ch49_tokio_prod'],
  ch61: ['ch61_axum'],
  ch80: ['ch80_simd_bench'],
};

const globalErrorsMap = new Map();
const chapterMetaOut = [];

for (const meta of chapters) {
  const mdPath = join(REPO_ROOT, meta.file);
  const rawMd = readFileSync(mdPath, 'utf8').replace(/\r\n/g, '\n');
  const lines = rawMd.split('\n');

  // Split by top-level H1 + H2 sections
  let h1 = meta.titleVi;
  const sections = [];
  let preambleLines = [];
  let curSection = null;
  let inFence = null;

  for (const line of lines) {
    const fOpen = line.match(/^\s*(`{3,}|~{3,})/);
    if (inFence) {
      const closeRe = new RegExp(`^\\s*${inFence[0]}{${inFence.length},}\\s*$`);
      if (closeRe.test(line)) inFence = null;
      if (curSection) curSection.rawLines.push(line);
      else preambleLines.push(line);
      continue;
    } else if (fOpen) {
      inFence = fOpen[1];
      if (curSection) curSection.rawLines.push(line);
      else preambleLines.push(line);
      continue;
    }

    if (line.startsWith('# ') && h1 === meta.titleVi) {
      h1 = line.slice(2).trim();
      continue;
    }

    if (line.startsWith('## ')) {
      if (curSection) {
        sections.push(curSection);
      } else if (preambleLines.some((l) => l.trim() !== '' && l.trim() !== '---')) {
        sections.push({
          id: `${meta.id}-preamble`,
          title: 'Tổng quan & Quy ước',
          kind: 'intro',
          rawLines: preambleLines,
        });
      }
      const secTitle = line.slice(3).trim();
      curSection = {
        id: `${meta.id}-s${sections.length + 1}`,
        title: secTitle,
        kind: classifySectionKind(secTitle),
        rawLines: [],
      };
      continue;
    }

    if (curSection) curSection.rawLines.push(line);
    else preambleLines.push(line);
  }
  if (curSection) sections.push(curSection);

  const parsedSections = sections.map((sec, idx) => ({
    id: `${meta.id}-s${idx + 1}`,
    title: sec.title,
    kind: sec.kind,
    blocks: parseBlocks(sec.rawLines),
  }));

  const errorRows = extractChapterErrors(parsedSections, meta.id);
  for (const er of errorRows) {
    const existing = globalErrorsMap.get(er.code);
    if (!existing) {
      globalErrorsMap.set(er.code, {
        code: er.code,
        sample: er.sample,
        cause: er.cause,
        fix: er.fix,
        chapters: [meta.id],
      });
    } else {
      if (!existing.chapters.includes(meta.id)) existing.chapters.push(meta.id);
    }
  }

  // Also scan prose for any E0xxx references to attach chapter index
  const allCodeMatches = rawMd.match(/\bE0\d{3}\b/g) ?? [];
  const allErrorCodes = Array.from(new Set(allCodeMatches)).sort();
  for (const code of allErrorCodes) {
    if (!globalErrorsMap.has(code)) {
      globalErrorsMap.set(code, {
        code,
        sample: '',
        cause: `Mã lỗi biên dịch rustc ${code} xuất hiện trong ${meta.shortTitle}.`,
        fix: `Xem hướng dẫn chi tiết ở ${meta.shortTitle} hoặc chạy \`rustc --explain ${code}\`.`,
        chapters: [meta.id],
      });
    } else {
      const rec = globalErrorsMap.get(code);
      if (!rec.chapters.includes(meta.id)) rec.chapters.push(meta.id);
    }
  }

  const objectives = extractObjectives(parsedSections);
  const ste100Summary = buildSte100Summary(meta, parsedSections, errorRows);

  const primaryCrate = readCrateSource(meta.crateName);
  const companionCrates = (COMPANIONS[meta.id] ?? [])
    .map((name) => readCrateSource(name))
    .filter(Boolean);

  const fullChapter = {
    ...meta,
    h1,
    objectives,
    errorCodes: allErrorCodes,
    ste100Summary,
    sections: parsedSections,
    crateSource: primaryCrate?.source ?? null,
    cratePath: primaryCrate?.path ?? null,
    companionCrates,
  };

  writeFileSync(
    join(CHAPTERS_OUT_DIR, `${meta.id}.json`),
    JSON.stringify(fullChapter),
    'utf8',
  );

  chapterMetaOut.push({
    id: meta.id,
    number: meta.number,
    topicId: meta.topicId,
    stage: meta.stage,
    titleVi: meta.titleVi,
    titleEn: meta.titleEn,
    shortTitle: meta.shortTitle,
    isCapstone: meta.isCapstone,
    isAppendix: meta.isAppendix,
    diagramKind: meta.diagramKind,
    crateName: meta.crateName,
    cargoCmd: meta.cargoCmd,
    testCmd: meta.testCmd,
    errorCodes: allErrorCodes,
    sectionTitles: parsedSections.map((s) => s.title),
  });
}

// ---------------------------------------------------------------------------
// Parse GLOSSARY.md
// ---------------------------------------------------------------------------

const glossaryEntries = [];
const glossarySecs = glossaryMd.split(/(?=^##\s+)/m);
let termIdx = 0;

for (const sec of glossarySecs) {
  const secLines = sec.split('\n');
  const head = secLines[0] ?? '';
  const numMatch = head.match(/^##\s+(\d+)\.\s+(.+)$/);
  if (!numMatch) continue;
  const secNum = Number(numMatch[1]);
  if (secNum === 22) continue; // Old-to-new identifier rename table handled separately
  const category = numMatch[2].trim();

  for (let i = 0; i < secLines.length; i++) {
    const l = secLines[i];
    if (!l.startsWith('|')) continue;
    if (l.startsWith('|---') || l.startsWith('| Tiếng Việt')) continue;
    const cols = splitTableRow(l);
    if (cols.length < 2) continue;
    const vi = stripMarkdown(cols[0]);
    const en = stripMarkdown(cols[1]);
    const note = cols[2] ? stripMarkdown(cols[2]) : '';
    if (!vi || !en) continue;
    termIdx++;
    glossaryEntries.push({
      id: `term-${termIdx}`,
      section: secNum,
      category,
      vi,
      en,
      note,
    });
  }
}

const rustcErrors = Array.from(globalErrorsMap.values()).sort((a, b) =>
  a.code.localeCompare(b.code),
);

const metaJson = {
  generatedAt: new Date().toISOString(),
  stats: {
    chapters: chapterMetaOut.filter((c) => !c.isAppendix).length,
    topics: topics.length,
    crates: workspaceMembers.length,
    glossaryTerms: glossaryEntries.length,
    rustcErrors: rustcErrors.length,
    testsCount: 4410,
  },
  topics,
  chapters: chapterMetaOut,
};

writeFileSync(join(GENERATED_DIR, 'meta.json'), JSON.stringify(metaJson), 'utf8');
writeFileSync(
  join(GENERATED_DIR, 'glossary.json'),
  JSON.stringify({
    terms: glossaryEntries,
    rustcErrors,
  }),
  'utf8',
);

// Build sitemap.xml
const siteUrl = (process.env.SITE_URL || 'https://vnknowledge2014.github.io/learn-rs').replace(/\/$/, '');
const sitemapUrls = [
  `${siteUrl}/`,
  `${siteUrl}/#/roadmap`,
  `${siteUrl}/#/hub`,
  `${siteUrl}/#/sandbox`,
  `${siteUrl}/#/reference`,
  `${siteUrl}/#/progress`,
  ...chapterMetaOut.map((c) => `${siteUrl}/#/chapter/${c.id}/1`),
];
const sitemapXml = `<?xml version="1.0" encoding="UTF-8"?>
<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">
${sitemapUrls.map((u) => `  <url><loc>${u}</loc></url>`).join('\n')}
</urlset>
`;
writeFileSync(join(WEB_ROOT, 'public/sitemap.xml'), sitemapXml, 'utf8');

// Build llms.txt index for LLM agents and search crawlers
const topicIndexLines = topics.map(
  (t) => `- ${t.code}: ${t.titleVi} / ${t.titleEn} (${t.chapterIds.length} chapters)`,
);
const chapterIndexLines = chapterMetaOut.map(
  (c) =>
    `- [${c.id}](${siteUrl}/#/chapter/${c.id}/1): ${c.titleVi} | EN: ${c.titleEn}${c.cargoCmd ? ` | Run: \`${c.cargoCmd}\`` : ''}`,
);
const llmsTxt = `# learn-rs — SOTA Interactive Rust 2024 Curriculum

> Vietnamese & English Rust 2024 systems, concurrency, OS/DBMS, networking, Web/AI, GAP v1.5.0 & agent harness curriculum (${metaJson.stats.chapters} chapters + Appendix A, ${topics.length} topics, ${workspaceMembers.length} pure-std Cargo crates, ${metaJson.stats.testsCount} unit tests, browser WASM rustc lab, isometric diagrams, 3D hardware teardowns, and ${glossaryEntries.length} glossary terms).

## Core Entrypoints
- Home & Reader: ${siteUrl}/
- Learning Roadmap (Tracks A–H): ${siteUrl}/#/roadmap
- Simulation Hub & 3D Teardowns: ${siteUrl}/#/hub
- WASM Rust 2024 Sandbox: ${siteUrl}/#/sandbox
- Glossary & rustc Error Reference: ${siteUrl}/#/reference
- Progress & Quiz Inspector: ${siteUrl}/#/progress
- Agent Skill Pack (agentskills.io ZIP): ${siteUrl}/learn-rs-skill.zip

## Topics (${topics.length})
${topicIndexLines.join('\n')}

## Chapters (${chapterMetaOut.length})
${chapterIndexLines.join('\n')}
`;
writeFileSync(join(WEB_ROOT, 'public/llms.txt'), llmsTxt, 'utf8');

// Package deterministic single-entry Store ZIP for `skills/learn-rs/SKILL.md`
function crc32(buf) {
  let c = 0xffffffff;
  for (let i = 0; i < buf.length; i++) {
    c ^= buf[i];
    for (let b = 0; b < 8; b++) {
      c = c & 1 ? 0xedb88320 ^ (c >>> 1) : c >>> 1;
    }
  }
  return (c ^ 0xffffffff) >>> 0;
}

function buildSingleFileZip(entryName, contentBuf) {
  const nameBuf = Buffer.from(entryName, 'utf8');
  const sum = crc32(contentBuf);
  const dosTime = 0x0000;
  const dosDate = 0x5421; // 2022-01-01 fixed timestamp for reproducible builds
  const lfh = Buffer.alloc(30 + nameBuf.length);
  lfh.writeUInt32LE(0x04034b50, 0);
  lfh.writeUInt16LE(20, 4);
  lfh.writeUInt16LE(0x0800, 6);
  lfh.writeUInt16LE(0, 8);
  lfh.writeUInt16LE(dosTime, 10);
  lfh.writeUInt16LE(dosDate, 12);
  lfh.writeUInt32LE(sum, 14);
  lfh.writeUInt32LE(contentBuf.length, 18);
  lfh.writeUInt32LE(contentBuf.length, 22);
  lfh.writeUInt16LE(nameBuf.length, 26);
  lfh.writeUInt16LE(0, 28);
  nameBuf.copy(lfh, 30);

  const cdh = Buffer.alloc(46 + nameBuf.length);
  cdh.writeUInt32LE(0x02014b50, 0);
  cdh.writeUInt16LE(20, 4);
  cdh.writeUInt16LE(20, 6);
  cdh.writeUInt16LE(0x0800, 8);
  cdh.writeUInt16LE(0, 10);
  cdh.writeUInt16LE(dosTime, 12);
  cdh.writeUInt16LE(dosDate, 14);
  cdh.writeUInt32LE(sum, 16);
  cdh.writeUInt32LE(contentBuf.length, 20);
  cdh.writeUInt32LE(contentBuf.length, 24);
  cdh.writeUInt16LE(nameBuf.length, 28);
  cdh.writeUInt16LE(0, 30);
  cdh.writeUInt16LE(0, 32);
  cdh.writeUInt16LE(0, 34);
  cdh.writeUInt16LE(0, 36);
  cdh.writeUInt32LE(0, 38);
  cdh.writeUInt32LE(0, 42);
  nameBuf.copy(cdh, 46);

  const eocd = Buffer.alloc(22);
  eocd.writeUInt32LE(0x06054b50, 0);
  eocd.writeUInt16LE(0, 4);
  eocd.writeUInt16LE(0, 6);
  eocd.writeUInt16LE(1, 8);
  eocd.writeUInt16LE(1, 10);
  eocd.writeUInt32LE(cdh.length, 12);
  eocd.writeUInt32LE(lfh.length + contentBuf.length, 16);
  eocd.writeUInt16LE(0, 20);

  return Buffer.concat([lfh, contentBuf, cdh, eocd]);
}

const skillMdPath = join(REPO_ROOT, 'skills/learn-rs/SKILL.md');
if (existsSync(skillMdPath)) {
  const skillBytes = readFileSync(skillMdPath);
  const zipBytes = buildSingleFileZip('learn-rs/SKILL.md', skillBytes);
  writeFileSync(join(WEB_ROOT, 'public/learn-rs-skill.zip'), zipBytes);
}

console.log(
  `Built content: ${metaJson.stats.chapters} chapters (+ Appendix A), ${topics.length} topics, ${workspaceMembers.length} crates, ${glossaryEntries.length} glossary terms, ${rustcErrors.length} rustc error codes.`,
);
