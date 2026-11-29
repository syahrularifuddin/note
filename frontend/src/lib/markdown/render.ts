import { Marked, type Token, type Tokens } from 'marked';
import { common, createLowlight } from 'lowlight';

// Markdown text is stored verbatim, so this renderer is the trust boundary:
// raw HTML is shown as text, and links/images keep only the schemes the
// backend allows for Tiptap documents.

// Own instance (grammars are shared modules) keeps this file free of Tiptap,
// so tests/render.test.ts can run it under plain Node.
const lowlight = createLowlight(common);

type HastNode = {
	type: string;
	value?: string;
	tagName?: string;
	properties?: { className?: string[] };
	children?: HastNode[];
};

export function escapeHtml(value: string): string {
	return value
		.replace(/&/g, '&amp;')
		.replace(/</g, '&lt;')
		.replace(/>/g, '&gt;')
		.replace(/"/g, '&quot;')
		.replace(/'/g, '&#39;');
}

export function safeHref(href: string): string | null {
	const value = href.replace(/[\t\n\r]/g, '').trim();
	if (/^(https?:\/\/[^/]|mailto:.)/i.test(value)) return value;
	// in-page anchors and app-relative paths (e.g. /p/<id>)
	if (/^#[^\s]*$/.test(value) || /^\/(?![/\\])/.test(value)) return value;
	return null;
}

function safeImageSrc(src: string): string | null {
	const value = src.trim();
	return /^(https?:\/\/[^/]|\/api\/uploads\/)/i.test(value) ? value : null;
}

/** lowlight returns a hast tree; it only contains text and <span class>. */
function hastToHtml(nodes: HastNode[]): string {
	return nodes
		.map((node) => {
			if (node.type === 'text') return escapeHtml(node.value ?? '');
			const inner = hastToHtml(node.children ?? []);
			if (node.type !== 'element') return inner;
			const cls = node.properties?.className?.join(' ');
			return cls ? `<span class="${escapeHtml(cls)}">${inner}</span>` : `<span>${inner}</span>`;
		})
		.join('');
}

function highlight(code: string, lang: string | undefined): string {
	try {
		if (lang && lowlight.registered(lang)) {
			return hastToHtml(lowlight.highlight(lang, code).children as HastNode[]);
		}
	} catch {
		/* fall through to plain text */
	}
	return escapeHtml(code);
}

export function slugify(text: string): string {
	return (
		text
			.toLowerCase()
			.replace(/<[^>]*>/g, '')
			.replace(/&[a-z0-9#]+;/g, '')
			.replace(/[^\p{L}\p{N}\s-]/gu, '')
			.trim()
			.replace(/\s+/g, '-') || 'section'
	);
}

export type Heading = { depth: number; text: string; id: string };

/** Slug of `text`, suffixed until no earlier heading has used it. */
function uniqueSlug(seen: Set<string>, text: string): string {
	const base = slugify(text);
	let id = base;
	for (let n = 1; seen.has(id); n++) id = `${base}-${n}`;
	seen.add(id);
	return id;
}

/** Heading text without inline markdown (`**`, backticks, link syntax). */
function plainText(tokens: Token[]): string {
	return tokens
		.map((t) => ('tokens' in t && t.tokens ? plainText(t.tokens) : 'text' in t ? String(t.text) : ''))
		.join('');
}

function createMarked(slugs: Set<string>) {
	return new Marked({
		gfm: true,
		breaks: false,
		renderer: {
			html({ text }: Tokens.HTML | Tokens.Tag) {
				return escapeHtml(text);
			},
			heading({ tokens, depth, text }: Tokens.Heading) {
				const id = uniqueSlug(slugs, text);
				return `<h${depth} id="${escapeHtml(id)}">${this.parser.parseInline(tokens)}</h${depth}>\n`;
			},
			link({ href, title, tokens }: Tokens.Link) {
				const inner = this.parser.parseInline(tokens);
				const safe = safeHref(href);
				if (!safe) return inner;
				const external = /^(https?:|mailto:)/i.test(safe);
				const titleAttr = title ? ` title="${escapeHtml(title)}"` : '';
				const rel = external ? ' target="_blank" rel="noopener noreferrer"' : '';
				return `<a href="${escapeHtml(safe)}"${titleAttr}${rel}>${inner}</a>`;
			},
			image({ href, title, text }: Tokens.Image) {
				const safe = safeImageSrc(href);
				if (!safe) return escapeHtml(text);
				const titleAttr = title ? ` title="${escapeHtml(title)}"` : '';
				return `<img src="${escapeHtml(safe)}" alt="${escapeHtml(text)}"${titleAttr} loading="lazy">`;
			},
			code({ text, lang }: Tokens.Code) {
				const language = (lang ?? '').trim().split(/\s+/)[0] || undefined;
				const label = language ? ` data-lang="${escapeHtml(language)}"` : '';
				const cls = language ? ` class="hljs language-${escapeHtml(language)}"` : ' class="hljs"';
				return `<pre${label}><code${cls}>${highlight(text, language)}</code></pre>\n`;
			}
		}
	});
}

/** Renders untrusted markdown to HTML that is safe to put in {@html}. */
export function renderMarkdown(source: string): string {
	return createMarked(new Set()).parse(source, { async: false }) as string;
}

/** Headings in document order, with the same ids renderMarkdown assigns. */
export function extractHeadings(source: string): Heading[] {
	const slugs = new Set<string>();
	const out: Heading[] = [];
	const marked = createMarked(slugs);
	// walkTokens visits nested tokens (quotes, lists) in render order, so the
	// counters match the ids renderMarkdown assigns.
	marked.walkTokens(marked.lexer(source), (token) => {
		if (token.type !== 'heading') return;
		out.push({ depth: token.depth, text: plainText(token.tokens ?? []), id: uniqueSlug(slugs, token.text) });
	});
	return out;
}

/** A standalone HTML document for "Export as HTML". */
export function toHtmlDocument(title: string, source: string): string {
	const safeTitle = escapeHtml(title || 'Untitled');
	return `<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>${safeTitle}</title>
<style>
body{max-width:760px;margin:2rem auto;padding:0 1rem;font:16px/1.65 system-ui,sans-serif;color:#15241c;background:#fff}
pre{background:#15241c;color:#e9f0ea;padding:1rem;border-radius:.75rem;overflow:auto}
code{font-family:ui-monospace,monospace;font-size:.9em}
:not(pre)>code{background:#e8eee2;padding:.1em .35em;border-radius:.3em}
blockquote{margin:0;padding-left:1rem;border-left:3px solid #dde5d6;color:#57665d}
table{border-collapse:collapse}th,td{border:1px solid #dde5d6;padding:.4rem .7rem}
img{max-width:100%}
</style>
</head>
<body>
<h1>${safeTitle}</h1>
${renderMarkdown(source)}
</body>
</html>
`;
}

/** Plain text for word counts. */
export function stats(source: string) {
	const words = source.trim() ? source.trim().split(/\s+/).length : 0;
	return { words, chars: source.length, minutes: Math.max(1, Math.round(words / 220)) };
}
