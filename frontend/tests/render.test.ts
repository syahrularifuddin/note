// @ts-nocheck -- run by Node directly; the app has no @types/node
import assert from 'node:assert/strict';
import { test } from 'node:test';
import { extractHeadings, renderMarkdown } from '../src/lib/markdown/render.ts';

test('raw HTML is escaped, never rendered', () => {
	const html = renderMarkdown('<script>alert(1)</script>\n\nhi <img src=x onerror=alert(1)>');
	assert.ok(!html.includes('<script'));
	assert.ok(!html.includes('<img src=x'));
	assert.ok(html.includes('&lt;script&gt;'));
});

test('tags marked does not lex as HTML are still escaped', () => {
	for (const src of [
		'<img/src=x onerror=alert(1)>',
		'a <svg/onload=alert(1)> b',
		'<details/open/ontoggle=alert(1)>',
		'***<i/onx=1>***'
	]) {
		const html = renderMarkdown(src);
		assert.ok(!/<(img|svg|details|i)[\s/]/.test(html), html);
	}
});

test('unsafe link and image schemes are dropped', () => {
	const html = renderMarkdown(
		'[a](javascript:alert(1)) [b](JaVaScRiPt:x) [c](data:text/html,x) ![d](javascript:x) [e](https://ok.example)'
	);
	assert.ok(!/javascript:|data:/i.test(html));
	assert.ok(html.includes('href="https://ok.example"'));
	assert.ok(html.includes('rel="noopener noreferrer"'));
});

test('attribute values cannot break out of quotes', () => {
	const html = renderMarkdown('[x](https://a.example/"onmouseover="alert(1) "t\\"itle")');
	assert.ok(!/"\s*onmouseover=/.test(html));
});

test('code is highlighted and escaped; headings get matching ids', () => {
	const html = renderMarkdown('```js\nconst a = "<b>";\n```\n\n# Hello World\n\n# Hello World');
	assert.ok(html.includes('hljs-keyword'));
	assert.ok(html.includes('&lt;b&gt;'));
	assert.deepEqual(
		extractHeadings('# Hello World\n\n# Hello World').map((h) => h.id),
		['hello-world', 'hello-world-1']
	);
	assert.ok(html.includes('id="hello-world"') && html.includes('id="hello-world-1"'));
});

test('backslash paths cannot become protocol-relative redirects', () => {
	assert.ok(!renderMarkdown('[x](/\\evil.example)').includes('href'));
	assert.ok(renderMarkdown('[x](/p/abc)').includes('href="/p/abc"'));
});

test('outline ids match nested headings', () => {
	const src = '> # A\n\n# A';
	assert.deepEqual(extractHeadings(src).map((h) => h.id), ['a', 'a-1']);
});

test('heading ids stay unique when a heading looks like a suffixed duplicate', () => {
	const src = '# A\n\n# A\n\n# A-1';
	const ids = extractHeadings(src).map((h) => h.id);
	assert.equal(new Set(ids).size, 3);
	const html = renderMarkdown(src);
	for (const id of ids) assert.ok(html.includes(`id="${id}"`), id);
});

test('outline text drops inline markdown', () => {
	assert.equal(extractHeadings('# Hi **there** `x` [y](https://a.example)')[0].text, 'Hi there x y');
});
