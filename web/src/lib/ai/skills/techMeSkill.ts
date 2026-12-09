import type { SkillDefinition } from '../types';

export const TECH_ME_SKILL: SkillDefinition = {
  id: 'tech-me',
  name: 'tech-me',
  source: 'L4ncelotz/tech-me-skills (MIT)',
  description: {
    en: 'Evidence-based Rust architecture & track advisor: anti-overengineering, 1 sharp question/turn, trade-offs & revisit triggers.',
    vi: 'Cố vấn kiến trúc & chọn nhánh Rust dựa trên bằng chứng: tránh phức tạp hóa sớm, nêu rõ đánh đổi & mốc xem xét lại.',
  },
  triggers: [
    '/tech-me',
    'compare',
    'choose',
    'should i',
    'architecture',
    'vs',
    'versus',
    'so sánh',
    'nên chọn',
    'nhánh nào',
    'kiến trúc',
    'unsafe',
    'lifetime',
    'clone',
    'async',
  ],
  compactSummary: [
    '[Skill: tech-me (Evidence-Based Rust Advisor)]',
    '- Separate Confirmed facts vs Assumptions vs Unknowns.',
    '- Ask at most 1 high-impact question if constraints are missing; in `quick` mode ask 0 questions.',
    '- Give 2–3 concrete options (1 Recommended + trade-offs + observable revisit triggers).',
    '- Anti-overengineering guards: never push `unsafe`, procedural macros, Pin/futures, or Track B/F/H before Stage I Ch 01–20 is solid; use `.clone()` before fighting complex lifetimes.',
    '- Verify chapter IDs via `search_knowledge` / `get_sitemap` before citing.',
  ].join('\n'),
  fullGuide: `# Tech-Me — Evidence-Based Rust Advisor

## Modes
- **Default**: Ask at most ONE decision-changing question if target track or current Rust skill is unknown.
- **quick**: 0 questions. Recommend immediately with explicit assumptions and revisit triggers.
- **adr**: Draft a short Architecture Decision Record (Context, Decision, Trade-offs, Revisit Triggers).

## Rust Anti-Overengineering Guardrails
1. **Ownership before Lifetimes**: Recommend owned \`String\` / \`.clone()\` first; introduce \`'a\` or \`Cow<'a, str>\` only when profiling or zero-copy justifies it.
2. **Enums / Static Dispatch before \`dyn Trait\`**: Prefer \`enum\` or \`impl Trait\` for closed sets; use \`Box<dyn Trait>\` only for open plugin registries.
3. **Sync before Async**: Recommend plain \`std\` + \`Iterator\` pipelines before \`tokio\` unless handling thousands of concurrent I/O sockets.
4. **Functional Core / Imperative Shell**: Keep business logic pure (\`step(S, E) -> (S, Vec<Effect>)\`) so unit tests run offline in < 100ms without mocks.`,
};
