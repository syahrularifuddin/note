// Content for the /guide/markdown reference page. Every `source` is rendered
// with renderMarkdown, so the page shows exactly what the editor preview shows.

export type GuideExample = { source: string; note?: string };
export type GuideSection = {
	id: string;
	title: string;
	keywords: string;
	intro: string;
	examples: GuideExample[];
};

export const cheatSheet: string[] = [
	'# Heading',
	'**bold**',
	'*italic*',
	'~~strikethrough~~',
	'`inline code`',
	'[link](https://example.com)',
	'- list item',
	'1. numbered item',
	'- [x] done task',
	'> quote'
];

export const sections: GuideSection[] = [
	{
		id: 'guide-headings',
		title: 'Headings',
		keywords: 'heading title h1 h2 h3 atx setext hash underline',
		intro:
			'Start a line with one to six # characters, then a space. You can also underline a line with === for a level 1 heading or --- for level 2 (setext style). Every heading gets an id, so you can link to it.',
		examples: [
			{ source: '# Heading 1\n## Heading 2\n### Heading 3\n#### Heading 4' },
			{ source: 'Big title\n=========\n\nSmaller title\n-------------', note: 'Setext style' }
		]
	},
	{
		id: 'guide-paragraphs',
		title: 'Paragraphs & line breaks',
		keywords: 'paragraph line break newline blank line backslash trailing spaces',
		intro:
			'Separate paragraphs with a blank line. A single newline is joined into the same paragraph. To force a line break inside a paragraph, end the line with two spaces or a backslash.',
		examples: [
			{ source: 'First paragraph.\nThis line joins it.\n\nSecond paragraph.' },
			{ source: 'Roses are red,  \nviolets are blue.', note: 'Two trailing spaces after "red,"' },
			{ source: 'Line one\\\nLine two', note: 'Backslash at the end of the line' }
		]
	},
	{
		id: 'guide-emphasis',
		title: 'Emphasis',
		keywords: 'bold italic strong emphasis strikethrough strike underscore asterisk',
		intro:
			'Wrap text in * or _ for italic, ** or __ for bold, *** for both, and ~~ for strikethrough.',
		examples: [
			{
				source:
					'*italic* and _italic_\n\n**bold** and __bold__\n\n***bold italic***\n\n~~strikethrough~~'
			}
		]
	},
	{
		id: 'guide-blockquotes',
		title: 'Blockquotes',
		keywords: 'blockquote quote nested citation',
		intro: 'Start a line with >. Add another > to nest a quote inside a quote.',
		examples: [
			{ source: '> A quote can span\n> several lines.\n>\n> > And quotes can nest.' }
		]
	},
	{
		id: 'guide-lists',
		title: 'Lists',
		keywords: 'list bullet unordered ordered numbered nested indent',
		intro:
			'Use -, * or + for bullets and 1. for numbered lists. Indent a line (Tab in the editor) to nest it under the item above. Numbered lists start from the first number you write.',
		examples: [
			{ source: '- Apples\n- Oranges\n  - Blood orange\n  - Navel\n- Pears' },
			{ source: '1. Preheat the oven\n2. Mix the batter\n   1. Dry ingredients\n   2. Wet ingredients\n3. Bake' }
		]
	},
	{
		id: 'guide-tasks',
		title: 'Task lists',
		keywords: 'task todo checkbox checklist done',
		intro: 'Put [ ] or [x] after a list marker to make a checklist.',
		examples: [{ source: '- [x] Write the draft\n- [ ] Review it\n- [ ] Publish' }]
	},
	{
		id: 'guide-inline-code',
		title: 'Inline code',
		keywords: 'inline code backtick monospace',
		intro:
			'Wrap text in backticks. If the code itself contains a backtick, wrap it in double backticks.',
		examples: [{ source: 'Run `bun install` first.\n\n``Use `backticks` inside``' }]
	},
	{
		id: 'guide-code-blocks',
		title: 'Code blocks',
		keywords: 'code block fenced fence syntax highlighting language backticks',
		intro:
			'Put ``` on the lines above and below the code. Add a language name after the opening fence for syntax highlighting (js, ts, python, go, rust, sql, bash, json, css, html and other common languages).',
		examples: [
			{ source: '```ts\nfunction greet(name: string) {\n  return `Hello, ${name}!`;\n}\n```' },
			{ source: '```\nNo language, no highlighting.\n```' }
		]
	},
	{
		id: 'guide-links',
		title: 'Links',
		keywords: 'link url href anchor reference autolink title mailto jump',
		intro:
			'Links work for http(s), mailto:, #anchors and app paths like /p/<page-id>. Other schemes show as plain text. Bare URLs become links automatically, and since headings get ids from their text, [jump](#heading-text) scrolls to a heading.',
		examples: [
			{ source: '[Inline link](https://example.com)' },
			{ source: '[With a title](https://example.com "Hover text")' },
			{ source: 'Read the [docs][1] or the [guide][g].\n\n[1]: https://example.com/docs\n[g]: https://example.com/guide', note: 'Reference style' },
			{ source: 'https://example.com and <hello@example.com>', note: 'Autolinks' },
			{ source: '## Setup steps\n\nSee [the setup section](#setup-steps).', note: 'Heading anchor' },
			{ source: '[Not allowed](javascript:alert(1))', note: 'Unsupported scheme: shown as text' }
		]
	},
	{
		id: 'guide-images',
		title: 'Images',
		keywords: 'image picture img alt photo upload',
		intro:
			'Like a link with ! in front. The text in brackets is the alt text. Images load only from http(s) URLs or files uploaded to this app (/api/uploads/...). Anything else shows the alt text instead.',
		examples: [
			{
				source:
					'![Dice on a table](https://example.com/dice.png "Optional title")'
			},
			{ source: '![Local file](diagram.png)', note: 'Unsupported source: shows the alt text' }
		]
	},
	{
		id: 'guide-tables',
		title: 'Tables',
		keywords: 'table column row align alignment pipe grid',
		intro:
			'Separate columns with | and put a row of dashes under the header. Colons in that row set alignment: :--- left, :---: center, ---: right.',
		examples: [
			{
				source:
					'| Item   | Qty | Price |\n| :----- | :-: | ----: |\n| Apples |  3  | 1.20 |\n| Pears  | 12  | 4.80 |'
			}
		]
	},
	{
		id: 'guide-rules',
		title: 'Horizontal rules',
		keywords: 'horizontal rule divider separator line hr',
		intro:
			'Three or more -, * or _ on a line by themselves. Leave a blank line above ---, or it turns the text above into a heading.',
		examples: [{ source: 'Above\n\n---\n\nBelow' }]
	},
	{
		id: 'guide-escaping',
		title: 'Escaping characters',
		keywords: 'escape backslash literal special characters asterisk',
		intro:
			'Put a backslash before a markdown character to show it as-is: \\ ` * _ { } [ ] ( ) # + - . ! |',
		examples: [{ source: '\\*not italic\\*\n\n\\# not a heading\n\n1\\. not a list' }]
	},
	{
		id: 'guide-html',
		title: 'Raw HTML',
		keywords: 'html tag raw unsafe script escaped',
		intro:
			'For safety, HTML tags are not rendered here. They appear as literal text, exactly as you typed them. Use markdown syntax instead.',
		examples: [{ source: 'Some <b>bold</b> text.\n\n<div align="center">Centered?</div>' }]
	}
];

export const shortcuts: { keys: string[]; action: string }[] = [
	{ keys: ['Mod', 'B'], action: 'Bold' },
	{ keys: ['Mod', 'I'], action: 'Italic' },
	{ keys: ['Mod', 'K'], action: 'Link' },
	{ keys: ['Mod', 'E'], action: 'Inline code' },
	{ keys: ['Mod', 'Shift', 'X'], action: 'Strikethrough' },
	{ keys: ['Mod', 'Shift', 'P'], action: 'Toggle preview' },
	{ keys: ['Tab'], action: 'Indent selected lines' },
	{ keys: ['Shift', 'Tab'], action: 'Outdent selected lines' },
	{ keys: ['Enter'], action: 'Continue a list or task list (on an empty item, end the list)' },
	{ keys: ['Mod', 'S'], action: 'Save now' }
];
