import { inspectScratch } from './backend';
import { el, setText } from './dom';
import { fullDate, size } from './format';
import { show } from './frame';
import { t } from './i18n';
import { longList } from './long-list';
import type { ScratchFolder } from './model';

/** This report has no item IDs or controls that can add anything to the cleanup. */
export function scratch(back: () => void) {
  const input = el('input', { id: 'scratch-path', required: '', autocomplete: 'off', spellcheck: 'false' });
  const submit = el('button', { class: 'button', type: 'submit' }, t('scratch.check'));
  const form = el('form', { class: 'scratch-form' }, el('label', { for: input.id }, t('scratch.path')), input, submit);
  const status = el('p', { class: 'soft', role: 'status' });
  const problem = el('p', { class: 'problem', role: 'alert' });
  const results = el('div', { class: 'scratch-results' });
  const list = el('div', { class: 'scratch' }, form, status, problem, results);

  form.addEventListener('submit', async (event) => {
    event.preventDefault();
    // Explorer's "Copy as path" can wrap the path in quotes.
    const path = input.value.trim().replace(/^"(.*)"$/, '$1');
    if (submit.disabled) return;
    if (!path) {
      setText(problem, t('scratch.failed'));
      input.focus();
      return;
    }
    const hadFocus = document.activeElement === submit;
    submit.disabled = true;
    input.readOnly = true;
    results.replaceChildren();
    setText(problem, '');
    setText(status, t('header.looking'));
    try {
      const { folder, children } = await inspectScratch(path);
      const total = el('div', { class: 'scratch-total' }, ...details('h3', folder));
      results.replaceChildren(total, ...(children.length ? longList(children, row) : [el('p', { class: 'soft' }, t('scratch.empty'))]));
      setText(status, t('scratch.ready'));
    } catch {
      setText(status, '');
      setText(problem, t('scratch.failed'));
    } finally {
      input.readOnly = false;
      submit.disabled = false;
      if (hadFocus && submit.isConnected && document.activeElement === document.body) {
        submit.focus({ preventScroll: true });
      }
    }
  });

  return () => show({
    name: 'scratch',
    title: t('scratch.title'),
    head: [el('p', { class: 'about' }, t('scratch.about'))],
    list,
    back,
  });
}

function details(tag: 'h3' | 'h4', folder: ScratchFolder) {
  const { name, bytes, lastChanged, git, partial } = folder;
  return [
    el('div', { class: 'space-head' }, el(tag, { dir: 'auto' }, name), el('span', { class: 'size' }, size(bytes))),
    el('p', { class: 'small soft' }, t(`scratch.git.${git}`)),
    lastChanged === null ? null : el('p', { class: 'small soft' }, t('scratch.changed', { time: fullDate(lastChanged) })),
    partial ? el('p', { class: 'small soft' }, t('scratch.partial')) : null,
  ];
}

const row = (folder: ScratchFolder) => el('li', {}, ...details('h4', folder));
