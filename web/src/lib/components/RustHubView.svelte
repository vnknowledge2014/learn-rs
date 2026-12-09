<script lang="ts">
  import { TRACKS } from '../curriculum/meta';
  import { ANTI_BURNOUT_RULES, LEARNING_STAGES, RUST_RESOURCES } from '../curriculum/rustResources';
  import type { RustResourceCategory } from '../curriculum/types';
  import { appStore } from '../state/store.svelte';

  let selectedCat = $state<'all' | RustResourceCategory>('all');
  let search = $state('');
  let copiedId = $state<string | null>(null);

  const categories: { id: 'all' | RustResourceCategory; label: { en: string; vi: string } }[] = [
    { id: 'all', label: { en: 'All', vi: 'Tất cả' } },
    { id: 'core', label: { en: 'Core Rust', vi: 'Rust Cốt lõi' } },
    { id: 'fp-types', label: { en: 'FP & Types', vi: 'FP & Kiểu' } },
    { id: 'systems-async', label: { en: 'Systems & Tokio', vi: 'Hệ thống & Tokio' } },
    { id: 'embedded-hw', label: { en: 'Embedded & HW', vi: 'Nhúng & Phần cứng' } },
    { id: 'blockchain-hft', label: { en: 'Web3 & HFT', vi: 'Web3 & HFT' } },
    { id: 'ai-agents', label: { en: 'AI & LLM', vi: 'AI & LLM' } },
    { id: 'security', label: { en: 'Security', vi: 'Bảo mật' } },
  ];

  const filteredResources = $derived(
    RUST_RESOURCES.filter((item) => {
      if (selectedCat !== 'all' && item.category !== selectedCat) return false;
      const q = search.trim().toLowerCase();
      if (!q) return true;
      return (
        item.title.toLowerCase().includes(q) ||
        appStore.t(item.summary).toLowerCase().includes(q) ||
        item.tracks.join(' ').toLowerCase().includes(q)
      );
    }),
  );

  async function copyCmd(id: string, cmd: string) {
    try {
      await navigator.clipboard.writeText(cmd);
      copiedId = id;
      setTimeout(() => {
        if (copiedId === id) copiedId = null;
      }, 1500);
    } catch {
      // ignore
    }
  }
</script>

<section class="hub-page">
  <header class="hub-head">
    <div>
      <h1>
        {appStore.locale === 'vi'
          ? 'Hệ sinh thái Rust Masterclass & 8 Nhánh Chuyên sâu'
          : 'Rust Ecosystem Hub & 8 Specialist Tracks'}
      </h1>
      <p>
        {appStore.locale === 'vi'
          ? 'Lộ trình 7 chặng từ con số 0 tới System Design, nguyên tắc tránh quá tải, ma trận 8 nhánh (A–H) và tài liệu chuẩn quốc tế.'
          : '7-stage progression from zero to System Design, anti-burnout guardrails, 8-track comparison matrix, and curated Rust references.'}
      </p>
    </div>
    <div class="hero-actions">
      <button type="button" class="btn-primary" onclick={() => appStore.setTab('roadmap')}>
        {appStore.locale === 'vi' ? 'Tạo Lộ trình Cá nhân' : 'Build Custom Roadmap'}
      </button>
      <button
        type="button"
        class="btn-secondary"
        onclick={() =>
          appStore.openAiTutor(
            appStore.locale === 'vi'
              ? '/tech-me Hãy giúp tôi chọn giữa 8 nhánh A–H dựa trên nền tảng hiện tại của tôi.'
              : '/tech-me Help me compare Tracks A–H based on my current engineering goals.',
          )}
      >
        {appStore.locale === 'vi' ? 'Tư vấn chọn nhánh (/tech-me)' : 'Compare Tracks (/tech-me)'}
      </button>
    </div>
  </header>

  <section class="stages-list card">
    <h2>{appStore.locale === 'vi' ? 'Lộ trình 7 chặng (Từ Số 0 đến Chuyên sâu)' : '7-Stage Progression'}</h2>
    {#each LEARNING_STAGES as st (st.stage)}
      <article class="stage-row">
        <div class="stage-meta">
          <span class="stage-code mono">{st.code}</span>
          <span class="stage-time">{appStore.t(st.timeframe)}</span>
        </div>
        <div class="stage-body">
          <h3>{appStore.t(st.title)}</h3>
          <p>{appStore.t(st.goal)}</p>
          <p class="stage-check">
            <strong>{appStore.locale === 'vi' ? 'Kiểm chứng:' : 'Checkpoint:'}</strong> {appStore.t(st.checkpoint)}
          </p>
        </div>
        <button type="button" class="btn-secondary" onclick={() => appStore.openChapter(st.chapterId, 0)}>
          {st.chapterId}
        </button>
      </article>
    {/each}
  </section>

  <section class="burnout-card card">
    <h2>{appStore.locale === 'vi' ? '5 Nguyên tắc học Rust bền vững (80% STE100)' : '5 Anti-Burnout Principles'}</h2>
    <ol>
      {#each ANTI_BURNOUT_RULES as r, idx (idx)}
        <li>{appStore.t(r)}</li>
      {/each}
    </ol>
  </section>

  <section class="deferred-section">
    <h2>{appStore.locale === 'vi' ? 'Ma trận 8 Nhánh Nghề Nghiệp (A–H)' : '8 Specialist Tracks Matrix (A–H)'}</h2>
    <div class="matrix-grid">
      {#each TRACKS as tr (tr.id)}
        <article class="plat-card card">
          <div class="plat-top">
            <h3>{appStore.t(tr.title)}</h3>
            <span class="mono cap-chip">{tr.capstoneId}</span>
          </div>
          <p class="plat-sub">{appStore.t(tr.subtitle)}</p>
          <p class="plat-caveat">{appStore.t(tr.caveat)}</p>
          <div class="plat-cmd terminal-surface">
            <code class="mono">{tr.starterCmd}</code>
            <button type="button" class="copy-mini" onclick={() => void copyCmd(tr.id, `cd code && ${tr.starterCmd}`)}>
              {copiedId === tr.id ? '✓' : 'Copy'}
            </button>
          </div>
          <div class="plat-foot">
            <button type="button" class="btn-secondary" onclick={() => appStore.openChapter(tr.capstoneId, 0)}>
              {appStore.locale === 'vi' ? `Mở Capstone (${tr.capstoneId})` : `Open Capstone (${tr.capstoneId})`}
            </button>
          </div>
        </article>
      {/each}
    </div>
  </section>

  <section class="deferred-section resources-sec">
    <div class="res-head">
      <h2>{appStore.locale === 'vi' ? 'Tài liệu Chuẩn Quốc Tế' : 'Curated Rust References'}</h2>
      <input
        type="search"
        class="res-search"
        bind:value={search}
        placeholder={appStore.locale === 'vi' ? 'Tìm tài liệu...' : 'Filter references...'}
      />
    </div>
    <div class="cat-pills">
      {#each categories as cat (cat.id)}
        <button type="button" class="cat-pill" class:active={selectedCat === cat.id} onclick={() => (selectedCat = cat.id)}>
          {appStore.t(cat.label)}
        </button>
      {/each}
    </div>
    <div class="res-grid">
      {#each filteredResources as r (r.id)}
        <article class="res-card card">
          <div class="res-top">
            <h3><a href={r.url} target="_blank" rel="noopener noreferrer">{r.title}</a></h3>
            <span class="mono lvl">{r.level}</span>
          </div>
          <p>{appStore.t(r.summary)}</p>
          <p class="why">{appStore.t(r.whyItMatters)}</p>
          {#if r.relatedChapterId}
            <button type="button" class="btn-secondary" onclick={() => appStore.openChapter(r.relatedChapterId!, 0)}>
              {r.relatedChapterId}
            </button>
          {/if}
        </article>
      {/each}
    </div>
  </section>
</section>

<style>
  .hub-page { max-width: 1120px; margin: 0 auto; display: flex; flex-direction: column; gap: 20px; }
  .hub-head { display: flex; justify-content: space-between; align-items: flex-start; gap: 16px; flex-wrap: wrap; }
  .hub-head h1 { margin: 0; font-size: 1.45rem; letter-spacing: -0.02em; }
  .hub-head p { margin: 4px 0 0; font-size: 0.9rem; color: var(--muted); max-width: 680px; }
  .hero-actions { display: flex; gap: 8px; flex-wrap: wrap; }
  .stages-list, .burnout-card { padding: 16px 18px; display: flex; flex-direction: column; gap: 10px; }
  .stages-list h2, .burnout-card h2 { margin: 0 0 4px; font-size: 1.12rem; }
  .stage-row { display: flex; align-items: flex-start; gap: 12px; padding-top: 10px; border-top: 1px solid var(--rule); flex-wrap: wrap; }
  .stage-meta { min-width: 145px; display: flex; flex-direction: column; gap: 2px; }
  .stage-code { font-size: 0.72rem; font-weight: 800; color: var(--accent); }
  .stage-time { font-size: 0.75rem; color: var(--muted); }
  .stage-body { flex: 1; min-width: 240px; }
  .stage-body h3 { margin: 0 0 4px; font-size: 0.98rem; }
  .stage-body p { margin: 0 0 4px; font-size: 0.85rem; color: var(--muted); }
  .stage-check { color: var(--ink) !important; }
  .burnout-card ol { margin: 0; padding-left: 20px; display: flex; flex-direction: column; gap: 6px; font-size: 0.9rem; }
  .matrix-grid, .res-grid { display: grid; grid-template-columns: repeat(auto-fill, minmax(300px, 1fr)); gap: 12px; }
  .plat-card, .res-card { padding: 14px 16px; display: flex; flex-direction: column; gap: 8px; }
  .plat-top, .res-top { display: flex; justify-content: space-between; align-items: flex-start; gap: 8px; }
  .plat-top h3, .res-top h3 { margin: 0; font-size: 0.96rem; }
  .cap-chip, .lvl { font-size: 0.7rem; padding: 2px 6px; border-radius: 4px; background: var(--accent-tint); color: var(--accent); font-weight: 700; }
  .plat-sub, .plat-caveat, .res-card p { margin: 0; font-size: 0.84rem; color: var(--muted); }
  .plat-cmd { display: flex; justify-content: space-between; align-items: center; padding: 6px 10px; border-radius: 6px; font-size: 0.78rem; }
  .copy-mini { border: 1px solid rgba(255,255,255,0.2); background: rgba(255,255,255,0.08); color: #edf2f6; border-radius: 4px; padding: 2px 7px; font-size: 0.7rem; }
  .res-head { display: flex; justify-content: space-between; align-items: center; gap: 10px; flex-wrap: wrap; }
  .res-search { padding: 7px 10px; border-radius: 7px; border: 1px solid var(--rule-strong); background: var(--paper-card); min-width: 220px; }
  .cat-pills { display: flex; flex-wrap: wrap; gap: 6px; margin: 10px 0 12px; }
  .cat-pill { padding: 4px 10px; border-radius: 99px; border: 1px solid var(--rule-strong); background: var(--paper-card); font-size: 0.78rem; font-weight: 600; }
  .cat-pill.active { background: var(--accent-btn); border-color: var(--accent-btn); color: #ffffff; }
  .res-top a { color: var(--accent); text-decoration: none; }
  .why { color: var(--ink) !important; font-size: 0.82rem !important; }
</style>
