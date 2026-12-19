import { describe, expect, it } from 'vitest';
import type { ContentBlock, InlineNode } from './types';
import { CHAPTER_INDEX, QUIZ_INDEX, REPO_STATS, TOPICS, TRACKS } from './meta';
import { loadChapter, loadGlossaryAndErrors, loadQuiz } from './loader';

function collectInlineNodes(blocks: ContentBlock[]): InlineNode[] {
  const out: InlineNode[] = [];
  for (const b of blocks) {
    if (b.kind === 'paragraph' || b.kind === 'heading') {
      out.push(...b.spans);
    } else if (b.kind === 'list') {
      for (const item of b.items) {
        out.push(...item.spans);
        for (const sub of item.subItems) out.push(...sub);
        if (item.blocks.length > 0) out.push(...collectInlineNodes(item.blocks));
      }
    } else if (b.kind === 'blockquote' || b.kind === 'details') {
      out.push(...collectInlineNodes(b.blocks));
    } else if (b.kind === 'table') {
      for (const cell of b.headers) out.push(...cell);
      for (const row of b.rows) {
        for (const cell of row) out.push(...cell);
      }
    }
  }
  return out;
}

describe('Single-source curriculum content pipeline', () => {
  it('exposes full repository statistics, topics, tracks, and quiz metadata', () => {
    expect(REPO_STATS.chapters).toBe(134);
    expect(REPO_STATS.topics).toBe(33);
    expect(REPO_STATS.crates).toBe(142);
    expect(TOPICS).toHaveLength(33);
    expect(CHAPTER_INDEX).toHaveLength(135); // 134 chapters + phu-luc-a
    expect(TRACKS.map((t) => t.id)).toEqual(['A', 'B', 'C', 'D', 'E', 'F', 'G', 'H']);
    expect(QUIZ_INDEX).toHaveLength(6);
  });

  it('loads ch06 with E0382 metadata, 80% STE100 clarity summary, and clean .clone() spacing', async () => {
    const ch06 = await loadChapter('ch06');
    expect(ch06).not.toBeNull();
    expect(ch06?.crateName).toBe('ch06');
    expect(ch06?.errorCodes).toContain('E0382');
    expect(ch06?.ste100Summary.vi.length).toBeGreaterThanOrEqual(2);
    expect(ch06?.ste100Summary.en.length).toBeGreaterThanOrEqual(2);
    expect(ch06?.sections.length).toBeGreaterThan(0);

    const joinedSte = ch06?.ste100Summary.vi.join(' ') ?? '';
    expect(joinedSte).not.toContain('sâu.clone()');
  });

  it('loads Appendix A (phu-luc-a) with companion metadata intact', async () => {
    const appA = await loadChapter('phu-luc-a');
    expect(appA).not.toBeNull();
    expect(appA?.isAppendix).toBe(true);
    expect(appA?.sections.length).toBeGreaterThan(0);
  });

  it('parses glossary tables cleanly without splitting escaped closure pipes and indexes rustc errors', async () => {
    const bundle = await loadGlossaryAndErrors();
    expect(bundle.terms.length).toBeGreaterThanOrEqual(700);
    expect(bundle.rustcErrors.length).toBeGreaterThanOrEqual(50);
    expect(bundle.rustcErrors.some((e) => e.code === 'E0382')).toBe(true);

    const closureTerm = bundle.terms.find(
      (t) => t.en.toLowerCase().includes('closure') || t.note.includes('|x|'),
    );
    expect(closureTerm).toBeDefined();
    expect(bundle.terms.every((t) => t.vi.length > 0 && t.en.length > 0)).toBe(true);
  });

  it('renders build-time KaTeX MathML and rewrites internal chapter links', async () => {
    const sampleChapters = await Promise.all([
      loadChapter('ch01'),
      loadChapter('ch06'),
      loadChapter('ch98'),
      loadChapter('ch101'),
      loadChapter('ch120'),
      loadChapter('ch124'),
      loadChapter('ch130'),
      loadChapter('ch133'),
      loadChapter('ch134'),
    ]);

    const ch130 = sampleChapters[6];
    const ch133 = sampleChapters[7];
    const ch134 = sampleChapters[8];
    expect(ch130?.crateName).toBe('ch130');
    expect(ch133?.crateName).toBe('ch133');
    expect(ch133?.isCapstone).toBe(true);
    expect(ch134?.crateName).toBe('ch134');

    let hasMathMl = false;
    let hasInternalChapterLink = false;

    for (const ch of sampleChapters) {
      if (!ch) continue;
      for (const sec of ch.sections) {
        const blockMath = sec.blocks.some((b) => b.kind === 'math' && b.mathml.includes('<math'));
        if (blockMath) hasMathMl = true;

        const inlines = collectInlineNodes(sec.blocks);
        if (inlines.some((n) => n.kind === 'math' && (n.mathml?.includes('<math') ?? false))) {
          hasMathMl = true;
        }
        if (inlines.some((n) => n.kind === 'link' && (n.href?.startsWith('#/chapter/') ?? false))) {
          hasInternalChapterLink = true;
        }
      }
    }

    expect(hasMathMl).toBe(true);
    expect(hasInternalChapterLink).toBe(true);

    const quiz1 = await loadQuiz(QUIZ_INDEX[0].id);
    expect(quiz1).not.toBeNull();
    expect(quiz1?.id).toBe('quiz-foundations');
    expect(quiz1?.questions.length).toBeGreaterThanOrEqual(3);
  });
});
