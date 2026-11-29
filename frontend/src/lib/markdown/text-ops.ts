// Pure textarea edits for the markdown editor. Each returns the range to
// replace, the replacement, and where the selection should land afterwards.

export type TextState = { value: string; from: number; to: number };
export type Edit = {
	from: number;
	to: number;
	insert: string;
	selectFrom: number;
	selectTo: number;
};

const LIST_MARKER = /^(\s*)([-*+] \[[ xX]\] |[-*+] |\d+[.)] )/;
const HEADING_MARKER = /^#{1,6} /;

function lineRange(value: string, from: number, to: number) {
	const start = from > 0 ? value.lastIndexOf('\n', from - 1) + 1 : 0;
	// A selection ending right after a newline should not pull in the next line.
	const endFrom = to > from && value[to - 1] === '\n' ? to - 1 : to;
	const nl = value.indexOf('\n', endFrom);
	return { start, end: nl === -1 ? value.length : nl };
}

export function wrapSelection(
	{ value, from, to }: TextState,
	before: string,
	after: string,
	placeholder: string,
	block = false
): Edit {
	const selected = value.slice(from, to);
	if (!block && value.slice(from - before.length, from) === before && value.slice(to, to + after.length) === after) {
		return {
			from: from - before.length,
			to: to + after.length,
			insert: selected,
			selectFrom: from - before.length,
			selectTo: to - before.length
		};
	}
	if (!block && selected.startsWith(before) && selected.endsWith(after) && selected.length >= before.length + after.length) {
		const inner = selected.slice(before.length, selected.length - after.length);
		return { from, to, insert: inner, selectFrom: from, selectTo: from + inner.length };
	}
	let open = before;
	if (block && (from === 0 || value[from - 1] === '\n')) open = before.replace(/^\n/, '');
	const inner = selected || placeholder;
	return {
		from,
		to,
		insert: open + inner + after,
		selectFrom: from + open.length,
		selectTo: from + open.length + inner.length
	};
}

/** Toggles a line prefix ("## ", "- ", "1. ", "> ", "- [ ] ") on every selected line. */
export function prefixLines({ value, from, to }: TextState, prefix: string): Edit {
	const { start, end } = lineRange(value, from, to);
	const lines = value.slice(start, end).split('\n');
	const numbered = prefix === '1. ';
	const strip = prefix.startsWith('#') ? HEADING_MARKER : prefix === '> ' ? null : LIST_MARKER;
	// List prefixes are matched like LIST_MARKER (indent, any bullet, checked or
	// not) so that "has" agrees with what gets stripped.
	const marker = numbered
		? /^(\s*)\d+[.)] /
		: prefix === '- '
			? /^(\s*)[-*+] (?!\[[ xX]\] )/
			: prefix === '- [ ] '
				? /^(\s*)[-*+] \[[ xX]\] /
				: null;
	const has = (line: string) => (marker ? marker.test(line) : line.startsWith(prefix));
	const active = lines.filter((line) => line.trim());
	const removing = active.length > 0 && active.every(has);

	let n = 0;
	const next = lines.map((line) => {
		if (!line.trim() && lines.length > 1) return line;
		if (removing) return marker ? line.replace(marker, '$1') : line.slice(prefix.length);
		let body = line;
		let indent = '';
		if (strip) {
			const match = body.match(strip);
			if (match) {
				indent = strip === LIST_MARKER ? match[1] : '';
				body = body.slice(match[0].length);
			}
		}
		n += 1;
		return indent + (numbered ? `${n}. ` : prefix) + body;
	});
	const insert = next.join('\n');
	const single = lines.length === 1;
	const caret = single ? start + insert.length : start;
	return {
		from: start,
		to: end,
		insert,
		selectFrom: single ? caret : start,
		selectTo: single ? caret : start + insert.length
	};
}

export function indentLines({ value, from, to }: TextState, outdent: boolean): Edit {
	const { start, end } = lineRange(value, from, to);
	const text = value.slice(start, end);
	const multi = text.includes('\n') || from !== to;
	if (!outdent && !multi && !LIST_MARKER.test(text)) {
		return { from, to, insert: '  ', selectFrom: from + 2, selectTo: from + 2 };
	}
	const lines = text.split('\n');
	const next = lines.map((line) =>
		outdent ? line.replace(/^( {1,2}|\t)/, '') : line.trim() ? `  ${line}` : line
	);
	const insert = next.join('\n');
	const firstDelta = next[0].length - lines[0].length;
	if (!multi) {
		const caret = Math.max(start, from + firstDelta);
		return { from: start, to: end, insert, selectFrom: caret, selectTo: caret };
	}
	return { from: start, to: end, insert, selectFrom: start, selectTo: start + insert.length };
}

/** Enter inside a list item: continue the list, or end it on an empty item. */
export function continueList({ value, from, to }: TextState): Edit | null {
	if (from !== to) return null;
	const start = from > 0 ? value.lastIndexOf('\n', from - 1) + 1 : 0;
	const head = value.slice(start, from);
	const match = head.match(/^(\s*)([-*+] \[[ xX]\] |[-*+] |(\d+)([.)]) |> )/);
	if (!match) return null;
	const [marker, indent, , num, sep] = match;
	const lineEnd = value.indexOf('\n', from);
	const rest = value.slice(from, lineEnd === -1 ? value.length : lineEnd);
	if (head.length === marker.length && !rest.trim()) {
		return { from: start, to: from, insert: '', selectFrom: start, selectTo: start };
	}
	let next = marker.slice(indent.length);
	if (num) next = `${Number(num) + 1}${sep} `;
	else if (/\[[ xX]\]/.test(next)) next = next.replace(/\[[ xX]\]/, '[ ]');
	const insert = `\n${indent}${next}`;
	return { from, to, insert, selectFrom: from + insert.length, selectTo: from + insert.length };
}

export function insertLink({ value, from, to }: TextState): Edit {
	const selected = value.slice(from, to);
	if (/^(https?:\/\/|mailto:)\S+$/i.test(selected)) {
		const insert = `[link text](${selected})`;
		return { from, to, insert, selectFrom: from + 1, selectTo: from + 10 };
	}
	const label = selected || 'link text';
	const insert = `[${label}](https://)`;
	const urlStart = from + label.length + 3;
	return { from, to, insert, selectFrom: urlStart, selectTo: urlStart + 'https://'.length };
}
