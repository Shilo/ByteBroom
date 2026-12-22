import { expect, test } from 'vitest';
import { isOpen, setOpen, setSearching } from './opened';

test('a search opens everything, and afterwards the list is as it was', () => {
  setOpen('copies', true);
  setSearching(true);
  expect([isOpen('copies'), isOpen('temp')]).toEqual([true, true]);
  setOpen('copies', false);
  setSearching(true);
  expect(isOpen('copies')).toBe(false);
  setSearching(false);
  expect([isOpen('copies'), isOpen('temp')]).toEqual([true, false]);
  setSearching(true);
  expect(isOpen('copies')).toBe(true);
  setSearching(false);
});

test('what is open by itself stays closed after a person closed it', () => {
  expect(isOpen('one project', true)).toBe(true);
  setOpen('one project', false);
  expect(isOpen('one project', true)).toBe(false);
});
