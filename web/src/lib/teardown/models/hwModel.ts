import type { TeardownParams, TeardownStateEval } from '../types';

export interface HwEvalState {
  hwMode: 'mcu' | 'fpga';
  dmaEnabled: boolean;
  stackKb: number;
  staticKb: number;
  sramUsedKb: number;
  sramBudgetKb: number;
  sramOverflow: boolean;
  clkMhz: number;
  lutDepth: number;
  periodNs: number;
  pathDelayNs: number;
  timingSlackNs: number;
  timingPass: boolean;
}

export function evaluateHwModel(params: TeardownParams): TeardownStateEval<HwEvalState> {
  const hwMode = params.hwMode === 'mcu' ? 'mcu' : 'fpga';
  const dmaEnabled = params.dmaEnabled !== false;
  const stackKb = Math.max(2, Math.min(24, Number(params.stackKb ?? 8)));
  const staticKb = Math.max(4, Math.min(16, Number(params.staticKb ?? 10)));
  const clkMhz = Math.max(25, Math.min(300, Number(params.clkMhz ?? 120)));
  const lutDepth = Math.max(1, Math.min(6, Number(params.lutDepth ?? 3)));

  const sramBudgetKb = 32;
  const sramUsedKb = stackKb + staticKb;
  const sramOverflow = sramUsedKb > sramBudgetKb;

  const periodNs = Number((1000 / clkMhz).toFixed(2));
  const pathDelayNs = Number((0.9 + lutDepth * 1.15).toFixed(2));
  const timingSlackNs = Number((periodNs - pathDelayNs).toFixed(2));
  const timingPass = timingSlackNs >= 0;

  const cpuBusyPct = hwMode === 'mcu' ? (dmaEnabled ? 12 : 84) : 0;

  const verdict =
    hwMode === 'mcu'
      ? sramOverflow
        ? {
            tone: 'danger' as const,
            title: {
              vi: `Tràn bộ nhớ SRAM 32 KB (${sramUsedKb} KB / 32 KB)`,
              en: `32 KB SRAM Overflow (${sramUsedKb} KB / 32 KB)`,
            },
            detail: {
              vi: 'Trong `no_std` không có OS quản lý RAM ảo: stack va chạm biến tĩnh `.bss`. Giảm kích thước buffer ngay.',
              en: 'Without virtual memory in `no_std`, stack collides into static globals. Shrink stack arrays immediately.',
            },
          }
        : !dmaEnabled
          ? {
              tone: 'accent' as const,
              title: {
                vi: 'CPU Polling tốn 84% chu kỳ copy từng byte qua MMIO',
                en: 'CPU Polling Consumes 84% Cycles Copying MMIO Bytes',
              },
              detail: {
                vi: 'Bật DMA Zero-CPU để bộ điều khiển DMA đẩy gói giữa SRAM↔SPI/UART while CPU ngủ.',
                en: 'Enable DMA Zero-CPU Bypass so hardware moves peripheral frames directly into SRAM.',
              },
            }
          : {
              tone: 'good' as const,
              title: {
                vi: 'MCU no_std An toàn · DMA Zero-CPU · Dư vùng đệm SRAM',
                en: 'Safe MCU no_std · DMA Active · Clean SRAM Margin',
              },
              detail: {
                vi: 'Ngân sách SRAM cố định nằm gọn trong 32 KB và DMA giải phóng 88% thời gian lõi Cortex-M.',
                en: 'Static + Stack footprint fits cleanly inside 32 KB while DMA offloads data transfers.',
              },
            }
      : !timingPass
        ? {
            tone: 'danger' as const,
            title: {
              vi: `Vi phạm Timing FPGA (Slack âm ${timingSlackNs} ns ở ${clkMhz} MHz)`,
              en: `FPGA Timing Violation (Negative Slack ${timingSlackNs} ns @ ${clkMhz} MHz)`,
            },
            detail: {
              vi: 'Tín hiệu tổ hợp qua nhiều tầng LUT không kịp ổn định trước cạnh xung Flip-Flop. Cắt thanh ghi Pipeline để hạ LUT depth.',
              en: 'Combinational path misses the Flip-Flop setup window. Insert pipeline registers or lower clock speed.',
            },
          }
        : {
            tone: 'good' as const,
            title: {
              vi: `FPGA Đạt chuẩn Timing (+${timingSlackNs} ns Slack) · Xử lý song song cứng`,
              en: `FPGA Timing Met (+${timingSlackNs} ns Slack) · Parallel Fabric`,
            },
            detail: {
              vi: 'Mọi đường tín hiệu LUT4 về Flip-Flop trong 1 chu kỳ xung nhịp với độ trễ xác định.',
              en: 'All parallel LUT4 slices settle cleanly inside the clock period with positive setup slack.',
            },
          };

  return {
    metrics: [
      {
        id: 'sram-budget',
        label: { vi: 'Ngân sách 32KB SRAM (MCU)', en: '32KB SRAM Footprint' },
        value: `${sramUsedKb}/32`,
        unit: 'KB',
        tone: sramOverflow ? 'danger' : sramUsedKb >= 26 ? 'accent' : 'good',
        barPct: Math.min(100, Math.round((sramUsedKb / sramBudgetKb) * 100)),
      },
      {
        id: 'timing-slack',
        label: { vi: 'Timing Slack (FPGA)', en: 'FPGA Setup Slack' },
        value: `${timingSlackNs >= 0 ? '+' : ''}${timingSlackNs}`,
        unit: `ns (T=${periodNs}ns)`,
        tone: timingPass ? 'good' : 'danger',
        barPct: Math.min(100, Math.round((pathDelayNs / Math.max(1, periodNs)) * 100)),
      },
      {
        id: 'path-delay',
        label: { vi: 'Độ trễ đường Critical Path', en: 'Critical Path Delay' },
        value: `${pathDelayNs}`,
        unit: `ns (${lutDepth} LUTs)`,
        tone: timingPass ? 'accent' : 'danger',
        barPct: Math.min(100, Math.round((lutDepth / 6) * 100)),
      },
      {
        id: 'dma-cpu',
        label: { vi: 'Chế độ I/O / CPU Load', en: 'CPU Busy / Transfer Mode' },
        value: hwMode === 'fpga' ? '0%' : `${cpuBusyPct}%`,
        unit: hwMode === 'fpga' ? 'Hardwired Parallel' : dmaEnabled ? 'DMA Bypass' : 'Polling',
        tone: hwMode === 'fpga' || dmaEnabled ? 'good' : 'accent',
        barPct: hwMode === 'fpga' ? 10 : cpuBusyPct,
      },
    ],
    verdict,
    state: {
      hwMode,
      dmaEnabled,
      stackKb,
      staticKb,
      sramUsedKb,
      sramBudgetKb,
      sramOverflow,
      clkMhz,
      lutDepth,
      periodNs,
      pathDelayNs,
      timingSlackNs,
      timingPass,
    },
  };
}
