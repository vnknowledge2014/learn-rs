import { REPO_STATS, STAGES, TOPICS, TRACKS } from '../../curriculum/meta';
import type { SkillDefinition } from '../types';

export function buildSitemapText(): string {
  const lines: string[] = [
    '# Rust Masterclass Lab — Live Sitemap & Curriculum Index',
    'Routes: `#/chapter/<chId>/<section>`, `#/quiz/<quizId>`, `#/roadmap`, `#/hub`, `#/sandbox`, `#/reference`, `#/progress`',
    `Stats: ${REPO_STATS.chapters} chapters (+ Appendix A), ${REPO_STATS.topics} topics, ${REPO_STATS.crates} crates, ${REPO_STATS.glossaryTerms} glossary terms, ${REPO_STATS.rustcErrors} rustc errors, ${REPO_STATS.testsCount} workspace tests.`,
    '',
    '3 Stages:',
    ...STAGES.map((s) => `- ${s.code}: ${s.title.en} (${s.chapterRange})`),
    '',
    '8 Career Tracks (A–H):',
    ...TRACKS.map((t) => `- ${t.code}: ${t.title.en} | Capstone: ${t.capstoneId} | Prereq: ${t.prerequisites.en}`),
    '',
    `${REPO_STATS.topics} Topics:`,
    ...TOPICS.map(
      (t) =>
        `- Topic ${t.code} (Stage ${t.stage}): ${t.titleEn} / ${t.titleVi} | Chapters: ${t.chapterIds[0]}..${t.chapterIds[t.chapterIds.length - 1]}`,
    ),
    '',
    '5 Anti-Burnout Guardrails: (1) Complete Ch 01–30 sequentially; (2) Read rustc codes (E0382/E0502/E0597) before guessing; (3) Use .clone() first, optimize lifetimes later; (4) Pick ONE Track A–H at a time; (5) Verify with `cargo test -p chNN`.',
  ];
  return lines.join('\n');
}

const SITEMAP_TEXT = buildSitemapText();

export const SITE_KNOWLEDGE_SKILL: SkillDefinition = {
  id: 'site-curriculum',
  name: 'site-curriculum',
  source: `learn-rs Master Curriculum (${REPO_STATS.chapters} Chapters · ${REPO_STATS.topics} Topics · 8 Tracks · ${REPO_STATS.crates} Crates)`,
  description: {
    en: `Complete live sitemap covering ${REPO_STATS.chapters} chapters + Appendix A, ${REPO_STATS.topics} topics, 8 tracks (A–H), 6 quizzes, ${REPO_STATS.glossaryTerms} glossary terms, and ${REPO_STATS.rustcErrors} rustc error codes.`,
    vi: `Sơ đồ toàn bộ giáo trình gồm ${REPO_STATS.chapters} chương + Phụ lục A, ${REPO_STATS.topics} chủ đề, 8 nhánh nghề (A–H), 6 bài kiểm tra, ${REPO_STATS.glossaryTerms} thuật ngữ và ${REPO_STATS.rustcErrors} lỗi rustc.`,
  },
  triggers: [],
  alwaysAttach: true,
  compactSummary: [
    '[Skill: site-curriculum]',
    `Routes: #/chapter/<ch01..ch${REPO_STATS.chapters}|phu-luc-a>/1, #/quiz/quiz-foundations..quiz-frontier, #/roadmap, #/hub, #/sandbox, #/reference, #/progress.`,
    `Pedagogy: Stage I (Ch 01–30 + App. A) is mandatory sequential. Stage II (Ch 31–69) and Stage III Tracks A–H (Ch 70–${REPO_STATS.chapters}) branch cleanly by goal.`,
    'Repo invariants (AGENTS.md): RC4 is synchronous; Kerberos rc4-hmac is RFC 4757 (etype 24 exp, des-cbc-crc=1); SOCKS5 is OSI Layer 5 (Leech et al.); PBKDF2 concatenates F_i; HChaCha20 uses state[0..4]||state[12..16]; Ch102 reachable_from uses DFS stack; Ch105 RL penalty weights are positive magnitudes.',
    'ALWAYS verify exact chapter IDs, error codes, or glossary entries via `search_knowledge` or `get_sitemap` before citing.',
  ].join('\n'),
  fullGuide: SITEMAP_TEXT,
};
