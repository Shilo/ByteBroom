import { t } from './i18n';
import { projectName } from './groups';
import type { Item } from './model';
import { appName, itemName, placeOf } from './text';

/** Where a match starts and ends in a text, for `slice`. */
export type Mark = [start: number, end: number];

export interface Found {
  ids: ReadonlySet<number>;
  /** Nothing has the words as they were typed. These names only look like them. */
  similar: boolean;
  /** The parts of a name or a path that match, in order and never overlapping. */
  marks: (text: string) => Mark[];
  /** The paths that a word was found in and nowhere else. Without them nobody can see why the row is here. */
  paths: (item: Item) => string[];
}

interface Token {
  text: string;
  start: number;
  /** The first one after a slash. */
  first: boolean;
}

/** The texts of one row, ready to compare. */
interface Row {
  names: string;
  tokens: { name: string; list: Token[] }[];
  path: string;
  projectPath: string;
  /** With a space in front, because only the start of a word counts here. */
  app: string;
}

/** Letter case, accents, and what stands between two words make no difference. */
const fold = (text: string) =>
  text.toLowerCase().normalize('NFD').replace(/[\u0300-\u036f]/g, '').replace(/[-_/\\.\s]/g, ' ');

/** For each folded character, where it stands in the text as people see it. */
function places(text: string): number[] {
  const at: number[] = [];
  let index = 0;
  for (const char of text) {
    for (let n = fold(char).length; n > 0; n--) at.push(index);
    index += char.length;
  }
  return [...at, index];
}

function tokensOf(text: string): Token[] {
  // A slash starts a new folder name, so here it has to differ from a dash.
  const folded = fold(text.replace(/[\\/]/g, '\u0001'));
  const list: Token[] = [];
  let first = true;
  for (const { 0: own, index } of folded.matchAll(/\u0001|[^ \u0001]+/g)) {
    if (own !== '\u0001') list.push({ text: own, start: index, first });
    first = own === '\u0001';
  }
  return list;
}

/** Rows stay the same for a whole scan, and only new ones cost time. */
const rows = new WeakMap<Item, Row>();

function rowOf(item: Item): Row {
  let row = rows.get(item);
  if (!row) {
    const names = [itemName(item), projectName(item), item.copy ?? ''];
    row = {
      names: names.map(fold).join('\n'),
      tokens: names.map((name) => ({ name, list: tokensOf(name) })),
      path: fold(placeOf(item)),
      projectPath: fold(item.projectPath),
      app: item.app ? ` ${fold(appName(item.app))}` : '',
    };
    rows.set(item, row);
  }
  return row;
}

/** Only spaces part words, so "kettle-api" has to stand together. A path copied in File Explorer has quotes. */
const wordsOf = (typed: string) => typed.replaceAll('"', '').split(/\s+/).map((word) => fold(word).trim()).filter(Boolean);

const digits = (text: string) => text.replace(/\D/g, '');

/** How many slips lead from one word to the other: a missing, extra, swapped, or wrong letter. */
function slips(a: string, b: string, wrongLetter: number): number {
  let [before, last] = [[] as number[], Array.from({ length: b.length + 1 }, (_, n) => n)];
  for (let i = 1; i <= a.length; i++) {
    const next = [i];
    for (let j = 1; j <= b.length; j++) {
      next[j] = Math.min(last[j] + 1, next[j - 1] + 1, last[j - 1] + (a[i - 1] === b[j - 1] ? 0 : wrongLetter));
      if (i > 1 && j > 1 && a[i - 1] === b[j - 2] && a[i - 2] === b[j - 1]) next[j] = Math.min(next[j], before[j - 2] + 1);
    }
    [before, last] = [last, next];
  }
  return last[b.length];
}

/**
 * Short words are close to too many others ("mode" and "model"), so four letters may only be swapped and a wrong letter
 * counts from seven on. The first letter has to be right or swapped with the second. Every number has to be right:
 * "page-7" and "page-8" are two different things.
 */
function isTypo(word: string, name: string): boolean {
  const shorter = Math.min(word.length, name.length);
  const allowed = shorter < 4 ? 0 : shorter < 10 ? 1 : 2;
  if (allowed === 0 || Math.abs(word.length - name.length) > (shorter === 4 ? 0 : allowed)) return false;
  if (word[0] !== name[0] && (word[0] !== name[1] || word[1] !== name[0])) return false;
  return digits(word) === digits(name) && slips(word, name, shorter < 7 ? 2 : 1) <= allowed;
}

/**
 * "nm" and "kapi": each word of a folder name gives its first letter or all of it. No word may be left out, only a
 * number at the end. A word with a number in it counts only in full.
 */
function firstLetters(word: string, tokens: Token[], at: number, taken: Mark[] = []): Mark[] | null {
  const token = tokens[at];
  const ended = !token || (taken.length > 0 && token.first);
  if (word === '' && taken.length > 1) {
    const last = ended || ((!tokens[at + 1] || tokens[at + 1].first) && /\d/.test(token.text));
    return last ? taken : null;
  }
  if (ended || word[0] !== token.text[0]) return null;
  for (const length of /\d/.test(token.text) ? [token.text.length] : [token.text.length, 1]) {
    if (!word.startsWith(token.text.slice(0, length))) continue;
    const rest = firstLetters(word.slice(length), tokens, at + 1, [...taken, [token.start, token.start + length]]);
    if (rest) return rest;
  }
  return null;
}

/** Where a name looks like the word, or null. `word` has no spaces. */
function similarIn(word: string, tokens: Token[]): Mark[] | null {
  for (let from = 0; from < tokens.length; from++) {
    const { text, start, first } = tokens[from];
    // Every rule below needs this, and it spares most of the work.
    if (text[0] !== word[0] && text[0] !== word[1]) continue;
    let run = '';
    for (let to = from; to < tokens.length && run.length < word.length + 2; to++) {
      const own = tokens[to];
      const end = own.start + word.length - run.length;
      run += own.text;
      // The same letters, only without what stands between the words. It may not cut a number short.
      if (word.length > 3 && run.startsWith(word) && !/^\d\d/.test(run.slice(word.length - 1))) return [[start, end]];
      if (isTypo(word, run)) return [[start, own.start + own.text.length]];
    }
    const letters = first && word.length > 1 ? firstLetters(word, tokens, from) : null;
    if (letters) return letters;
  }
  return null;
}

function literalIn(word: string, text: string): Mark[] {
  const marks: Mark[] = [];
  for (let at = text.indexOf(word); at >= 0; at = text.indexOf(word, at + word.length)) marks.push([at, at + word.length]);
  return marks;
}

function merged(marks: Mark[]): Mark[] {
  const all: Mark[] = [];
  for (const [start, end] of marks.sort((a, b) => a[0] - b[0])) {
    const last = all.at(-1);
    if (last && start <= last[1]) last[1] = Math.max(last[1], end);
    else all.push([start, end]);
  }
  return all;
}

/** Git's own word for a copy, in every language. */
const COPIES = 'worktrees';

/** Chinese and Japanese put no spaces between words, so a word can start anywhere. */
const startsWord = (part: string, word: string) =>
  part.startsWith(word) || (/[\p{sc=Han}\p{sc=Hiragana}\p{sc=Katakana}]/u.test(word) && part.includes(word));

/** Whether a word is found in the name of a kind. "and" alone does not mean "Packages and build files". */
function kindSearch(words: string[]) {
  const kinds = new Map<Item['kind'], string[]>();
  return (kind: Item['kind'], word: string) => {
    let name = kinds.get(kind);
    if (!name) {
      const all = fold(t(`groups.${kind}.name`)).split(' ');
      if (kind === 'copies') all.push(COPIES);
      // A short word in another script than ours can say as much as a long one here.
      const says = all.filter((part) => part.length > 3 || /[^\x00-\x7f]/.test(part));
      const named = words.some((own) => says.some((part) => startsWord(part, own)));
      kinds.set(kind, (name = named ? all : []));
    }
    return name.some((part) => startsWord(part, word));
  };
}

/**
 * Whether an item is in a folder, which has a slash at the end. What is in the Recycle Bin is in no folder any more.
 * Windows ignores letter case.
 */
export const isIn = ({ kind, path }: Item, folder: string) =>
  kind !== 'recycled' && startsWithPath(`${path}\\`, folder);

const startsWithPath = (path: string, folder: string) => path.toLowerCase().startsWith(folder.toLowerCase());

/** "C:\Projects\app\" with its slash at the end stands for that folder, and not for "app-2" beside it. */
function inFolder(items: Item[], folder: string): Found {
  return {
    ids: new Set(items.filter((item) => isIn(item, folder)).map(({ id }) => id)),
    similar: false,
    marks: (text) => (startsWithPath(text, folder) ? [[0, folder.length]] : []),
    paths: ({ path }) => [path],
  };
}

/**
 * Finds rows by name, project, copy, path, app, and kind. Null when nothing is typed. Search everything that the scan
 * found, also what the age filter hides: a similar name must not stand in for one that exists.
 */
export function search(items: Item[], typed: string): Found | null {
  // Before anything is typed, so that the first key does not have to wait for it.
  const all = items.map((item) => ({ item, row: rowOf(item) }));
  const folder = typed.replaceAll('"', '').trim();
  if (/^[a-z]:\\(.*\\)?$/i.test(folder)) return inFolder(items, folder);
  const words = wordsOf(typed);
  if (words.length === 0) return null;

  const inKind = kindSearch(words);
  // An app and a kind bring in many rows at once, so the middle of their words does not count.
  const isShown = (word: string, item: Item, row: Row) =>
    row.names.includes(word) || row.app.includes(` ${word}`) || inKind(item.kind, word);
  const has = (word: string, item: Item, row: Row) =>
    isShown(word, item, row) || row.path.includes(word) || row.projectPath.includes(word);

  let hits = all.filter(({ item, row }) => words.every((word) => has(word, item, row)));
  const similar = hits.length === 0;
  const joined = new Map(words.map((word) => [word, word.replaceAll(' ', '')]));
  if (similar) {
    // Only names: every path has words like "users", and an app or a kind would bring in all of its rows.
    const known = new Map(words.map((word) => [word, new Map<string, boolean>()]));
    const isLike = (word: string, { name, list }: Row['tokens'][number]) => {
      const seen = known.get(word)!;
      let like = seen.get(name);
      if (like === undefined) seen.set(name, (like = similarIn(joined.get(word)!, list) !== null));
      return like;
    };
    hits = all.filter(({ item, row }) =>
      words.every((word) => has(word, item, row) || row.tokens.some((name) => isLike(word, name))),
    );
  }

  return {
    ids: new Set(hits.map(({ item }) => item.id)),
    similar,
    marks: (text) => {
      const [folded, at] = [fold(text), places(text)];
      const marks = words.flatMap((word) => {
        const literal = literalIn(word, folded);
        return literal.length > 0 || !similar ? literal : (similarIn(joined.get(word)!, tokensOf(text)) ?? []);
      });
      return merged(marks).map(([start, end]) => [at[start], at[end]]);
    },
    paths: (item) => {
      const row = rowOf(item);
      const hidden = words.filter((word) => !isShown(word, item, row));
      const inPath = hidden.filter((word) => row.path.includes(word));
      const inProject = hidden.filter((word) => !row.path.includes(word) && row.projectPath.includes(word));
      return [...(inPath.length > 0 ? [placeOf(item)] : []), ...(inProject.length > 0 ? [item.projectPath] : [])];
    },
  };
}
