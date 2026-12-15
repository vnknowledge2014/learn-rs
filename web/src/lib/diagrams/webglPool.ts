export const MAX_WEBGL_SLOTS = 2;

interface WebglSlotEntry {
  id: string;
  evict: () => void;
}

const activeSlots: WebglSlotEntry[] = [];

export function acquireWebglSlot(id: string, onEvict: () => void): () => void {
  const existingIdx = activeSlots.findIndex((s) => s.id === id);
  if (existingIdx >= 0) {
    activeSlots.splice(existingIdx, 1);
    activeSlots.push({ id, evict: onEvict });
    return () => releaseWebglSlot(id);
  }

  while (activeSlots.length >= MAX_WEBGL_SLOTS) {
    const oldest = activeSlots.shift();
    if (oldest) {
      try {
        oldest.evict();
      } catch {
        // Ignore eviction errors on unmounting components
      }
    }
  }

  activeSlots.push({ id, evict: onEvict });
  return () => releaseWebglSlot(id);
}

export function releaseWebglSlot(id: string): void {
  const idx = activeSlots.findIndex((s) => s.id === id);
  if (idx >= 0) {
    activeSlots.splice(idx, 1);
  }
}

export function getActiveWebglCount(): number {
  return activeSlots.length;
}
