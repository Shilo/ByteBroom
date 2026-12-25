import type { Child } from './dom';
import { t } from './i18n';
import { sign } from './icons';
import type { Kind } from './model';

/** What a delete does to the items of a group. */
export function fate(kind: Kind): HTMLElement {
  switch (kind) {
    case 'packages':
    case 'caches':
    case 'recycled':
      return sign('gone', 'good', t('fate.good'));
    case 'copies':
      return sign('bin', '', t('fate.copies'));
    case 'temp':
    case 'downloads':
      return sign('bin', '', t('fate.bin'));
    case 'branches':
      return sign('gone', 'good', t('fate.branches'));
    case 'chats':
      return sign('info', '', t('fate.chats'));
  }
}

/** The same, where there is room for all of it. */
export function wholeFate(kind: Kind): Child[] {
  const good = () => sign('gone', 'good', t('fate.goodLong'));
  const bin = () => sign('bin', '', t('fate.binLong'));
  switch (kind) {
    case 'packages':
    case 'caches':
    case 'recycled':
      return [good()];
    case 'copies':
      return [bin(), sign('gone', 'good', t('fate.packagesLong'))];
    case 'temp':
    case 'downloads':
      return [bin()];
    case 'branches':
      return [good(), sign('check', '', t('fate.mainLong'))];
    case 'chats':
      return [sign('info', '', t('fate.chatsLong'))];
  }
}
