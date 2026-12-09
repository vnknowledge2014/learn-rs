<script lang="ts">
  import { appStore, type AppTab } from '../state/store.svelte';

  const navItems: { id: AppTab; label: { en: string; vi: string } }[] = [
    { id: 'learn', label: { en: 'Learn', vi: 'Học' } },
    { id: 'roadmap', label: { en: 'Roadmap', vi: 'Lộ trình' } },
    { id: 'hub', label: { en: 'Rust Hub', vi: 'Hệ sinh thái' } },
    { id: 'sandbox', label: { en: 'Lab', vi: 'Thực hành' } },
    { id: 'reference', label: { en: 'Reference', vi: 'Tra cứu' } },
    { id: 'progress', label: { en: 'Progress', vi: 'Tiến độ' } },
  ];
</script>

<header class="topbar">
  <div class="topbar-row">
    <div class="topbar-brand-wrap">
      {#if appStore.activeTab === 'learn'}
        <button
          type="button"
          class="icon-btn sidebar-toggle"
          aria-label={appStore.locale === 'vi' ? 'Mở hoặc đóng danh sách chương' : 'Toggle curriculum sidebar'}
          aria-expanded={appStore.sidebarOpen}
          onclick={() => (appStore.sidebarOpen = !appStore.sidebarOpen)}
        >
          <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" aria-hidden="true">
            <path d="M4 6h16M4 12h16M4 18h16" />
          </svg>
        </button>
      {/if}

      <a
        href="#/chapter/ch01/1"
        class="brand"
        aria-label="Rust Masterclass Lab"
        onclick={(e) => {
          e.preventDefault();
          appStore.openChapter('ch01', 0);
        }}
      >
        <svg width="26" height="26" viewBox="0 0 32 32" fill="none" aria-hidden="true">
          <rect width="32" height="32" rx="7" fill="#171A1F" />
          <polygon points="16,7 25,11.5 16,16 7,11.5" fill="#F7F6F4" stroke="#171A1F" stroke-width="1.1" />
          <polygon points="7,11.5 16,16 16,23 7,18.5" fill="#E3DDD6" stroke="#171A1F" stroke-width="1.1" />
          <polygon points="16,16 25,11.5 25,18.5 16,23" fill="#D65A2A" stroke="#171A1F" stroke-width="1.1" />
          <polygon points="16,10 21,12.5 16,15 11,12.5" fill="#F8DFD5" stroke="#171A1F" stroke-width="1" />
        </svg>
        <span class="brand-name">Rust Masterclass Lab</span>
      </a>
    </div>

    <nav class="primary-nav" aria-label={appStore.locale === 'vi' ? 'Điều hướng chính' : 'Primary'}>
      {#each navItems as item (item.id)}
        <button
          type="button"
          class="nav-pill"
          class:active={appStore.activeTab === item.id}
          aria-current={appStore.activeTab === item.id ? 'page' : undefined}
          onclick={() => appStore.setTab(item.id)}
        >
          {appStore.t(item.label)}
        </button>
      {/each}
    </nav>

    <div class="topbar-right">
      <button
        type="button"
        class="tutor-trigger"
        class:active={appStore.aiTutorOpen}
        aria-expanded={appStore.aiTutorOpen}
        onclick={() => (appStore.aiTutorOpen = !appStore.aiTutorOpen)}
      >
        <svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
          <path d="M21 15a2 2 0 0 1-2 2H7l-4 4V5a2 2 0 0 1 2-2h14a2 2 0 0 1 2 2z" />
        </svg>
        <span>AI Tutor</span>
        <kbd class="kbd-hint tutor-kbd" aria-hidden="true">⌘J</kbd>
      </button>

      <button
        type="button"
        class="search-trigger"
        aria-label={appStore.locale === 'vi'
          ? 'Tìm kiếm chương, mã lỗi rustc và từ điển (Cmd+K)'
          : 'Search chapters, rustc errors, and glossary (Cmd+K)'}
        onclick={() => (appStore.searchOpen = true)}
      >
        <svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" aria-hidden="true">
          <circle cx="11" cy="11" r="7" />
          <path d="m20 20-3.5-3.5" />
        </svg>
        <span class="search-placeholder">
          {appStore.locale === 'vi' ? 'Tìm chương, lỗi E0382, từ khóa...' : 'Search chapters, E0382, glossary...'}
        </span>
        <kbd class="kbd-hint" aria-hidden="true">⌘K</kbd>
      </button>

      <button
        type="button"
        class="icon-btn locale-btn"
        onclick={() => appStore.toggleLocale()}
        aria-label={appStore.locale === 'vi' ? 'VI — Đổi ngôn ngữ sang Tiếng Anh' : 'EN — Switch language to Vietnamese'}
      >
        <span class="mono">{appStore.locale.toUpperCase()}</span>
      </button>

      <button
        type="button"
        class="icon-btn theme-btn"
        onclick={() => appStore.toggleTheme()}
        aria-label={appStore.theme === 'dark'
          ? appStore.locale === 'vi' ? 'Chuyển sang giao diện sáng' : 'Switch to light mode'
          : appStore.locale === 'vi' ? 'Chuyển sang giao diện tối' : 'Switch to dark mode'}
      >
        {#if appStore.theme === 'dark'}
          <svg width="17" height="17" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" aria-hidden="true">
            <circle cx="12" cy="12" r="4" />
            <path d="M12 2v2M12 20v2M4.93 4.93l1.41 1.41M17.66 17.66l1.41 1.41M2 12h2M20 12h2M6.34 17.66l-1.41 1.41M19.07 4.93l-1.41 1.41" />
          </svg>
        {:else}
          <svg width="17" height="17" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" aria-hidden="true">
            <path d="M21 12.79A9 9 0 1 1 11.21 3 7 7 0 0 0 21 12.79z" />
          </svg>
        {/if}
      </button>
    </div>
  </div>
</header>

<style>
  .topbar {
    position: sticky;
    top: 0;
    z-index: 40;
    background: var(--paper-card);
    border-bottom: 1px solid var(--rule);
    padding: 10px 18px;
    min-height: 58px;
  }

  .topbar-row {
    display: flex;
    align-items: center;
    gap: 10px;
  }

  .topbar-brand-wrap,
  .topbar-right {
    display: flex;
    align-items: center;
    gap: 8px;
  }

  .topbar-right {
    margin-left: auto;
  }

  .brand {
    display: inline-flex;
    align-items: center;
    gap: 8px;
    text-decoration: none;
    color: var(--ink);
    font-weight: 700;
    font-size: 1.02rem;
    letter-spacing: -0.02em;
    padding-right: 4px;
    white-space: nowrap;
  }

  .primary-nav {
    display: flex;
    align-items: center;
    gap: 4px;
    margin-left: 6px;
  }

  .nav-pill {
    border: 0;
    border-bottom: 2px solid transparent;
    background: transparent;
    color: var(--muted);
    font-weight: 500;
    font-size: 0.88rem;
    padding: 6px 10px;
    border-radius: 0;
    min-block-size: 38px;
    white-space: nowrap;
    transition: color 140ms ease, border-color 140ms ease;
  }

  .nav-pill:hover {
    color: var(--ink);
  }

  .nav-pill.active {
    color: var(--ink);
    font-weight: 650;
    border-bottom-color: var(--accent);
  }

  .tutor-trigger {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    min-block-size: 36px;
    padding: 5px 12px;
    border-radius: 7px;
    border: 1px solid transparent;
    background: var(--accent-btn);
    color: var(--accent-btn-text);
    font-size: 0.84rem;
    font-weight: 600;
    white-space: nowrap;
  }

  .tutor-trigger:hover,
  .tutor-trigger.active {
    filter: brightness(1.08);
  }

  .tutor-trigger .tutor-kbd {
    background: rgba(23, 26, 31, 0.45);
    border-color: rgba(255, 255, 255, 0.34);
    color: #ffffff;
  }

  .search-trigger {
    display: inline-flex;
    align-items: center;
    gap: 8px;
    min-block-size: 36px;
    padding: 5px 10px;
    border-radius: 8px;
    border: 1px solid var(--rule-strong);
    background: var(--paper-elevated);
    color: var(--muted);
    font-size: 0.84rem;
  }

  .search-trigger:hover {
    border-color: var(--accent);
    color: var(--ink);
  }

  .kbd-hint {
    font-size: 0.72rem;
    padding: 1px 5px;
    border-radius: 4px;
    border: 1px solid var(--rule-strong);
    background: var(--paper);
    color: var(--muted);
  }

  .icon-btn {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    min-inline-size: 36px;
    min-block-size: 36px;
    padding: 0 8px;
    border-radius: 8px;
    border: 1px solid var(--rule-strong);
    background: var(--paper-elevated);
    color: var(--ink);
    font-size: 0.8rem;
    font-weight: 700;
  }

  .sidebar-toggle {
    display: none;
  }

  @media (max-width: 1120px) {
    .search-placeholder,
    .tutor-kbd {
      display: none;
    }
  }

  @media (max-width: 960px) {
    .sidebar-toggle {
      display: inline-flex;
    }
    .topbar-row {
      flex-wrap: wrap;
    }
    .primary-nav {
      order: 3;
      width: 100%;
      margin-left: 0;
      overflow-x: auto;
      padding-top: 4px;
      border-top: 1px solid var(--rule);
    }
  }

  @media (max-width: 520px) {
    .brand-name {
      display: none;
    }
  }
</style>
