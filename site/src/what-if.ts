import { formatNumber } from 'whisper-i18n';
import { el, setText } from '../../src/dom';
import { icon, type IconName } from '../../src/icons';
import { packageBytes, size } from './facts';
import { app, getLocale, onLanguage, t } from './i18n';
import leftovers from './leftovers.json';
import { decisions, type Fate, type Situation } from './rules';
import { createStill, type Shown } from './scene/still';
import './what-if.css';

const fateIcon: Record<Fate, IconName> = { good: 'gone', bin: 'bin', stays: 'stay', look: 'warning' };
const fateText = { good: 'fate.good', bin: 'fate.bin', stays: 'list.stay', look: 'list.look' } as const;
const outline: Record<Fate, Shown['copy']> = { good: 'gone', bin: 'gone', stays: 'stays', look: 'look' };

export function createWhatIf(): HTMLElement {
  let choice: Situation = 'edit';
  const title = el('h2', { id: 'what-if-title' });
  const legend = el('legend', {});
  const choices = el('fieldset', { class: 'what-if-choices' }, legend);
  const host = el('div', { class: 'what-if-stage', 'aria-hidden': 'true' });
  const result = el('div', { class: 'what-if-result', role: 'status', 'aria-atomic': 'true' });
  const stage = createStill(host, { packages: 'gone', copy: 'gone' });
  const fields = Object.keys(decisions).map((key) => {
    const situation = key as Situation;
    const input = el('input', { type: 'radio', name: 'what-if', value: situation });
    input.checked = situation === choice;
    const text = el('span', {});
    choices.append(el('label', {}, input, text));
    input.addEventListener('change', () => {
      if (!input.checked) return;
      choice = situation;
      draw();
      showResult();
      // Keep focus on the radio. Only move the page if the chosen result is below the phone viewport.
      if (matchMedia('(width < 48rem)').matches && result.getBoundingClientRect().bottom > window.innerHeight) {
        result.scrollIntoView({ block: 'nearest', behavior: 'instant' });
      }
    });
    return { situation, text };
  });

  function draw() {
    const { packages, copy } = decisions[choice];
    stage.show({ packages: outline[packages], copy: outline[copy] });
  }

  function showResult() {
    const { packages, copy, reason } = decisions[choice];
    const locale = getLocale();
    const row = (name: string, bytes: number, fate: Fate) =>
      el('li', {},
        el('b', {}, name),
        el('span', { class: 'what-if-size' }, size(bytes, locale)),
        el('span', { class: 'what-if-fate ' + fate }, icon(fateIcon[fate]), app(fateText[fate])),
      );
    const rows = el('ul', { class: 'what-if-rows' },
      row(t('mess.packages'), packageBytes, packages),
      row(t('mess.copy'), leftovers.copy, copy),
    );
    const decision = reason ? app(reason, { count: 1, n: formatNumber(1, undefined, locale) }) : '';
    result.replaceChildren(
      rows,
      el('div', { class: 'what-if-why' },
        ...(decision ? [el('p', {}, decision)] : []),
        ...(choice === 'edit' ? [el('p', { class: 'soft' }, t('whatIf.packagesStillGo'))] : []),
      ),
    );
  }

  function write() {
    setText(title, t('whatIf.title'));
    setText(legend, t('whatIf.legend'));
    for (const { situation, text } of fields) setText(text, t(`whatIf.${situation}`));
    showResult();
  }

  onLanguage(write);
  write();
  draw();
  return el('section', { class: 'what-if', 'aria-labelledby': title.id },
    title,
    el('div', { class: 'what-if-layout' }, choices, host, result),
  );
}
