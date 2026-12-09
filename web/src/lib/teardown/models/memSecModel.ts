import type { TeardownParams, TeardownStateEval } from '../types';

export type MemSecVerdictCode =
  | 'SAFE'
  | 'RUST_BOUNDS_PANIC'
  | 'CANARY_TRIPPED'
  | 'NX_DEP_BLOCKED'
  | 'RIP_HIJACKED_ROP';

export interface MemSecEvalState {
  payloadBytes: number;
  rustBoundsCheck: boolean;
  stackCanary: boolean;
  nxEnabled: boolean;
  overflowBytes: number;
  canaryCorrupted: boolean;
  savedRbpCorrupted: boolean;
  ripCorrupted: boolean;
  verdictCode: MemSecVerdictCode;
}

export function evaluateMemSecModel(params: TeardownParams): TeardownStateEval<MemSecEvalState> {
  const payloadBytes = Math.max(8, Math.min(64, Number(params.payloadBytes ?? 44)));
  const rustBoundsCheck = Boolean(params.rustBoundsCheck);
  const stackCanary = params.stackCanary !== false;
  const nxEnabled = params.nxEnabled !== false;

  // Stack layout: buf[0..32], canary[32..40], saved_rbp[40..48], ret_addr(RIP)[48..56]
  const effectiveWriteBytes = rustBoundsCheck && payloadBytes > 32 ? 32 : payloadBytes;
  const overflowBytes = Math.max(0, payloadBytes - 32);

  const canaryCorrupted = !rustBoundsCheck && effectiveWriteBytes > 32;
  const savedRbpCorrupted = !rustBoundsCheck && effectiveWriteBytes > 40;
  const ripCorrupted = !rustBoundsCheck && effectiveWriteBytes > 48;

  let verdictCode: MemSecVerdictCode = 'SAFE';
  if (payloadBytes <= 32) {
    verdictCode = 'SAFE';
  } else if (rustBoundsCheck) {
    verdictCode = 'RUST_BOUNDS_PANIC';
  } else if (stackCanary && canaryCorrupted) {
    verdictCode = 'CANARY_TRIPPED';
  } else if (ripCorrupted && nxEnabled) {
    verdictCode = 'NX_DEP_BLOCKED';
  } else if (ripCorrupted) {
    verdictCode = 'RIP_HIJACKED_ROP';
  }

  const verdict =
    verdictCode === 'SAFE'
      ? {
          tone: 'good' as const,
          title: {
            vi: 'An toàn: Dữ liệu nằm gọn trong buf[0..32]',
            en: 'Safe Write: Payload Fits Inside buf[0..32]',
          },
          detail: {
            vi: 'Không tràn ranh giới 32 byte; Stack Canary và con trỏ trả về RIP hoàn toàn nguyên vẹn.',
            en: 'Zero bytes cross the 32-byte boundary; Stack Canary and RIP stay intact.',
          },
        }
      : verdictCode === 'RUST_BOUNDS_PANIC'
        ? {
            tone: 'good' as const,
            title: {
              vi: 'Rust Safe Check chặn đứng tràn bộ đệm ở byte #32',
              en: 'Rust Bounds Check Halts Overflow at Byte 32',
            },
            detail: {
              vi: `Slice check phát hiện payload ${payloadBytes}B > 32B và ngắt bằng Panic trước khi ghi vào vùng Canary/RIP.`,
              en: `Slice bounds check catches ${payloadBytes}B > 32B and panics cleanly before touching Canary or RIP.`,
            },
          }
        : verdictCode === 'CANARY_TRIPPED'
          ? {
              tone: 'accent' as const,
              title: {
                vi: 'Stack Canary phát hiện tham nhũng (SIGABRT)',
                en: 'Stack Canary Detected Corruption (SIGABRT)',
              },
              detail: {
                vi: 'Giáp Canary ở byte 32–40 bị ghi đè khiến hàm hủy bỏ trước `ret`, chặn chi phối RIP trực tiếp.',
                en: 'Modified canary guard triggers abort before `ret`, mitigating naive RIP hijack.',
              },
            }
          : verdictCode === 'NX_DEP_BLOCKED'
            ? {
                tone: 'accent' as const,
                title: {
                  vi: 'RIP bị ghi đè — NX/DEP chặn Shellcode (chỉ còn ROP)',
                  en: 'RIP Overwritten — NX/DEP Blocks Stack Shellcode (ROP Only)',
                },
                detail: {
                  vi: 'Không có Canary/Bounds check nên RIP đã bị bẻ lái; cờ NX ngăn chạy mã trên Stack nhưng kẻ tấn công vẫn có thể nối chuỗi ROP.',
                  en: 'Without bounds check or Canary, attacker steers RIP; NX prevents stack shellcode, forcing Return-Oriented Programming.',
                },
              }
            : {
                tone: 'danger' as const,
                title: {
                  vi: 'NGUY HIỂM: RIP Hijacked! Chiếm quyền luồng thực thi',
                  en: 'CRITICAL: RIP Hijacked! Full Control-Flow Takeover',
                },
                detail: {
                  vi: 'Payload ghi xuyên Canary + Saved RBP + RIP khi cả kiểm tra biên, Canary và NX đều tắt.',
                  en: 'Unchecked write smashes through Saved RBP and RIP with Bounds Check, Canary, and NX disabled.',
                },
              };

  return {
    metrics: [
      {
        id: 'payload',
        label: { vi: 'Payload ghi vào Stack', en: 'Stack Write Payload' },
        value: `${payloadBytes}`,
        unit: '/ 32 B limit',
        tone: overflowBytes === 0 || rustBoundsCheck ? 'good' : 'danger',
        barPct: Math.min(100, Math.round((payloadBytes / 64) * 100)),
      },
      {
        id: 'canary',
        label: { vi: 'Vùng bảo vệ Canary (32–40B)', en: 'Stack Canary (32–40B)' },
        value: rustBoundsCheck ? 'SHIELDED' : canaryCorrupted ? 'CORRUPTED' : 'INTACT',
        tone: rustBoundsCheck || !canaryCorrupted ? 'good' : 'danger',
        barPct: canaryCorrupted ? 100 : 12,
      },
      {
        id: 'rip',
        label: { vi: 'Return Address RIP (48–56B)', en: 'Return Address RIP' },
        value: rustBoundsCheck ? 'PROTECTED' : ripCorrupted ? 'HIJACKED' : 'CLEAN',
        tone: ripCorrupted && !rustBoundsCheck ? 'danger' : 'good',
        barPct: ripCorrupted && !rustBoundsCheck ? 100 : 10,
      },
      {
        id: 'verdict-code',
        label: { vi: 'Phán quyết An toàn', en: 'Security Verdict' },
        value: verdictCode,
        tone: verdict.tone,
      },
    ],
    verdict,
    state: {
      payloadBytes,
      rustBoundsCheck,
      stackCanary,
      nxEnabled,
      overflowBytes,
      canaryCorrupted,
      savedRbpCorrupted,
      ripCorrupted,
      verdictCode,
    },
  };
}
