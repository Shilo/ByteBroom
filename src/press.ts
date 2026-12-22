/** The element in a row that the arrow keys go to, and that a press on the row presses. */
export const MAIN = 'data-main';

/** Makes the whole row press `control`: the button of a group or project, or the checkbox of an item. */
export function wholeRow(row: HTMLElement, control: HTMLElement) {
  const own = (event: Event) =>
    event.target instanceof Element && event.target.closest('button, a, input, label, summary, [tabindex]');
  let [x, y] = [0, 0];
  row.classList.add('press');
  row.addEventListener('mousedown', (event) => {
    [x, y] = [event.clientX, event.clientY];
    // Only the second press of a double click selects a word, and only Shift stretches a selection. The first press
    // stays as it is, so a drag still selects.
    if (row.classList.contains('press') && !own(event) && (event.detail > 1 || event.shiftKey)) event.preventDefault();
  });
  row.addEventListener('click', (event) => {
    // The checkbox and the links do their own work. This also stops the click that `control.click()` sends up here.
    if (own(event)) return;
    // The second click of a double click would undo the first, and nothing would seem to happen.
    if (event.detail > 1) return;
    // A drag that ends in the same row still sends a click.
    if (Math.hypot(event.clientX - x, event.clientY - y) > 4) return;
    // The keyboard goes on from where the mouse was.
    control.focus({ preventScroll: true });
    control.click();
  });
}

/** Up and Down go from row to row, Right opens, Left closes or goes to the row above it. Tab still reaches everything. */
export function arrowKeys(list: HTMLElement) {
  list.addEventListener('keydown', (event) => {
    if (event.ctrlKey || event.altKey || event.metaKey || event.shiftKey) return;
    // A long list of file names scrolls with the same keys.
    if (!(event.target instanceof Element) || !event.target.matches('button, input')) return;
    const main = event.target.closest('.row, .entry')?.querySelector<HTMLElement>(`[${MAIN}]`);
    if (!main) return;
    const open = main.getAttribute('aria-expanded');
    let next: HTMLElement | null | undefined;
    if (event.key === 'ArrowDown' || event.key === 'ArrowUp') {
      const all = [...list.querySelectorAll<HTMLElement>(`[${MAIN}]`)].filter((one) => one.checkVisibility());
      next = all[all.indexOf(main) + (event.key === 'ArrowDown' ? 1 : -1)];
      // At the end of the list, the arrow keys may scroll the window.
      if (!next) return;
    } else if (event.key === 'ArrowRight') {
      if (open === 'false') main.click();
    } else if (event.key === 'ArrowLeft') {
      if (open === 'true') {
        main.focus();
        main.click();
      } else next = main.closest('.body')?.parentElement?.querySelector<HTMLElement>(`[${MAIN}]`);
    } else return;
    event.preventDefault();
    next?.focus();
  });
}
