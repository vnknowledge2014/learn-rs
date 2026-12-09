import { CHAPTER_INDEX, getChapterMeta, getQuizMeta, TOPICS } from '../curriculum/meta';
import type { BilingualText } from '../curriculum/types';
import type { RoadmapStepRecord, RoadmapStepStatus, RoadmapWithSteps } from '../db/repository';
import {
  getSavedExecutionEngine,
  setSavedExecutionEngine,
  type ExecutionEngine,
} from '../rust/playground';
import { getResolvedScheme, initThemeSync, toggleColorScheme, type ResolvedScheme } from './theme';

export type Locale = 'vi' | 'en';
export type AppTab = 'learn' | 'roadmap' | 'hub' | 'sandbox' | 'reference' | 'progress';
export type SidebarMode = 'roadmap' | 'catalog';
export type ChapterViewMode = 'step' | 'full';

const LOCALE_KEY = 'rust-lab-locale';
const PROGRESS_KEY = 'rust-lab-progress-v1';
const ACTIVE_ROADMAP_KEY = 'rust-lab-active-roadmap-v1';
const SIDEBAR_MODE_KEY = 'rust-lab-sidebar-mode-v1';

interface SavedProgress {
  completedSections: Record<string, number[]>;
  completedChapters: string[];
  quizScores: Record<string, { score: number; total: number }>;
}

function loadSavedLocale(): Locale {
  try {
    const val = localStorage.getItem(LOCALE_KEY);
    if (val === 'en' || val === 'vi') return val;
  } catch {
    // ignore
  }
  return 'vi';
}

function loadSavedProgress(): SavedProgress {
  try {
    const raw = localStorage.getItem(PROGRESS_KEY);
    if (raw) {
      const parsed = JSON.parse(raw) as Partial<SavedProgress>;
      return {
        completedSections: parsed.completedSections ?? {},
        completedChapters: parsed.completedChapters ?? [],
        quizScores: parsed.quizScores ?? {},
      };
    }
  } catch {
    // ignore
  }
  return { completedSections: {}, completedChapters: [], quizScores: {} };
}

function loadSavedRoadmap(): RoadmapWithSteps | null {
  try {
    const raw = localStorage.getItem(ACTIVE_ROADMAP_KEY);
    if (raw) {
      const parsed = JSON.parse(raw) as RoadmapWithSteps;
      if (parsed?.roadmap?.id && Array.isArray(parsed.steps)) {
        return parsed;
      }
    }
  } catch {
    // ignore
  }
  return null;
}

function loadSavedSidebarMode(hasRoadmap: boolean): SidebarMode {
  if (!hasRoadmap) return 'catalog';
  try {
    const val = localStorage.getItem(SIDEBAR_MODE_KEY);
    if (val === 'catalog' || val === 'roadmap') return val;
  } catch {
    // ignore
  }
  return 'roadmap';
}

class AppStore {
  locale = $state<Locale>(typeof window !== 'undefined' ? loadSavedLocale() : 'vi');
  theme = $state<ResolvedScheme>(typeof window !== 'undefined' ? getResolvedScheme() : 'light');
  activeTab = $state<AppTab>('learn');
  activeChapterId = $state<string>('ch01');
  activeQuizId = $state<string | null>(null);
  activeSectionIndex = $state<number>(0);
  chapterViewMode = $state<ChapterViewMode>('step');
  executionEngine = $state<ExecutionEngine>(
    typeof window !== 'undefined' ? getSavedExecutionEngine() : 'wasm',
  );
  playgroundOnline = $state<boolean>(
    typeof window !== 'undefined' ? getSavedExecutionEngine() !== 'offline' : true,
  );

  completedSections = $state<Record<string, number[]>>({});
  completedChapters = $state<string[]>([]);
  quizScores = $state<Record<string, { score: number; total: number }>>({});
  activeRoadmap = $state<RoadmapWithSteps | null>(null);
  sidebarMode = $state<SidebarMode>('catalog');

  expandedTopics = $state<Record<number, boolean>>({ 1: true, 2: true });
  sidebarOpen = $state<boolean>(false);
  searchOpen = $state<boolean>(false);
  aiTutorOpen = $state<boolean>(false);
  aiTutorDraftPrompt = $state<string>('');
  roadmapVersion = $state<number>(0);
  sqliteSessionLoaded = $state<boolean>(false);
  announcement = $state<string>('');
  sandboxPrefillCode = $state<string>('');
  sandboxPrefillCmd = $state<string>('');
  referenceSubTab = $state<'glossary' | 'errors' | 'cheatsheet'>('glossary');

  private cleanupTheme: (() => void) | null = null;
  private initialized = false;

  init() {
    if (this.initialized || typeof window === 'undefined') return;
    this.initialized = true;

    const saved = loadSavedProgress();
    this.completedSections = saved.completedSections;
    this.completedChapters = saved.completedChapters;
    this.quizScores = saved.quizScores;

    const savedRm = loadSavedRoadmap();
    this.activeRoadmap = savedRm;
    this.sidebarMode = loadSavedSidebarMode(savedRm !== null);
    this.executionEngine = getSavedExecutionEngine();
    this.playgroundOnline = this.executionEngine !== 'offline';

    this.theme = getResolvedScheme();
    this.cleanupTheme = initThemeSync((resolved) => {
      this.theme = resolved;
    });

    this.applyHash(window.location.hash);
    window.addEventListener('hashchange', this.onHashChange);
    this.syncDocumentMeta();
  }

  destroy() {
    this.cleanupTheme?.();
    if (typeof window !== 'undefined') {
      window.removeEventListener('hashchange', this.onHashChange);
    }
  }

  private onHashChange = () => {
    this.applyHash(window.location.hash);
  };

  private applyHash(hash: string) {
    const clean = hash.replace(/^#\/?/, '');
    if (!clean) {
      this.syncDocumentMeta();
      return;
    }
    const parts = clean.split('/');
    if (parts[0] === 'roadmap') {
      this.activeTab = 'roadmap';
      this.activeQuizId = null;
    } else if (parts[0] === 'hub') {
      this.activeTab = 'hub';
      this.activeQuizId = null;
    } else if (parts[0] === 'sandbox') {
      this.activeTab = 'sandbox';
      this.activeQuizId = null;
    } else if (parts[0] === 'reference') {
      this.activeTab = 'reference';
      this.activeQuizId = null;
      if (parts[1] === 'errors' || parts[1] === 'cheatsheet' || parts[1] === 'glossary') {
        this.referenceSubTab = parts[1];
      }
    } else if (parts[0] === 'progress') {
      this.activeTab = 'progress';
      this.activeQuizId = null;
    } else if (parts[0] === 'quiz' && parts[1] && getQuizMeta(parts[1])) {
      this.activeTab = 'learn';
      this.activeQuizId = parts[1];
    } else if (parts[0] === 'chapter' && parts[1] && getChapterMeta(parts[1])) {
      this.activeTab = 'learn';
      this.activeQuizId = null;
      this.activeChapterId = parts[1];
      const secNum = Number(parts[2] ?? '1');
      this.activeSectionIndex = Number.isFinite(secNum) && secNum >= 1 ? secNum - 1 : 0;
      const cm = getChapterMeta(parts[1])!;
      this.expandedTopics = { ...this.expandedTopics, [cm.topicId]: true };
    }
    this.syncDocumentMeta();
  }

  private writeHash(hash: string) {
    if (typeof window === 'undefined') return;
    if (window.location.hash !== hash) {
      window.history.replaceState(null, '', hash);
    }
  }

  private syncDocumentMeta() {
    if (typeof document === 'undefined') return;
    document.documentElement.lang = this.locale;

    let pageTitle = 'Rust Masterclass Lab';
    if (this.activeTab === 'roadmap') {
      pageTitle =
        this.locale === 'vi'
          ? 'Lộ Trình Động | Rust Masterclass Lab'
          : 'Dynamic Roadmap | Rust Masterclass Lab';
    } else if (this.activeTab === 'hub') {
      pageTitle =
        this.locale === 'vi'
          ? 'Hệ Sinh Thái Rust | Rust Masterclass Lab'
          : 'Rust Ecosystem Hub | Rust Masterclass Lab';
    } else if (this.activeTab === 'sandbox') {
      pageTitle =
        this.locale === 'vi'
          ? 'Phòng Lab Rust | Rust Masterclass Lab'
          : 'Interactive Rust Lab | Rust Masterclass Lab';
    } else if (this.activeTab === 'reference') {
      pageTitle =
        this.locale === 'vi'
          ? 'Từ Điển & Lỗi Rust | Rust Masterclass Lab'
          : 'Glossary & Rustc Errors | Rust Masterclass Lab';
    } else if (this.activeTab === 'progress') {
      pageTitle =
        this.locale === 'vi'
          ? 'Tiến Độ & SQLite | Rust Masterclass Lab'
          : 'Progress & SQLite | Rust Masterclass Lab';
    } else if (this.activeQuizId) {
      const qm = getQuizMeta(this.activeQuizId);
      if (qm) pageTitle = `${qm.title[this.locale]} | Rust Masterclass Lab`;
    } else {
      const cm = getChapterMeta(this.activeChapterId);
      if (cm) pageTitle = `${this.locale === 'vi' ? cm.titleVi : cm.titleEn} | Rust Masterclass Lab`;
    }
    document.title = pageTitle;
  }

  private persistProgress() {
    try {
      const payload: SavedProgress = {
        completedSections: this.completedSections,
        completedChapters: this.completedChapters,
        quizScores: this.quizScores,
      };
      localStorage.setItem(PROGRESS_KEY, JSON.stringify(payload));
    } catch {
      // ignore storage quota errors
    }

    if (this.sqliteSessionLoaded) {
      void import('../db/repository').then((repo) =>
        repo.syncProgressToSqlite(
          this.completedSections,
          this.completedChapters,
          this.quizScores,
        ),
      );
    }
  }

  markSqliteSessionLoaded() {
    if (!this.sqliteSessionLoaded) {
      this.sqliteSessionLoaded = true;
    }
  }

  notifyRoadmapUpdated() {
    this.roadmapVersion += 1;
  }

  private persistRoadmapSnapshot(rm: RoadmapWithSteps | null) {
    try {
      if (rm) {
        localStorage.setItem(ACTIVE_ROADMAP_KEY, JSON.stringify(rm));
      } else {
        localStorage.removeItem(ACTIVE_ROADMAP_KEY);
      }
    } catch {
      // ignore
    }
  }

  setSidebarMode(mode: SidebarMode) {
    this.sidebarMode = mode;
    try {
      localStorage.setItem(SIDEBAR_MODE_KEY, mode);
    } catch {
      // ignore
    }
  }

  setActiveRoadmapSnapshot(
    rm: RoadmapWithSteps | null,
    opts?: { switchToRoadmapMode?: boolean; silent?: boolean },
  ) {
    if (rm) {
      const doneSet = new Set(this.completedChapters);
      const reconciled: RoadmapWithSteps = {
        ...rm,
        steps: rm.steps.map((s) =>
          s.chapterId && doneSet.has(s.chapterId) && s.status !== 'done'
            ? { ...s, status: 'done' as RoadmapStepStatus }
            : s,
        ),
      };
      this.activeRoadmap = reconciled;
      this.persistRoadmapSnapshot(reconciled);
      if (opts?.switchToRoadmapMode) {
        this.setSidebarMode('roadmap');
      }
    } else {
      this.activeRoadmap = null;
      this.persistRoadmapSnapshot(null);
      if (this.sidebarMode === 'roadmap') {
        this.setSidebarMode('catalog');
      }
    }
    if (!opts?.silent) {
      this.roadmapVersion += 1;
    }
  }

  private syncChapterCompletionToRoadmap(chapterId: string) {
    if (!this.activeRoadmap) return;
    const matching = this.activeRoadmap.steps.filter(
      (s) => s.chapterId === chapterId && s.status !== 'done',
    );
    if (matching.length === 0) return;

    const matchingIds = new Set(matching.map((s) => s.id));
    const nextRm: RoadmapWithSteps = {
      ...this.activeRoadmap,
      steps: this.activeRoadmap.steps.map((s) =>
        matchingIds.has(s.id) ? { ...s, status: 'done' as RoadmapStepStatus } : s,
      ),
    };
    this.activeRoadmap = nextRm;
    this.persistRoadmapSnapshot(nextRm);
    this.roadmapVersion += 1;

    if (typeof window !== 'undefined') {
      void import('../db/repository').then((repo) =>
        Promise.all(matching.map((s) => repo.updateRoadmapStepStatus(s.id, 'done'))),
      );
    }
  }

  toggleRoadmapStepDone(stepId: string) {
    if (!this.activeRoadmap) return;
    const target = this.activeRoadmap.steps.find((s) => s.id === stepId);
    if (!target) return;
    const nextStatus: RoadmapStepStatus = target.status === 'done' ? 'pending' : 'done';
    const nextRm: RoadmapWithSteps = {
      ...this.activeRoadmap,
      steps: this.activeRoadmap.steps.map((s) =>
        s.id === stepId ? { ...s, status: nextStatus } : s,
      ),
    };
    this.activeRoadmap = nextRm;
    this.persistRoadmapSnapshot(nextRm);
    this.roadmapVersion += 1;

    if (typeof window !== 'undefined') {
      void import('../db/repository').then((repo) =>
        repo.updateRoadmapStepStatus(stepId, nextStatus),
      );
    }
  }

  openRoadmapStep(step: RoadmapStepRecord) {
    if (step.chapterId) {
      this.openChapter(step.chapterId, 0);
      return;
    }
    if (step.commandHint) {
      this.openInSandbox('', step.commandHint);
      return;
    }
    if (step.resourceUrl && typeof window !== 'undefined') {
      window.open(step.resourceUrl, '_blank', 'noopener,noreferrer');
      this.announce(step.title);
      return;
    }
    this.setTab('roadmap');
  }

  getRoadmapStepForChapter(
    chapterId: string,
  ): { step: RoadmapStepRecord; index: number; total: number } | null {
    if (!this.activeRoadmap) return null;
    const idx = this.activeRoadmap.steps.findIndex((s) => s.chapterId === chapterId);
    if (idx === -1) return null;
    return {
      step: this.activeRoadmap.steps[idx],
      index: idx,
      total: this.activeRoadmap.steps.length,
    };
  }

  getNextRoadmapStepAfter(stepIdOrChapterId: string): RoadmapStepRecord | null {
    if (!this.activeRoadmap) return null;
    const steps = this.activeRoadmap.steps;
    const idx = steps.findIndex(
      (s) => s.id === stepIdOrChapterId || s.chapterId === stepIdOrChapterId,
    );
    if (idx === -1) return null;
    for (let i = idx + 1; i < steps.length; i++) {
      if (steps[i].status !== 'skipped') return steps[i];
    }
    return null;
  }

  openAiTutor(prefillPrompt = '') {
    if (prefillPrompt.trim()) {
      this.aiTutorDraftPrompt = prefillPrompt.trim();
    }
    this.aiTutorOpen = true;
  }

  t(text: BilingualText): string {
    return text[this.locale];
  }

  setLocale(next: Locale) {
    this.locale = next;
    try {
      localStorage.setItem(LOCALE_KEY, next);
    } catch {
      // ignore
    }
    this.syncDocumentMeta();
    this.announce(next === 'vi' ? 'Đã chuyển sang Tiếng Việt' : 'Switched to English');
  }

  toggleLocale() {
    this.setLocale(this.locale === 'vi' ? 'en' : 'vi');
  }

  toggleTheme() {
    this.theme = toggleColorScheme();
    this.announce(
      this.locale === 'vi'
        ? `Đã chuyển sang giao diện ${this.theme === 'dark' ? 'tối' : 'sáng'}`
        : `Switched to ${this.theme} theme`,
    );
  }

  setExecutionEngine(engine: ExecutionEngine) {
    this.executionEngine = engine;
    setSavedExecutionEngine(engine);
    this.playgroundOnline = engine !== 'offline';
    const msg =
      engine === 'wasm'
        ? this.locale === 'vi'
          ? 'Đã bật trình biên dịch rustc.wasm 2024 ngay trên trình duyệt (Zero-Server)'
          : 'Enabled in-browser rustc.wasm 2024 compiler (Zero-Server)'
        : engine === 'cloud'
          ? this.locale === 'vi'
            ? 'Đã chuyển sang Rust Playground Cloud (play.rust-lang.org)'
            : 'Switched to Rust Playground Cloud'
          : this.locale === 'vi'
            ? 'Đã chuyển sang chế độ Offline Simulator'
            : 'Switched to Offline Simulator mode';
    this.announce(msg);
  }

  togglePlaygroundOnline() {
    this.setExecutionEngine(this.executionEngine === 'offline' ? 'wasm' : 'offline');
  }

  setTab(tab: AppTab) {
    this.activeTab = tab;
    if (tab !== 'learn') {
      this.activeQuizId = null;
      this.writeHash(`#/${tab}`);
    } else {
      this.writeHash(`#/chapter/${this.activeChapterId}/${this.activeSectionIndex + 1}`);
    }
    this.sidebarOpen = false;
    this.syncDocumentMeta();
  }

  openChapter(chapterId: string, sectionIndex = 0) {
    const meta = getChapterMeta(chapterId);
    if (!meta) return;
    this.activeTab = 'learn';
    this.activeQuizId = null;
    this.activeChapterId = chapterId;
    this.activeSectionIndex = Math.max(0, sectionIndex);
    this.expandedTopics = { ...this.expandedTopics, [meta.topicId]: true };
    this.sidebarOpen = false;
    this.writeHash(`#/chapter/${chapterId}/${this.activeSectionIndex + 1}`);
    this.syncDocumentMeta();
  }

  setSection(sectionIndex: number) {
    this.activeSectionIndex = Math.max(0, sectionIndex);
    this.writeHash(`#/chapter/${this.activeChapterId}/${this.activeSectionIndex + 1}`);
  }

  openQuiz(quizId: string) {
    const qm = getQuizMeta(quizId);
    if (!qm) return;
    this.activeTab = 'learn';
    this.activeQuizId = quizId;
    this.sidebarOpen = false;
    this.writeHash(`#/quiz/${quizId}`);
    this.syncDocumentMeta();
  }

  openInSandbox(code = '', command = '') {
    if (code) this.sandboxPrefillCode = code;
    if (command) this.sandboxPrefillCmd = command;
    this.setTab('sandbox');
  }

  openReference(subTab: 'glossary' | 'errors' | 'cheatsheet' = 'glossary') {
    this.referenceSubTab = subTab;
    this.activeTab = 'reference';
    this.activeQuizId = null;
    this.sidebarOpen = false;
    this.writeHash(`#/reference/${subTab}`);
    this.syncDocumentMeta();
  }

  markSectionCompleted(chapterId: string, sectionIndex: number, totalSections: number) {
    const prev = this.completedSections[chapterId] ?? [];
    if (!prev.includes(sectionIndex)) {
      this.completedSections = {
        ...this.completedSections,
        [chapterId]: [...prev, sectionIndex].sort((a, b) => a - b),
      };
    }
    const count = (this.completedSections[chapterId] ?? []).length;
    if (count >= totalSections && !this.completedChapters.includes(chapterId)) {
      this.completedChapters = [...this.completedChapters, chapterId];
      this.syncChapterCompletionToRoadmap(chapterId);
    }
    this.persistProgress();
  }

  markChapterCompleted(chapterId: string) {
    if (!this.completedChapters.includes(chapterId)) {
      this.completedChapters = [...this.completedChapters, chapterId];
      this.syncChapterCompletionToRoadmap(chapterId);
      this.persistProgress();
    }
  }

  recordQuizScore(quizId: string, score: number, total: number) {
    this.quizScores = {
      ...this.quizScores,
      [quizId]: { score, total },
    };
    this.persistProgress();
  }

  resetAllProgress() {
    this.completedSections = {};
    this.completedChapters = [];
    this.quizScores = {};
    this.persistProgress();
    this.announce(this.locale === 'vi' ? 'Đã đặt lại toàn bộ tiến độ' : 'All progress reset');
  }

  toggleTopic(topicId: number) {
    this.expandedTopics = {
      ...this.expandedTopics,
      [topicId]: !this.expandedTopics[topicId],
    };
  }

  announce(msg: string) {
    this.announcement = '';
    queueMicrotask(() => {
      this.announcement = msg;
    });
  }

  getNextRouteAfterChapter(
    chapterId: string,
  ): { kind: 'chapter' | 'sandbox' | 'roadmap'; id: string; commandHint?: string } | null {
    if (this.sidebarMode === 'roadmap' && this.activeRoadmap) {
      const nextStep = this.getNextRoadmapStepAfter(chapterId);
      if (nextStep) {
        if (nextStep.chapterId) {
          return { kind: 'chapter', id: nextStep.chapterId };
        }
        if (nextStep.commandHint) {
          return { kind: 'sandbox', id: nextStep.id, commandHint: nextStep.commandHint };
        }
        return { kind: 'roadmap', id: nextStep.id };
      }
    }

    const idx = CHAPTER_INDEX.findIndex((c) => c.id === chapterId);
    if (idx !== -1 && idx + 1 < CHAPTER_INDEX.length) {
      return { kind: 'chapter', id: CHAPTER_INDEX[idx + 1].id };
    }
    return { kind: 'sandbox', id: 'sandbox' };
  }

  get totalChaptersCount(): number {
    return CHAPTER_INDEX.length;
  }

  get totalTopicsCount(): number {
    return TOPICS.length;
  }

  get completedChaptersCount(): number {
    return this.completedChapters.length;
  }
}

export const appStore = new AppStore();
