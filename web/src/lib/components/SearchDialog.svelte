<script lang="ts">
  import { onMount } from 'svelte';
  import { loadGlossaryAndErrors } from '../curriculum/loader';
  import { CHAPTER_INDEX, QUIZ_INDEX, REPO_STATS, TOPICS, TRACKS } from '../curriculum/meta';
  import type { GlossaryEntry, RustcErrorEntry } from '../curriculum/types';
  import { appStore } from '../state/store.svelte';

  let dialogEl: HTMLDialogElement | null = null;
  let searchInputEl: HTMLInputElement | null = null;
  let query = $state('');
  let terms = $state<GlossaryEntry[]>([]);
  let errors = $state<RustcErrorEntry[]>([]);

  interface SearchItem {
    id: string;
    title: string;
    subtitle: string;
    badge: string;
    action: () => void;
  }

  const results = $derived.by<SearchItem[]>(() => {
    const q = query.trim().toLowerCase();
    const out: SearchItem[] = [];

    for (const c of CHAPTER_INDEX) {
      const title = appStore.locale === 'vi' ? c.titleVi : c.titleEn;
      if (
        !q ||
        title.toLowerCase().includes(q) ||
        c.id.toLowerCase().includes(q) ||
        (c.cargoCmd ?? '').toLowerCase().includes(q) ||
        c.errorCodes.some((e) => e.toLowerCase().includes(q))
      ) {
        out.push({
          id: c.id,
          title,
          subtitle: `${c.cargoCmd ?? 'Appendix'} · Stage ${c.stage}`,
          badge: c.id.toUpperCase(),
          action: () => {
            appStore.openChapter(c.id, 0);
            closeDialog();
          },
        });
      }
      if (out.length >= 16) break;
    }

    for (const e of errors) {
      if (!q || e.code.toLowerCase().includes(q) || e.cause.toLowerCase().includes(q)) {
        out.push({
          id: `err-${e.code}`,
          title: `rustc ${e.code}`,
          subtitle: e.cause,
          badge: 'ERR',
          action: () => {
            appStore.openReference('errors');
            closeDialog();
          },
        });
      }
      if (out.length >= 20) break;
    }

    for (const t of terms) {
      if (!q || t.en.toLowerCase().includes(q) || t.vi.toLowerCase().includes(q)) {
        out.push({
          id: t.id,
          title: `${t.vi} (${t.en})`,
          subtitle: t.note || t.category,
          badge: 'TERM',
          action: () => {
            appStore.openReference('glossary');
            closeDialog();
          },
        });
      }
      if (out.length >= 24) break;
    }

    for (const tp of TOPICS) {
      if (!q || tp.titleVi.toLowerCase().includes(q) || tp.titleEn.toLowerCase().includes(q)) {
        out.push({
          id: `topic-${tp.id}`,
          title: appStore.locale === 'vi' ? `Chủ đề ${tp.code}: ${tp.titleVi}` : `Topic ${tp.code}: ${tp.titleEn}`,
          subtitle: tp.chapterIds.slice(0, 3).join(', '),
          badge: `T${tp.code}`,
          action: () => {
            appStore.openChapter(tp.chapterIds[0] ?? 'ch01', 0);
            closeDialog();
          },
        });
      }
    }

    for (const qz of QUIZ_INDEX) {
      const title = appStore.t(qz.title);
      if (!q || title.toLowerCase().includes(q) || 'quiz'.includes(q)) {
        out.push({
          id: qz.id,
          title,
          subtitle: `Stage ${qz.stage} Checkpoint`,
          badge: 'QUIZ',
          action: () => {
            appStore.openQuiz(qz.id);
            closeDialog();
          },
        });
      }
    }

    for (const tr of TRACKS) {
      const title = appStore.t(tr.title);
      if (!q || title.toLowerCase().includes(q) || tr.capstoneId.includes(q)) {
        out.push({
          id: tr.id,
          title,
          subtitle: `Capstone: ${tr.capstoneId}`,
          badge: `TRACK ${tr.id}`,
          action: () => {
            appStore.setTab('roadmap');
            closeDialog();
          },
        });
      }
    }

    return out.slice(0, 18);
  });

  function closeDialog() {
    appStore.searchOpen = false;
    if (dialogEl?.open) dialogEl.close();
  }

  $effect(() => {
    if (!dialogEl) return;
    if (appStore.searchOpen && !dialogEl.open) {
      query = '';
      if (terms.length === 0) {
        void loadGlossaryAndErrors().then((b) => {
          terms = b.terms;
          errors = b.rustcErrors;
        });
      }
      dialogEl.showModal();
      queueMicrotask(() => searchInputEl?.focus());
    } else if (!appStore.searchOpen && dialogEl.open) {
      dialogEl.close();
    }
  });

  onMount(() => {
    const dlg = dialogEl;
    if (!dlg) return;
    // Mandatory Safari fallback per Modern Web Guidance for <dialog closedby="any">
    const supportsClosedBy = 'closedBy' in HTMLDialogElement.prototype;
    const onFallbackClick = (event: MouseEvent) => {
      if (event.target !== dlg) return;
      const rect = dlg.getBoundingClientRect();
      const inside =
        rect.top <= event.clientY &&
        event.clientY <= rect.top + rect.height &&
        rect.left <= event.clientX &&
        event.clientX <= rect.left + rect.width;
      if (!inside) closeDialog();
    };
    const onNativeClose = () => {
      appStore.searchOpen = false;
    };
    dlg.addEventListener('close', onNativeClose);
    if (!supportsClosedBy) dlg.addEventListener('click', onFallbackClick);
    return () => {
      dlg.removeEventListener('close', onNativeClose);
      if (!supportsClosedBy) dlg.removeEventListener('click', onFallbackClick);
    };
  });
</script>

<dialog bind:this={dialogEl} class="search-dialog" closedby="any" aria-label={appStore.locale === 'vi' ? 'Tìm kiếm toàn bộ giáo trình' : 'Search curriculum'}>
  <div class="dlg-box">
    <div class="dlg-head">
      <input
        bind:this={searchInputEl}
        type="search"
        class="dlg-input"
        bind:value={query}
        placeholder={appStore.locale === 'vi'
          ? `Tìm ${REPO_STATS.chapters} chương, ${REPO_STATS.rustcErrors} lỗi E0xxx, ${REPO_STATS.glossaryTerms} thuật ngữ, Nhánh A–H...`
          : `Search ${REPO_STATS.chapters} chapters, ${REPO_STATS.rustcErrors} E0xxx errors, ${REPO_STATS.glossaryTerms} glossary terms, Tracks...`}
      />
      <button type="button" class="dlg-close" onclick={closeDialog}>Esc</button>
    </div>

    <ul class="dlg-results">
      {#each results as item (item.id)}
        <li>
          <button type="button" class="dlg-item" onclick={item.action}>
            <span class="dlg-badge mono">{item.badge}</span>
            <div class="dlg-copy">
              <strong>{item.title}</strong>
              <span>{item.subtitle}</span>
            </div>
          </button>
        </li>
      {/each}
    </ul>
  </div>
</dialog>

<style>
  .search-dialog { margin: 10vh auto auto; padding: 0; width: min(640px, 94vw); border: 1px solid var(--rule-strong); border-radius: var(--radius-lg); background: var(--paper-card); color: var(--ink); overflow: hidden; }
  .search-dialog::backdrop { background: rgba(12, 15, 18, 0.56); backdrop-filter: blur(3px); }
  .dlg-box { display: flex; flex-direction: column; max-height: 75dvh; }
  .dlg-head { display: flex; gap: 8px; padding: 12px; border-bottom: 1px solid var(--rule); }
  .dlg-input { flex: 1; padding: 8px 10px; border-radius: 7px; border: 1px solid var(--rule-strong); background: var(--paper-elevated); font-size: 0.94rem; }
  .dlg-close { padding: 6px 10px; border-radius: 7px; border: 1px solid var(--rule-strong); background: var(--paper-elevated); font-size: 0.78rem; font-weight: 700; }
  .dlg-results { list-style: none; margin: 0; padding: 6px; overflow-y: auto; display: flex; flex-direction: column; gap: 4px; }
  .dlg-item { width: 100%; display: flex; align-items: center; gap: 10px; padding: 8px 10px; border: 0; border-radius: 7px; background: transparent; text-align: left; }
  .dlg-item:hover { background: var(--accent-tint); }
  .dlg-badge { font-size: 0.68rem; font-weight: 700; padding: 2px 6px; border-radius: 4px; background: var(--paper-elevated); border: 1px solid var(--rule); color: var(--accent); flex-shrink: 0; }
  .dlg-copy { min-width: 0; display: flex; flex-direction: column; }
  .dlg-copy strong { font-size: 0.88rem; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .dlg-copy span { font-size: 0.76rem; color: var(--muted); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
</style>
