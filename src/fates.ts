import type { Child } from './dom';
import { t } from './i18n';
import { sign } from './icons';
import type { Kind } from './model';

/** What a delete does to the items of a group. */
export function fate(kind: Kind) {
  if (kind === 'packages') return sign('gone', 'good', t('fate.good'));
  if (kind === 'copies') return sign('bin', '', t('fate.copies'));
  if (kind === 'temp') return sign('bin', '', t('fate.bin'));
  if (kind === 'branches') return sign('gone', 'good', t('fate.branches'));
  return sign('info', '', t('fate.chats'));
}

/** The same, where there is room for all of it. */
export function wholeFate(kind: Kind): Child[] {
  const good = () => sign('gone', 'good', t('fate.goodLong'));
  const bin = () => sign('bin', '', t('fate.binLong'));
  if (kind === 'packages') return [good()];
  if (kind === 'copies') return [bin(), sign('gone', 'good', t('fate.packagesLong'))];
  if (kind === 'temp') return [bin()];
  if (kind === 'branches') return [good(), sign('check', '', t('fate.mainLong'))];
  return [sign('info', '', t('fate.chatsLong'))];
}
