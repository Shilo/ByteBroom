import { findAdvisers } from './backend';
import type { Adviser } from './model';

/** Those that need an API key. */
export const SERVICES: Adviser[] = ['claudeKey', 'openAiKey', 'deepSeekKey'];

const look = () =>
  findAdvisers().catch((error): Adviser[] => {
    console.error(error);
    return [];
  });

/** Looked up early, so that the offer is there when the review opens. */
let found = look();
export const advisers = () => found;
export const lookAgain = () => (found = look());
