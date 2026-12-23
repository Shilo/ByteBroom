export type Situation = 'saved' | 'edit' | 'newFile' | 'busy';
export type Fate = 'good' | 'bin' | 'stays' | 'look';
export interface Decision {
  packages: Fate;
  copy: Fate;
  reason: 'keep.edits' | 'item.newFiles' | 'keep.busy' | null;
}

// core/src/scan/judge.rs:16, 145–194 (packages), 235–275 (copy), 283–319 (extra files).
// src/groups.ts:42–43 marks new files for individual review. Other eligibility checks
// are assumed to pass. In the edit case the last write was outside the busy window.
export const decisions: Record<Situation, Decision> = {
  saved: { packages: 'good', copy: 'bin', reason: null },
  edit: { packages: 'good', copy: 'stays', reason: 'keep.edits' },
  newFile: { packages: 'good', copy: 'look', reason: 'item.newFiles' },
  busy: { packages: 'stays', copy: 'stays', reason: 'keep.busy' },
};
