// @ts-nocheck -- run by Node directly; the app has no @types/node
// Run: npm test (Node 22.6+; the flag is a no-op where type stripping is default)
import assert from 'node:assert/strict';
import { test } from 'node:test';
import {
	continueList,
	indentLines,
	insertLink,
	prefixLines,
	wrapSelection,
	type Edit
} from '../src/lib/markdown/text-ops.ts';

function run(value: string, edit: Edit | null) {
	assert.ok(edit);
	const out = value.slice(0, edit.from) + edit.insert + value.slice(edit.to);
	return { out, sel: out.slice(edit.selectFrom, edit.selectTo) };
}

test('wrap, then unwrap the same selection', () => {
	const first = run('say hi', wrapSelection({ value: 'say hi', from: 4, to: 6 }, '**', '**', 'x'));
	assert.equal(first.out, 'say **hi**');
	assert.equal(first.sel, 'hi');
	const back = run(first.out, wrapSelection({ value: first.out, from: 6, to: 8 }, '**', '**', 'x'));
	assert.equal(back.out, 'say hi');
});

test('empty selection inserts and selects the placeholder', () => {
	const r = run('', wrapSelection({ value: '', from: 0, to: 0 }, '`', '`', 'code'));
	assert.equal(r.out, '`code`');
	assert.equal(r.sel, 'code');
});

test('prefix toggles and numbers lines', () => {
	const value = 'a\nb';
	const on = run(value, prefixLines({ value, from: 0, to: 3 }, '1. '));
	assert.equal(on.out, '1. a\n2. b');
	const off = run(on.out, prefixLines({ value: on.out, from: 0, to: on.out.length }, '1. '));
	assert.equal(off.out, 'a\nb');
	const swap = run('- a', prefixLines({ value: '- a', from: 3, to: 3 }, '- [ ] '));
	assert.equal(swap.out, '- [ ] a');
	const h = run('# t', prefixLines({ value: '# t', from: 3, to: 3 }, '## '));
	assert.equal(h.out, '## t');
	// toggling off matches what gets stripped: indented bullets and checked tasks
	assert.equal(run('  - a', prefixLines({ value: '  - a', from: 5, to: 5 }, '- ')).out, '  a');
	assert.equal(run('- [x] a', prefixLines({ value: '- [x] a', from: 7, to: 7 }, '- [ ] ')).out, 'a');
	assert.equal(run('* a', prefixLines({ value: '* a', from: 3, to: 3 }, '- ')).out, 'a');
	assert.equal(run('- [ ] a', prefixLines({ value: '- [ ] a', from: 7, to: 7 }, '- ')).out, '- a');
});

test('enter continues lists and ends them on an empty item', () => {
	assert.equal(run('- a', continueList({ value: '- a', from: 3, to: 3 })).out, '- a\n- ');
	assert.equal(run('9. a', continueList({ value: '9. a', from: 4, to: 4 })).out, '9. a\n10. ');
	assert.equal(run('  - [x] a', continueList({ value: '  - [x] a', from: 9, to: 9 })).out, '  - [x] a\n  - [ ] ');
	assert.equal(run('x\n- ', continueList({ value: 'x\n- ', from: 4, to: 4 })).out, 'x\n');
	assert.equal(continueList({ value: 'plain', from: 5, to: 5 }), null);
});

test('tab indents list items and outdents', () => {
	assert.equal(run('- a', indentLines({ value: '- a', from: 3, to: 3 }, false)).out, '  - a');
	assert.equal(run('  - a', indentLines({ value: '  - a', from: 5, to: 5 }, true)).out, '- a');
	assert.equal(run('ab', indentLines({ value: 'ab', from: 1, to: 1 }, false)).out, 'a  b');
});

test('link wraps the selection and selects the url', () => {
	const r = run('go', insertLink({ value: 'go', from: 0, to: 2 }));
	assert.equal(r.out, '[go](https://)');
	assert.equal(r.sel, 'https://');
});

test('caret at offset 0 of a doc starting with a newline targets line 1', () => {
	const r = run('\nfoo', prefixLines({ value: '\nfoo', from: 0, to: 0 }, '## '));
	assert.equal(r.out, '## \nfoo');
});
