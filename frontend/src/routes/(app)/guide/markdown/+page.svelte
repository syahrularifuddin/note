<script lang="ts">
	import { onMount } from 'svelte';
	import Icon from '$lib/components/Icon.svelte';
	import { cheatSheet, sections, shortcuts } from '$lib/markdown/guide';
	import { renderMarkdown } from '$lib/markdown/render';

	/** Example output: headings keep their look but leave the page outline
	   (role="none"), so the guide has one h1 and a clean heading tree. */
	function sample(source: string) {
		return renderMarkdown(source).replace(/<h([1-6])([\s>])/g, '<h$1 role="none"$2');
	}

	let query = $state('');
	let mod = $state('Ctrl');
	let copied = $state<string | null>(null);
	let copiedTimer: ReturnType<typeof setTimeout> | undefined;

	const SHORTCUTS_ID = 'guide-shortcuts';
	const shortcutsKeywords = 'keyboard shortcuts keys hotkeys mod ctrl cmd editor';

	const visible = $derived.by(() => {
		const q = query.trim().toLowerCase();
		if (!q) return sections;
		return sections.filter((s) =>
			`${s.title} ${s.keywords} ${s.examples.map((e) => e.source).join(' ')}`
				.toLowerCase()
				.includes(q)
		);
	});
	const showShortcuts = $derived(
		!query.trim() || shortcutsKeywords.includes(query.trim().toLowerCase())
	);
	const toc = $derived([
		...visible.map((s) => ({ id: s.id, title: s.title })),
		...(showShortcuts ? [{ id: SHORTCUTS_ID, title: 'Keyboard shortcuts' }] : [])
	]);

	onMount(() => {
		const platform =
			(navigator as Navigator & { userAgentData?: { platform?: string } }).userAgentData
				?.platform ||
			navigator.platform ||
			navigator.userAgent;
		if (/mac|iphone|ipad|ipod/i.test(platform)) mod = '⌘';
		return () => clearTimeout(copiedTimer);
	});

	async function copy(key: string, text: string) {
		try {
			await navigator.clipboard.writeText(text);
			copied = key;
			clearTimeout(copiedTimer);
			copiedTimer = setTimeout(() => (copied = null), 1500);
		} catch {
			/* clipboard unavailable (permissions, insecure context) */
		}
	}
</script>

<svelte:head><title>Markdown guide · note</title></svelte:head>

{#snippet tocList()}
	<ul class="space-y-0.5 text-sm">
		{#each toc as item (item.id)}
			<li>
				<a
					href="#{item.id}"
					class="focus-ring block rounded-selector px-2 py-1 text-muted hover:bg-base-200 hover:text-base-content"
				>
					{item.title}
				</a>
			</li>
		{/each}
	</ul>
{/snippet}

<div class="mx-auto w-full max-w-5xl px-4 py-10 sm:px-6 sm:py-14">
	<header>
		<p class="font-hand text-2xl text-brand">a quick reference</p>
		<h1 class="mt-1 font-display text-4xl font-bold tracking-tight">Markdown guide</h1>
		<p class="mt-2 max-w-xl text-muted">
			Everything the markdown editor understands, with each example rendered exactly as the preview
			shows it.
		</p>
	</header>

	<section class="mt-8" aria-labelledby="guide-cheatsheet">
		<h2 id="guide-cheatsheet" class="font-mono text-[11px] uppercase tracking-wide text-muted">
			Cheat sheet
		</h2>
		<div class="mt-2 overflow-hidden rounded-box border border-line bg-card">
			<table class="w-full table-fixed text-sm">
				<thead class="sr-only">
					<tr><th scope="col">Syntax</th><th scope="col">Result</th></tr>
				</thead>
				<tbody class="divide-y divide-line">
					{#each cheatSheet as source (source)}
						<tr>
							<td class="w-1/2 px-3 py-2 align-middle">
								<code class="font-mono text-xs break-words">{source}</code>
							</td>
							<td class="min-w-0 px-3 py-1 align-middle">
								<div class="md-preview min-w-0 overflow-x-auto">{@html sample(source)}</div>
							</td>
						</tr>
					{/each}
				</tbody>
			</table>
		</div>
	</section>

	<div class="mt-8">
		<label for="guide-filter" class="font-mono text-[11px] uppercase tracking-wide text-muted">
			Filter sections
		</label>
		<div
			class="mt-2 flex items-center gap-2 rounded-selector border border-line bg-card px-3 focus-within:border-brand"
		>
			<Icon name="search" size={15} class="shrink-0 text-muted" />
			<input
				id="guide-filter"
				type="search"
				bind:value={query}
				placeholder="tables, links, code…"
				autocomplete="off"
				class="min-w-0 flex-1 bg-transparent py-2 text-sm outline-none"
			/>
		</div>
	</div>

	<div class="mt-8 grid gap-8 lg:grid-cols-[180px_minmax(0,1fr)]">
		<nav aria-label="Table of contents" class="min-w-0">
			<details class="rounded-box border border-line bg-card p-2 lg:hidden">
				<summary class="focus-ring cursor-pointer rounded-selector px-2 py-1 text-sm font-medium">
					Contents
				</summary>
				<div class="mt-1">{@render tocList()}</div>
			</details>
			<div class="sticky top-4 hidden lg:block">
				<p class="mb-2 px-2 font-mono text-[11px] uppercase tracking-wide text-muted">Contents</p>
				{@render tocList()}
			</div>
		</nav>

		<div class="min-w-0 space-y-12">
			{#if !toc.length}
				<p class="py-8 text-center font-hand text-lg text-muted">
					Nothing matches “{query.trim()}”.
				</p>
			{/if}

			{#each visible as section (section.id)}
				<section id={section.id} class="scroll-mt-4" aria-labelledby="{section.id}-title">
					<h2 id="{section.id}-title" class="font-display text-2xl font-bold tracking-tight">
						{section.title}
					</h2>
					<p class="mt-2 max-w-2xl text-sm text-muted">{section.intro}</p>

					<div class="mt-4 space-y-4">
						{#each section.examples as example, i (i)}
							{@const key = `${section.id}-${i}`}
							<div class="rounded-box border border-line bg-card">
								<div class="flex items-center justify-between gap-2 border-b border-line px-3 py-1.5">
									<span class="truncate font-mono text-[11px] uppercase tracking-wide text-muted">
										{example.note ?? 'Example'}
									</span>
									<button
										type="button"
										class="focus-ring flex shrink-0 items-center gap-1 rounded-selector px-2 py-1 text-xs text-brand hover:bg-brand-soft"
										aria-label={copied === key
											? 'Copied'
											: `Copy ${section.title} example ${i + 1}`}
										onclick={() => copy(key, example.source)}
									>
										<Icon name={copied === key ? 'check' : 'copy'} size={13} />
										{copied === key ? 'Copied' : 'Copy'}
									</button>
								</div>
								<div class="grid sm:grid-cols-2">
									<pre
										class="min-w-0 overflow-x-auto border-line bg-base-200 p-3 font-mono text-xs leading-relaxed max-sm:border-b sm:rounded-bl-box sm:border-r"><code
											>{example.source}</code
										></pre>
									<div class="md-preview min-w-0 overflow-x-auto p-3">
										{@html sample(example.source)}
									</div>
								</div>
							</div>
						{/each}
					</div>
				</section>
			{/each}

			{#if showShortcuts}
				<section id={SHORTCUTS_ID} class="scroll-mt-4" aria-labelledby="{SHORTCUTS_ID}-title">
					<h2 id="{SHORTCUTS_ID}-title" class="font-display text-2xl font-bold tracking-tight">
						Keyboard shortcuts
					</h2>
					<p class="mt-2 max-w-2xl text-sm text-muted">
						Available while editing a markdown page.
					</p>
					<div class="mt-4 overflow-hidden rounded-box border border-line bg-card">
						<table class="w-full text-sm">
							<thead class="bg-base-200">
								<tr>
									<th
										scope="col"
										class="px-3 py-2 text-left font-mono text-[11px] font-normal uppercase tracking-wide text-muted"
									>
										Keys
									</th>
									<th
										scope="col"
										class="px-3 py-2 text-left font-mono text-[11px] font-normal uppercase tracking-wide text-muted"
									>
										Action
									</th>
								</tr>
							</thead>
							<tbody class="divide-y divide-line">
								{#each shortcuts as shortcut (shortcut.action)}
									<tr>
										<td class="px-3 py-2 align-top whitespace-nowrap">
											{#each shortcut.keys as k, i (i)}
												{#if i}<span class="px-0.5 text-muted">+</span>{/if}
												<kbd
													class="rounded-md border border-line bg-base-200 px-1.5 py-0.5 font-mono text-xs"
													>{k === 'Mod' ? mod : k}</kbd
												>
											{/each}
										</td>
										<td class="px-3 py-2">{shortcut.action}</td>
									</tr>
								{/each}
							</tbody>
						</table>
					</div>
				</section>
			{/if}
		</div>
	</div>
</div>
