import type { DiagramKind } from '../curriculum/types';

export interface StackFrameSlot {
  name: string;
  typeName: string;
  value: string;
  moved: boolean;
  heapId?: string;
  scopeDepth: number;
}

export interface HeapBlockSlot {
  id: string;
  label: string;
  bytes: number;
  capacity: number;
  owner: string;
  freed: boolean;
  immutableBorrows: string[];
  mutableBorrow: string | null;
}

export interface LifetimesState {
  outerEnd: number;
  innerStart: number;
  innerEnd: number;
  refTarget: 'outer' | 'inner';
  danglingError: boolean;
}

export interface PipelineItem {
  val: number;
  ok: boolean;
  err?: string;
}

export interface PipelineState {
  items: PipelineItem[];
  filterEven: boolean;
  multiplyBy: number;
  useAndThen: boolean;
  lastResults: string[];
}

export interface AsyncTaskSlot {
  id: string;
  name: string;
  state: 'ready' | 'pending' | 'done';
}

export interface AsyncRuntimeState {
  tasks: AsyncTaskSlot[];
  channelCap: number;
  channelQueue: string[];
  backpressure: boolean;
}

export interface AgentCoreState {
  turn: number;
  policy: 'Allow' | 'Ask' | 'Deny';
  kvPrefixFrozen: boolean;
  eventLog: string[];
  merkleHash: string;
  effects: string[];
}

export interface LabHistoryEntry {
  command: string;
  output: string;
  error: string | null;
  errorCode?: string | null;
}

export interface RustLabState {
  diagramKind: DiagramKind;
  chapterId: string;
  stackFrames: StackFrameSlot[];
  heapBlocks: HeapBlockSlot[];
  lifetimes: LifetimesState;
  pipeline: PipelineState;
  runtime: AsyncRuntimeState;
  agentCore: AgentCoreState;
  lastErrorCode: string | null;
  lastAction: string;
  history: LabHistoryEntry[];
}

export interface RustLabCommandResult {
  nextState: RustLabState;
  output: string;
  error: string | null;
  errorCode: string | null;
}
