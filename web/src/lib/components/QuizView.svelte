<script lang="ts">
  import type { QuizDef } from '../curriculum/types';
  import { appStore } from '../state/store.svelte';

  interface Props {
    quiz: QuizDef;
  }

  let { quiz }: Props = $props();

  let inputAnswers = $state<Record<string, string>>({});
  let choiceAnswers = $state<Record<string, number>>({});
  let submitted = $state(false);

  $effect(() => {
    void quiz.id;
    inputAnswers = {};
    choiceAnswers = {};
    submitted = false;
  });

  function isQuestionCorrect(qId: string): boolean {
    const q = quiz.questions.find((item) => item.id === qId);
    if (!q) return false;
    if (q.kind === 'input') {
      const val = (inputAnswers[q.id] ?? '').trim();
      return q.acceptedPatterns.some((pat) => new RegExp(pat, 'i').test(val));
    }
    return choiceAnswers[q.id] === q.correctIndex;
  }

  const score = $derived(quiz.questions.filter((q) => isQuestionCorrect(q.id)).length);

  function handleSubmit(e: SubmitEvent) {
    e.preventDefault();
    submitted = true;
    appStore.recordQuizScore(quiz.id, score, quiz.questions.length);
    appStore.announce(
      appStore.locale === 'vi'
        ? `Kết quả: ${score} trên ${quiz.questions.length}`
        : `Scored ${score} out of ${quiz.questions.length}`,
    );
  }

  function resetQuiz() {
    inputAnswers = {};
    choiceAnswers = {};
    submitted = false;
  }
</script>

<article class="quiz-view">
  <header class="quiz-header card">
    <p class="quiz-crumb mono">STAGE {quiz.stage} CHECKPOINT</p>
    <h1>{appStore.t(quiz.title)}</h1>
    <p>{appStore.t(quiz.description)}</p>
    {#if submitted}
      <div class="score-banner" class:perfect={score === quiz.questions.length}>
        <strong class="mono tabular">{score} / {quiz.questions.length}</strong>
        <span>
          {score === quiz.questions.length
            ? appStore.locale === 'vi' ? 'Tuyệt đối! Toàn bộ bất biến đã thông suốt.' : 'Perfect score!'
            : appStore.locale === 'vi' ? 'Xem giải thích STE100 bên dưới và làm lại.' : 'Review explanations below and retry.'}
        </span>
      </div>
    {/if}
  </header>

  <form class="question-list" onsubmit={handleSubmit}>
    {#each quiz.questions as q, idx (q.id)}
      {@const correct = submitted && isQuestionCorrect(q.id)}
      {@const wrong = submitted && !isQuestionCorrect(q.id)}
      <section class="q-card card" class:correct class:wrong>
        <div class="q-meta">
          <span class="mono">Q{idx + 1}</span>
          {#if submitted}
            <span class="q-badge" class:ok={correct}>
              {correct ? '✓ Correct' : '✕ Review'}
            </span>
          {/if}
        </div>

        <h2>{appStore.t(q.prompt)}</h2>

        {#if q.kind === 'input'}
          <label for={`quiz-in-${q.id}`} class="visually-hidden">{appStore.t(q.prompt)}</label>
          <input
            id={`quiz-in-${q.id}`}
            type="text"
            class="q-input mono"
            autocomplete="off"
            spellcheck="false"
            placeholder={q.placeholder ?? ''}
            value={inputAnswers[q.id] ?? ''}
            oninput={(e) => (inputAnswers = { ...inputAnswers, [q.id]: (e.target as HTMLInputElement).value })}
          />
        {:else}
          <div class="choice-group" role="radiogroup" aria-label={appStore.t(q.prompt)}>
            {#each q.options as opt, oIdx (oIdx)}
              <label class="choice-opt" class:selected={choiceAnswers[q.id] === oIdx}>
                <input
                  type="radio"
                  name={q.id}
                  checked={choiceAnswers[q.id] === oIdx}
                  onchange={() => (choiceAnswers = { ...choiceAnswers, [q.id]: oIdx })}
                />
                <span>{appStore.t(opt)}</span>
              </label>
            {/each}
          </div>
        {/if}

        {#if submitted}
          <div class="explain-box">
            {#if q.kind === 'input' && wrong}
              <div class="ans-sample mono">Expected: {q.exampleAnswer}</div>
            {/if}
            <p>{appStore.t(q.explanation)}</p>
          </div>
        {/if}
      </section>
    {/each}

    <div class="quiz-actions">
      <button type="submit" class="btn-primary">
        {appStore.locale === 'vi' ? 'Nộp bài & Lưu SQLite' : 'Submit & Save Score'}
      </button>
      {#if submitted}
        <button type="button" class="btn-secondary" onclick={resetQuiz}>
          {appStore.locale === 'vi' ? 'Làm lại' : 'Retry'}
        </button>
        <button type="button" class="btn-secondary" onclick={() => appStore.openChapter(quiz.relatedChapterId, 0)}>
          {appStore.locale === 'vi' ? `Mở ${quiz.relatedChapterId}` : `Open ${quiz.relatedChapterId}`}
        </button>
      {/if}
    </div>
  </form>
</article>

<style>
  .quiz-view { max-width: 820px; margin: 0 auto; display: flex; flex-direction: column; gap: 14px; }
  .quiz-header { padding: 18px 20px; }
  .quiz-crumb { margin: 0 0 4px; font-size: 0.74rem; font-weight: 800; color: var(--accent); }
  .quiz-header h1 { margin: 0; font-size: 1.35rem; }
  .quiz-header p { margin: 6px 0 0; color: var(--muted); font-size: 0.9rem; }
  .score-banner { margin-top: 12px; padding: 10px 12px; border-radius: 8px; background: var(--paper-elevated); display: flex; gap: 12px; align-items: center; }
  .score-banner.perfect { background: var(--sage-tint); color: var(--sage); }
  .question-list { display: flex; flex-direction: column; gap: 12px; }
  .q-card { padding: 16px 18px; display: flex; flex-direction: column; gap: 10px; }
  .q-card.correct { border-color: var(--sage); }
  .q-card.wrong { border-color: var(--danger); }
  .q-meta { display: flex; justify-content: space-between; font-size: 0.75rem; font-weight: 700; color: var(--muted); }
  .q-badge.ok { color: var(--sage); }
  .q-card h2 { margin: 0; font-size: 1rem; }
  .q-input { padding: 8px 10px; border-radius: 7px; border: 1px solid var(--rule-strong); background: var(--paper-elevated); }
  .choice-group { display: flex; flex-direction: column; gap: 7px; }
  .choice-opt { display: flex; align-items: center; gap: 9px; padding: 8px 10px; border-radius: 7px; border: 1px solid var(--rule); background: var(--paper); cursor: pointer; font-size: 0.9rem; }
  .choice-opt.selected { border-color: var(--accent); background: var(--accent-tint); }
  .explain-box { padding: 10px 12px; border-radius: 7px; background: var(--paper-elevated); font-size: 0.85rem; }
  .explain-box p { margin: 0; }
  .ans-sample { font-size: 0.78rem; color: var(--accent); margin-bottom: 4px; }
  .quiz-actions { display: flex; gap: 8px; flex-wrap: wrap; }
</style>
