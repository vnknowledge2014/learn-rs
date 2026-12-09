import { getChapterMeta, getTrackMeta } from '../curriculum/meta';
import type { TrackId } from '../curriculum/types';
import type { ExperienceLevel, RoadmapStepRecord } from '../db/repository';

export interface SmartRoadmapInput {
  targetTrack: TrackId;
  experienceLevel: ExperienceLevel;
  goals: string;
  completedChapters: string[];
  locale: 'vi' | 'en';
}

export interface GeneratedRoadmap {
  title: string;
  targetTrack: TrackId;
  experienceLevel: ExperienceLevel;
  summary: string;
  steps: Omit<RoadmapStepRecord, 'id' | 'roadmapId' | 'position'>[];
}

export function generateSmartRoadmap(input: SmartRoadmapInput): GeneratedRoadmap {
  const { targetTrack, experienceLevel, goals, completedChapters, locale } = input;
  const doneSet = new Set(completedChapters);
  const vi = locale === 'vi';
  const track = getTrackMeta(targetTrack) ?? getTrackMeta('A')!;

  const statusFor = (chapterId: string | null): RoadmapStepRecord['status'] =>
    chapterId && doneSet.has(chapterId) ? 'done' : 'pending';

  const makeChapterStep = (
    phase: string,
    chapterId: string,
    rationaleVi: string,
    rationaleEn: string,
    estMinutes = 30,
  ): Omit<RoadmapStepRecord, 'id' | 'roadmapId' | 'position'> => {
    const meta = getChapterMeta(chapterId);
    return {
      phase,
      title: meta ? (vi ? meta.shortTitle : meta.titleEn) : chapterId,
      rationale: vi ? rationaleVi : rationaleEn,
      chapterId,
      resourceUrl: null,
      resourceTitle: null,
      commandHint: meta?.cargoCmd ?? null,
      estMinutes,
      status: statusFor(chapterId),
      notes: '',
    };
  };

  const steps: Omit<RoadmapStepRecord, 'id' | 'roadmapId' | 'position'>[] = [];

  // Stage I Foundations (adapted to experienceLevel)
  if (experienceLevel === 'absolute_beginner') {
    const p1 = vi ? 'Chặng I · Máy tính & Cú pháp (Tuần 1)' : 'Stage I · Basics & Memory (Week 1)';
    steps.push(
      makeChapterStep(
        p1,
        'ch01',
        'Nắm CPU, RAM, Stack và Heap bằng ví dụ vật lý trước khi viết code.',
        'Build a physical model of CPU, RAM, bits, and bytes.',
        20,
      ),
      makeChapterStep(
        p1,
        'ch05',
        'Phân biệt Stack vs Heap để hiểu gốc rễ của Ownership.',
        'Compare Stack frames vs Heap allocations before Ownership.',
        25,
      ),
    );
  }

  if (experienceLevel !== 'rust_basics') {
    const p2 = vi ? 'Chặng I · Sở hữu & Vay mượn (Tuần 2)' : 'Stage I · Ownership & Lifetimes (Week 2)';
    steps.push(
      makeChapterStep(
        p2,
        'ch06',
        'Làm chủ Quy tắc Sở hữu, Move vs Copy và mã lỗi E0382.',
        'Master Ownership, Move vs Copy, and compiler error E0382.',
        30,
      ),
      makeChapterStep(
        p2,
        'ch07',
        'Dùng &T và &mut T đúng luật Độc quyền truy cập (E0502).',
        'Apply Aliasing XOR Mutability with &T and &mut T (E0502).',
        30,
      ),
      makeChapterStep(
        p2,
        'ch08',
        'Đọc đúng vùng sống \'a để tránh con trỏ lơ lửng (E0597).',
        'Verify reference lifetimes and avoid dangling references (E0597).',
        30,
      ),
      makeChapterStep(
        p2,
        'ch11',
        'Thay thế panic! bằng Result<T, E> và toán tử ?.',
        'Handle errors safely with Result<T, E> and the ? operator.',
        25,
      ),
    );
  }

  const pFp = vi ? 'Chặng I · Lập trình hàm & Kiểu (Tuần 3)' : 'Stage I · Functional Rust & Types (Week 3)';
  steps.push(
    makeChapterStep(
      pFp,
      'ch16',
      'Xây đường ống Iterator không cấp phát thừa qua map, filter_map, fold.',
      'Build zero-overhead lazy Iterator pipelines with map and fold.',
      25,
    ),
    makeChapterStep(
      pFp,
      'ch18',
      'Kiểm chứng luật kết hợp và đơn vị của Semigroup/Monoid bằng cargo test.',
      'Prove Semigroup and Monoid laws using executable unit tests.',
      30,
    ),
    makeChapterStep(
      pFp,
      'ch20',
      'Dùng Newtype và Typestate khóa trạng thái sai ngay lúc biên dịch.',
      'Use Newtype and Typestate to make invalid states uncompilable.',
      30,
    ),
  );

  // Track-specific Stage II/III chapters (select key milestones + Capstone)
  const trackPhase = vi
    ? `${track.title.vi} (Chặng chuyên sâu)`
    : `${track.title.en} (Specialist Track)`;

  const selectedTrackIds =
    track.chapterIds.length <= 6
      ? track.chapterIds
      : [
          track.chapterIds[0],
          track.chapterIds[Math.floor(track.chapterIds.length * 0.35)],
          track.chapterIds[Math.floor(track.chapterIds.length * 0.7)],
          track.capstoneId,
        ].filter((v, i, arr) => arr.indexOf(v) === i);

  for (const cid of selectedTrackIds) {
    if (steps.some((s) => s.chapterId === cid)) continue;
    const isCap = cid === track.capstoneId;
    steps.push(
      makeChapterStep(
        trackPhase,
        cid,
        isCap
          ? `Đại dự án tốt nghiệp của nhánh ${track.id}: nối mọi mảnh thành hệ thống chạy end-to-end.`
          : `Học cơ chế cốt lõi và chạy kiểm thử của ${cid} cho nhánh ${track.id}.`,
        isCap
          ? `Track ${track.id} capstone: connect all primitives end-to-end.`
          : `Study core mechanism and run crate tests for Track ${track.id}.`,
        isCap ? 45 : 35,
      ),
    );
  }

  // Final verification step
  const pVerify = vi ? 'Kiểm chứng Toàn diện' : 'Final Verification';
  steps.push({
    phase: pVerify,
    title: vi ? `Chạy ${track.starterCmd} & Đối chiếu Từ điển` : `Run ${track.starterCmd} & Verify Invariants`,
    rationale: vi
      ? 'Xác nhận mọi bất biến chạy xanh với `cargo test` trước khi sang nhánh tiếp theo.'
      : 'Confirm all crate tests pass deterministically before moving to the next track.',
    chapterId: track.capstoneId,
    resourceUrl: 'https://doc.rust-lang.org/book/',
    resourceTitle: 'The Rust Programming Language',
    commandHint: `cargo test -p ${track.capstoneId}`,
    estMinutes: 20,
    status: statusFor(track.capstoneId),
    notes: '',
  });

  const cleanGoal = goals.trim();
  const title = vi
    ? `Lộ trình Rust · ${track.title.vi}`
    : `Rust Roadmap · ${track.title.en}`;
  const summary = vi
    ? `${steps.length} chặng cho trình độ ${experienceLevel}${cleanGoal ? ` · Mục tiêu: ${cleanGoal}` : ''}. ${track.caveat.vi}`
    : `${steps.length} steps for level ${experienceLevel}${cleanGoal ? ` · Goal: ${cleanGoal}` : ''}. ${track.caveat.en}`;

  return {
    title,
    targetTrack,
    experienceLevel,
    summary,
    steps,
  };
}
