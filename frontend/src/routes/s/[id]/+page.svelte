<script lang="ts">
	import { page } from '$app/state';
	import { api, ApiError } from '$lib/api';
	import Icon from '$lib/components/Icon.svelte';
	import { toast } from '$lib/events';
	import { decrypt, derive, isKey } from '$lib/secret';

	// The key is the URL fragment: the browser never sends it to the server.
	let key = $state('');
	// Links to passphrase-protected secrets carry "p." before the key.
	let locked = $state(false);
	let passphrase = $state('');
	let wrong = $state<string | null>(null);
	// A failure that did not use the note up: the form stays for another try.
	let retry = $state<string | null>(null);
	let ready = $state(false);
	let busy = $state(false);
	let secret = $state<string | null>(null);
	let error = $state<string | null>(null);
	let copied = $state(false);

	// Runs per link, not per mount: SvelteKit keeps this component when only
	// the id or the fragment changes, and one link's key must never meet
	// another link's note.
	$effect(() => {
		void page.params.id;
		const fragment = page.url.hash.slice(1);
		const hasPassphrase = fragment.startsWith('p.');
		locked = hasPassphrase;
		key = hasPassphrase ? fragment.slice(2) : fragment;
		passphrase = '';
		secret = null;
		error = null;
		wrong = null;
		retry = null;
		copied = false;
		ready = true;
	});

	async function reveal(event: SubmitEvent) {
		event.preventDefault();
		busy = true;
		wrong = null;
		retry = null;
		try {
			let derived: Awaited<ReturnType<typeof derive>>;
			try {
				derived = await derive(key, locked ? passphrase : '');
			} catch {
				// No request was made, so the note is untouched.
				retry =
					'This browser could not prepare the key. Open the link over HTTPS in an up-to-date browser.';
				return;
			}
			const ciphertext = await fetchCiphertext(derived.auth);
			if (ciphertext === null) return;
			// The note is spent now: keep its key out of the address bar and history.
			history.replaceState(history.state, '', location.pathname);
			try {
				secret = await decrypt(ciphertext, derived.aes);
			} catch {
				error = 'This secret could not be decrypted. Ask the sender for a new link.';
			}
		} finally {
			busy = false;
		}
	}

	/** The note's ciphertext, or null after reporting why it was not released. */
	async function fetchCiphertext(auth: string | undefined): Promise<string | null> {
		try {
			return (await api.revealSecret(page.params.id ?? '', auth)).ciphertext;
		} catch (err) {
			const left = err instanceof ApiError ? err.body?.attempts_left : undefined;
			if (err instanceof ApiError && err.code === 'wrong_passphrase') {
				// The link lost its "p." marker: ask for the passphrase after all.
				const unmarked = !locked;
				locked = true;
				if (left === 0) {
					error =
						'Too many wrong passphrases. The secret was deleted. Ask the sender for a new link.';
				} else if (unmarked) {
					wrong = 'This secret needs a passphrase. Type the one the sender gave you.';
				} else if (typeof left === 'number') {
					wrong = `Wrong passphrase. ${left} ${left === 1 ? 'try' : 'tries'} left, then the secret is deleted.`;
				} else {
					wrong = 'Wrong passphrase.';
				}
			} else if (err instanceof ApiError && err.status === 404) {
				error = 'This secret was already opened or has expired. Ask the sender for a new link.';
			} else if (err instanceof ApiError && err.status === 0) {
				// The request never left: the note is untouched.
				retry = 'Could not reach the server. Nothing was revealed: try again.';
			} else {
				retry =
					'The server had a problem. Try again. If it then says the secret was opened, ask the sender for a new link.';
			}
			return null;
		}
	}

	async function copy() {
		if (secret === null) return;
		try {
			await navigator.clipboard.writeText(secret);
			copied = true;
			setTimeout(() => (copied = false), 2000);
		} catch {
			toast('Could not copy. Select the text and copy it by hand.', 'error');
		}
	}

	const problem = $derived(
		error ??
			(!ready || isKey(key)
				? null
				: key
					? 'This link is incomplete. Copy the whole link, including the part after “#”.'
					: 'This link has no key. If you already opened the secret, it is gone. Otherwise copy the whole link, including the part after “#”.')
	);
</script>

<svelte:head><title>Secret · note</title></svelte:head>

<main class="grid min-h-dvh place-items-center bg-base-100 px-4 py-10 sm:px-6">
	<div class="w-full max-w-[480px]">
		<div
			class="grid h-11 w-11 place-items-center rounded-[13px] bg-brand text-primary-content shadow-lg"
		>
			<Icon name="page" size={20} />
		</div>

		{#if secret !== null}
			<h1 class="mt-6 font-display text-3xl font-bold tracking-tight">Here is the secret</h1>
			<p class="mt-2 text-[15px] leading-relaxed text-muted">
				It is deleted from the server now. Save it before you close this page.
			</p>
			<div class="mt-7 overflow-hidden rounded-box border border-line bg-card shadow-soft">
				<pre
					class="max-h-[45dvh] overflow-auto p-4 font-mono text-sm leading-relaxed break-all whitespace-pre-wrap sm:p-5"
					data-testid="secret-text">{secret}</pre>
				<div class="flex justify-end border-t border-line px-4 py-3 sm:px-5">
					<button
						type="button"
						class="focus-ring flex min-h-9 items-center gap-2 rounded-selector bg-brand px-4 text-sm font-medium text-primary-content"
						onclick={copy}
					>
						<Icon name={copied ? 'check' : 'copy'} size={14} />
						<span aria-live="polite">{copied ? 'Copied' : 'Copy'}</span>
					</button>
				</div>
			</div>
		{:else if problem}
			<h1 class="mt-6 font-display text-3xl font-bold tracking-tight">Nothing to open</h1>
			<p
				class="mt-5 flex items-start gap-2 rounded-box bg-rose-soft px-4 py-3 text-sm leading-relaxed text-rose"
				role="alert"
			>
				<Icon name="alert" size={15} class="mt-0.5 shrink-0" />
				{problem}
			</p>
		{:else if ready}
			<h1 class="mt-6 font-display text-3xl font-bold tracking-tight">
				Someone sent you a secret
			</h1>
			<p class="mt-2 text-[15px] leading-relaxed text-muted">
				It opens once. After you reveal it, it is deleted and this link stops working.
			</p>
			<form class="mt-7" onsubmit={reveal}>
				{#if locked}
					<label for="secret-passphrase" class="text-sm font-medium">Passphrase</label>
					<input
						id="secret-passphrase"
						bind:value={passphrase}
						type="password"
						required
						autocomplete="off"
						aria-describedby="secret-passphrase-help"
						aria-invalid={wrong ? 'true' : undefined}
						class="mt-2 block min-h-11 w-full rounded-field border border-line bg-card px-3 font-mono text-sm outline-none focus:border-brand {wrong
							? 'border-rose'
							: ''}"
					/>
					<p
						id="secret-passphrase-help"
						class="mt-2 text-[13px] leading-relaxed {wrong ? 'text-rose' : 'text-muted'}"
						role={wrong ? 'alert' : undefined}
					>
						{wrong ?? 'The sender gave it to you separately from this link.'}
					</p>
				{/if}
				{#if retry}
					<p class="mb-4 text-[13px] leading-relaxed text-rose" role="alert">{retry}</p>
				{/if}
				<button
					type="submit"
					disabled={busy}
					class="focus-ring flex min-h-11 items-center rounded-selector bg-brand px-6 text-sm font-medium text-primary-content disabled:opacity-60 {locked
						? 'mt-5'
						: ''}"
					data-testid="secret-reveal"
				>
					{busy ? 'Opening…' : 'Reveal secret'}
				</button>
			</form>
		{/if}

		<p class="mt-8 border-t border-line pt-4 text-xs leading-relaxed text-muted">
			Decrypted in your browser. The key is in the link and never reaches the server.
		</p>
	</div>
</main>
