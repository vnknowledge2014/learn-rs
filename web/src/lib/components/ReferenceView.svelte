<script lang="ts">
  import { onMount } from 'svelte';
  import { loadGlossaryAndErrors } from '../curriculum/loader';
  import type { GlossaryEntry, RustcErrorEntry } from '../curriculum/types';
  import { appStore } from '../state/store.svelte';

  let loading = $state(true);
  let terms = $state<GlossaryEntry[]>([]);
  let rustcErrors = $state<RustcErrorEntry[]>([]);
  let query = $state('');

  onMount(async () => {
    const bundle = await loadGlossaryAndErrors();
    terms = bundle.terms;
    rustcErrors = bundle.rustcErrors;
    loading = false;
  });

  const filteredTerms = $derived.by(() => {
    const q = query.trim().toLowerCase();
    if (!q) return terms.slice(0, 120);
    return terms
      .filter(
        (t) =>
          t.vi.toLowerCase().includes(q) ||
          t.en.toLowerCase().includes(q) ||
          t.note.toLowerCase().includes(q) ||
          t.category.toLowerCase().includes(q),
      )
      .slice(0, 120);
  });

  const filteredErrors = $derived.by(() => {
    const q = query.trim().toLowerCase();
    if (!q) return rustcErrors;
    return rustcErrors.filter(
      (e) =>
        e.code.toLowerCase().includes(q) ||
        e.cause.toLowerCase().includes(q) ||
        e.fix.toLowerCase().includes(q) ||
        e.chapters.some((c) => c.toLowerCase().includes(q)),
    );
  });

  const CHEATSHEET_ROWS = [
    { group: 'Ownership', syntax: 'let s2 = s1;', descVi: 'Chuyển quyền sở hữu (Move) Heap; s1 bị vô hiệu (E0382).', descEn: 'Moves Heap ownership; invalidates s1 (E0382).' },
    { group: 'Ownership', syntax: 'let s2 = s1.clone();', descVi: 'Cấp phát bản sao độc lập trên Heap.', descEn: 'Deep-clones Heap buffer to a second owner.' },
    { group: 'Borrowing', syntax: '&T (Shared)', descVi: 'Nhiều người đọc cùng lúc; cấm sửa dữ liệu.', descEn: 'Multiple concurrent readers; zero mutation.' },
    { group: 'Borrowing', syntax: '&mut T (Exclusive)', descVi: 'Duy nhất 1 người ghi; cấm tồn tại đồng thời &T (E0502).', descEn: 'Single exclusive writer; conflicts with &T (E0502).' },
    { group: 'Errors', syntax: 'expr?', descVi: 'Trả về Ok(v) hoặc thoát sớm Err(e) về hàm gọi.', descEn: 'Unwraps Ok(v) or propagates Err(e) early.' },
    { group: 'FP / Iter', syntax: '.iter().filter(...).map(...).collect()', descVi: 'Đường ống lười biếng không cấp phát mảng trung gian.', descEn: 'Lazy zero-intermediate-allocation data pipeline.' },
    { group: 'FP / Monad', syntax: '.and_then(|x| ...)', descVi: 'Phép buộc (bind) cho Option & Result tránh lồng lớp.', descEn: 'Monadic bind chaining fallible Option/Result steps.' },
    { group: 'FP / Laws', syntax: 'Semigroup + empty => Monoid', descVi: 'Phép gộp kết hợp + phần tử đơn vị để gộp song song.', descEn: 'Associative combine + identity element for parallel folds.' },
    { group: 'Closures', syntax: 'Fn < FnMut < FnOnce', descVi: 'Bắt giữ &T (Fn), &mut T (FnMut), hoặc Move T (FnOnce).', descEn: 'Captures &T, &mut T, or moves T once.' },
    { group: 'Cargo', syntax: 'cargo test -p ch18', descVi: 'Chạy toàn bộ kiểm thử luật và bất biến của chương 18.', descEn: 'Run algebraic law and invariant tests for ch18.' },
  ];
</script>

<section class="ref-page">
  <header class="ref-head">
    <div>
      <h1>
        {appStore.locale === 'vi'
          ? 'Tra cứu Từ điển (719 thuật ngữ), Lỗi rustc (63 mã) & Cheatsheet'
          : 'Rust Reference: 719 Glossary Terms, 63 rustc Errors & Cheatsheet'}
      </h1>
      <p>
        {appStore.locale === 'vi'
          ? 'Quy ước chuẩn hóa 1 khái niệm = 1 thuật ngữ (từ điển ASD-STE100 từ GLOSSARY.md).'
          : 'Single-meaning controlled Rust vocabulary extracted from GLOSSARY.md and 120 chapters.'}
      </p>
    </div>

    <div class="subtabs" role="tablist">
      <button
        type="button"
        role="tab"
        aria-selected={appStore.referenceSubTab === 'glossary'}
        class="subtab"
        class:active={appStore.referenceSubTab === 'glossary'}
        onclick={() => appStore.openReference('glossary')}
      >
        {appStore.locale === 'vi' ? `Từ điển (${terms.length})` : `Glossary (${terms.length})`}
      </button>
      <button
        type="button"
        role="tab"
        aria-selected={appStore.referenceSubTab === 'errors'}
        class="subtab"
        class:active={appStore.referenceSubTab === 'errors'}
        onclick={() => appStore.openReference('errors')}
      >
        {appStore.locale === 'vi' ? `Lỗi rustc (${rustcErrors.length})` : `rustc Errors (${rustcErrors.length})`}
      </button>
      <button
        type="button"
        role="tab"
        aria-selected={appStore.referenceSubTab === 'cheatsheet'}
        class="subtab"
        class:active={appStore.referenceSubTab === 'cheatsheet'}
        onclick={() => appStore.openReference('cheatsheet')}
      >
        Cheatsheet
      </button>
    </div>
  </header>

  <div class="search-bar card">
    <label for="ref-search-input" class="visually-hidden">Search reference</label>
    <input
      id="ref-search-input"
      type="search"
      bind:value={query}
      placeholder={appStore.locale === 'vi'
        ? 'Lọc thuật ngữ Việt/Anh, mã lỗi E0382, E0502, Monoid...'
        : 'Filter Vietnamese/English terms, E0382, E0502, Monoid...'}
    />
  </div>

  {#if loading}
    <div class="card empty-box">{appStore.locale === 'vi' ? 'Đang nạp từ điển...' : 'Loading glossary bundle...'}</div>
  {:else if appStore.referenceSubTab === 'glossary'}
    <div class="table-card card">
      <table>
        <thead>
          <tr>
            <th>Tiếng Việt</th>
            <th>English</th>
            <th>{appStore.locale === 'vi' ? 'Ghi chú / Ngữ cảnh' : 'Notes / Category'}</th>
          </tr>
        </thead>
        <tbody>
          {#each filteredTerms as item (item.id)}
            <tr>
              <td><strong>{item.vi}</strong></td>
              <td class="mono">{item.en}</td>
              <td>
                {#if item.note}<span>{item.note} · </span>{/if}
                <span class="cat-muted">{item.category}</span>
              </td>
            </tr>
          {/each}
        </tbody>
      </table>
    </div>
  {:else if appStore.referenceSubTab === 'errors'}
    <div class="err-grid">
      {#each filteredErrors as err (err.code)}
        <article class="err-card card">
          <div class="err-top">
            <span class="err-code mono">{err.code}</span>
            <div class="err-chaps">
              {#each err.chapters.slice(0, 4) as cid (cid)}
                <button type="button" class="mini-ch mono" onclick={() => appStore.openChapter(cid, 0)}>
                  {cid}
                </button>
              {/each}
            </div>
          </div>
          {#if err.sample}
            <code class="err-sample mono">{err.sample}</code>
          {/if}
          <p><strong>{appStore.locale === 'vi' ? 'Nguyên nhân:' : 'Cause:'}</strong> {err.cause}</p>
          <p class="fix"><strong>{appStore.locale === 'vi' ? 'Cách sửa:' : 'Fix:'}</strong> {err.fix}</p>
        </article>
      {/each}
    </div>
  {:else}
    <div class="table-card card">
      <table>
        <thead>
          <tr>
            <th>{appStore.locale === 'vi' ? 'Nhóm' : 'Group'}</th>
            <th>Syntax / Pattern</th>
            <th>{appStore.locale === 'vi' ? 'Quy tắc 80% STE100' : '80% STE100 Rule'}</th>
          </tr>
        </thead>
        <tbody>
          {#each CHEATSHEET_ROWS as row, i (i)}
            <tr>
              <td class="mono">{row.group}</td>
              <td><code class="mono">{row.syntax}</code></td>
              <td>{appStore.locale === 'vi' ? row.descVi : row.descEn}</td>
            </tr>
          {/each}
        </tbody>
      </table>
    </div>
  {/if}
</section>

<style>
  .ref-page { max-width: 1100px; margin: 0 auto; display: flex; flex-direction: column; gap: 14px; }
  .ref-head { display: flex; justify-content: space-between; align-items: flex-start; gap: 14px; flex-wrap: wrap; }
  .ref-head h1 { margin: 0; font-size: 1.4rem; }
  .ref-head p { margin: 4px 0 0; font-size: 0.88rem; color: var(--muted); }
  .subtabs { display: flex; gap: 6px; flex-wrap: wrap; }
  .subtab { padding: 6px 12px; border-radius: 7px; border: 1px solid var(--rule-strong); background: var(--paper-card); font-size: 0.82rem; font-weight: 650; }
  .subtab.active { background: var(--accent-btn); border-color: var(--accent-btn); color: #ffffff; }
  .search-bar { padding: 10px 12px; }
  .search-bar input { width: 100%; padding: 8px 10px; border-radius: 7px; border: 1px solid var(--rule-strong); background: var(--paper-elevated); }
  .table-card { overflow-x: auto; }
  table { width: 100%; border-collapse: collapse; font-size: 0.86rem; text-align: left; }
  th { background: var(--paper-elevated); padding: 10px 12px; border-bottom: 1px solid var(--rule-strong); }
  td { padding: 9px 12px; border-top: 1px solid var(--rule); vertical-align: top; }
  .cat-muted { color: var(--muted); font-size: 0.78rem; }
  .err-grid { display: grid; grid-template-columns: repeat(auto-fill, minmax(310px, 1fr)); gap: 12px; }
  .err-card { padding: 14px; display: flex; flex-direction: column; gap: 8px; }
  .err-top { display: flex; justify-content: space-between; align-items: center; gap: 8px; }
  .err-code { padding: 3px 8px; border-radius: 5px; background: var(--danger-tint); border: 1px solid var(--danger); color: var(--danger); font-weight: 800; font-size: 0.85rem; }
  .err-chaps { display: flex; gap: 4px; flex-wrap: wrap; }
  .mini-ch { padding: 2px 6px; border-radius: 4px; border: 1px solid var(--rule-strong); background: var(--paper-elevated); font-size: 0.72rem; }
  .err-sample { padding: 5px 8px; border-radius: 5px; background: var(--paper-elevated); font-size: 0.76rem; display: block; overflow-x: auto; }
  .err-card p { margin: 0; font-size: 0.84rem; }
  .fix { color: var(--sage); }
  .empty-box { padding: 24px; text-align: center; }
</style>
