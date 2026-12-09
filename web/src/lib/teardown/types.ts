import type { BilingualText } from '../curriculum/types';

export type TeardownId =
  | 'cpu-cache-pipeline'
  | 'gpu-sm-banks'
  | 'db-storage-engine'
  | 'mcu-fpga-slice'
  | 'llm-paged-attention'
  | 'memory-rop-tower';

export type CutawayMode = 'solid' | 'glass' | 'exploded';
export type QualityTier = 'high' | 'lite';
export type CameraPreset = 'iso' | 'front' | 'top' | 'inside';

export type TeardownParamValue = number | string | boolean;
export type TeardownParams = Record<string, TeardownParamValue>;

export type TeardownControlSpec =
  | {
      kind: 'slider';
      key: string;
      label: BilingualText;
      min: number;
      max: number;
      step: number;
      unit?: string;
    }
  | {
      kind: 'choice';
      key: string;
      label: BilingualText;
      options: Array<{ value: string | number; label: BilingualText }>;
    }
  | {
      kind: 'toggle';
      key: string;
      label: BilingualText;
      hint?: BilingualText;
    };

export interface TeardownMetric {
  id: string;
  label: BilingualText;
  value: string;
  unit?: string;
  tone?: 'normal' | 'accent' | 'good' | 'danger';
  barPct?: number;
}

export interface TeardownStateEval<TState = unknown> {
  metrics: TeardownMetric[];
  verdict: {
    tone: 'good' | 'accent' | 'danger';
    title: BilingualText;
    detail: BilingualText;
  };
  state: TState;
}

export interface TeardownTourBeat {
  id: string;
  label: BilingualText;
  caption: BilingualText;
  cutaway: CutawayMode;
  camera: CameraPreset;
  patch: TeardownParams;
  holdMs: number;
}

export interface TeardownMeta {
  id: TeardownId;
  chapters: string[];
  badge: string;
  title: BilingualText;
  subtitle: BilingualText;
  defaultParams: TeardownParams;
  chapterPresets?: Record<string, TeardownParams>;
  controls: TeardownControlSpec[];
  tourBeats: TeardownTourBeat[];
}

export interface TeardownSceneHandle {
  update(params: TeardownParams, cutaway: CutawayMode, theme: 'light' | 'dark', dt: number): void;
  setCameraPreset(preset: CameraPreset): void;
  dispose(): void;
}
