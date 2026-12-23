import { describe, expect, it } from 'vitest';
import { decisions, type Situation } from './rules';

describe('the project copy in the showcase', () => {
  it.each([
    ['saved', 'good', 'bin', null],
    ['edit', 'good', 'stays', 'keep.edits'],
    ['newFile', 'good', 'look', 'item.newFiles'],
    ['busy', 'stays', 'stays', 'keep.busy'],
  ] as const)('%s keeps the correct files', (situation: Situation, packages, copy, reason) => {
    expect(decisions[situation]).toEqual({ packages, copy, reason });
  });
});
