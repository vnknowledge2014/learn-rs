import type { ChapterFull, GlossaryBundle, QuizDef } from './types';

const chapterCache = new Map<string, ChapterFull>();
let glossaryPromise: Promise<GlossaryBundle> | null = null;
let quizzesPromise: Promise<QuizDef[]> | null = null;

export function getCachedChapter(id: string): ChapterFull | undefined {
  return chapterCache.get(id);
}

export async function loadChapter(id: string): Promise<ChapterFull | null> {
  const existing = chapterCache.get(id);
  if (existing) return existing;

  // Browser environment: fetch lazy prebuilt chapter JSON
  if (typeof window !== 'undefined' && typeof fetch === 'function') {
    try {
      const res = await fetch(`./content/chapters/${encodeURIComponent(id)}.json`);
      if (!res.ok) return null;
      const data = (await res.json()) as ChapterFull;
      chapterCache.set(id, data);
      return data;
    } catch {
      return null;
    }
  }

  // Node / Vitest fallback: read directly from public/content/chapters
  try {
    const fsMod = 'node:' + 'fs/promises';
    const pathMod = 'node:' + 'path';
    const fs = (await import(/* @vite-ignore */ fsMod)) as {
      readFile: (p: string, enc: string) => Promise<string>;
    };
    const path = (await import(/* @vite-ignore */ pathMod)) as {
      resolve: (...parts: string[]) => string;
    };
    const cwd =
      (globalThis as unknown as { process?: { cwd?: () => string } }).process?.cwd?.() ?? '.';
    const filePath = path.resolve(cwd, 'public/content/chapters', `${id}.json`);
    const raw = await fs.readFile(filePath, 'utf8');
    const data = JSON.parse(raw) as ChapterFull;
    chapterCache.set(id, data);
    return data;
  } catch {
    return null;
  }
}

export async function loadGlossaryAndErrors(): Promise<GlossaryBundle> {
  if (!glossaryPromise) {
    glossaryPromise = import('./generated/glossary.json').then(
      (mod) => mod.default as GlossaryBundle,
    );
  }
  return glossaryPromise;
}

export async function loadQuiz(quizId: string): Promise<QuizDef | null> {
  if (!quizzesPromise) {
    quizzesPromise = import('./quizzes').then((m) => m.QUIZZES);
  }
  const all = await quizzesPromise;
  return all.find((q) => q.id === quizId) ?? null;
}
