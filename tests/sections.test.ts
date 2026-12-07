import assert from 'node:assert/strict';
import { test } from 'node:test';
import { splitSections } from '../src/ui/sections.ts';

const tool = (id: string, installed: boolean) => ({ id, installed: installed ? {} : null });
const ids = (l: { id: string }[]) => l.map(t => t.id);

test('pinned installed programs get their own section and leave the installed one', () => {
  const list = [tool('a', true), tool('b', true), tool('c', false), tool('d', true)];
  const s = splitSections(list, ['d', 'a']);
  assert.deepEqual(ids(s.pinned), ['a', 'd'], 'keeps the sorted order of the list');
  assert.deepEqual(ids(s.installed), ['b']);
  assert.deepEqual(ids(s.available), ['c']);
});

test('no pins: no pinned section; all pinned: no installed section', () => {
  const list = [tool('a', true), tool('b', true)];
  assert.equal(splitSections(list, []).pinned.length, 0);
  const s = splitSections(list, ['a', 'b', 'ghost']);
  assert.equal(s.installed.length, 0);
  assert.equal(s.pinned.length, 2);
});

test('a pin on a program that is not installed does not move it', () => {
  const s = splitSections([tool('x', false)], ['x']);
  assert.deepEqual(ids(s.available), ['x']);
  assert.equal(s.pinned.length, 0);
});
