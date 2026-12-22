/** What a person opened or closed in the list. */
const usual = new Map<string, boolean>();
/** The same during a search, which opens everything that it finds. Forgotten with the search. */
const inSearch = new Map<string, boolean>();
let searching = false;

export function setSearching(on: boolean) {
  if (!on) inSearch.clear();
  searching = on;
}

/** `open` is what it is as long as nobody touched it. */
export const isOpen = (key: string, open = false) => (searching ? (inSearch.get(key) ?? true) : (usual.get(key) ?? open));

export const setOpen = (key: string, open: boolean) => (searching ? inSearch : usual).set(key, open);
