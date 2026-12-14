<script lang="ts">
	import { api, ApiError } from '$lib/api';
	import Icon from '$lib/components/Icon.svelte';
	import { toast } from '$lib/events';
	import { encrypt } from '$lib/secret';

	const MAX_CHARS = 10_000;
	const expiries = [
		{ label: '1 hour', secs: 60 * 60 },
		{ label: '1 day', secs: 24 * 60 * 60 },
		{ label: '7 days', secs: 7 * 24 * 60 * 60 }
	];

	let text = $state('');
	let passphrase = $state('');
	let showPassphrase = $state(false);
	let ttl = $state(expiries[1].secs);
	let busy = $state(false);
	let created = $state<{ link: string; expiresAt: number; locked: boolean } | null>(null);
	let copied = $state(false);

	async function create(event: SubmitEvent) {
		event.preventDefault();
		if (!text || busy) return;
		busy = true;
		try {
			let sealed: Awaited<ReturnType<typeof encrypt>>;
			try {
				sealed = await encrypt(text, passphrase);
			} catch {
				toast('This browser could not encrypt the secret.', 'error');
				return;
			}
			const { payload, key, auth } = sealed;
			let stored: Awaited<ReturnType<typeof api.createSecret>>;
			try {
				stored = await api.createSecret(payload, ttl, auth);
			} catch (err) {
				// ApiError covers offline too: api.ts wraps a failed fetch.
				toast(err instanceof ApiError ? err.message : 'Could not create the link.', 'error');
				return;
			}
			// With a passphrase the fragment's key does not decrypt the note by
			// itself: encrypt() stretches passphrase and key together (PBKDF2)
			// into the real AES key, and `auth` is the proof the server demands
			// before it releases the ciphertext. "p." tells the recipient's page
			// to ask for the passphrase.
			created = {
				link: `${location.origin}/s/${stored.id}#${auth ? 'p.' : ''}${key}`,
				expiresAt: stored.expires_at,
				locked: Boolean(auth)
			};
			copied = false;
			text = '';
			passphrase = '';
			showPassphrase = false;
		} finally {
			busy = false;
		}
	}

	async function copy() {
		if (!created) return;
		try {
			await navigator.clipboard.writeText(created.link);
			copied = true;
			setTimeout(() => (copied = false), 2000);
		} catch {
			toast('Could not copy. Select the link and copy it by hand.', 'error');
		}
	}

	// The API's expires_at is Unix milliseconds (db::now_ms plus the TTL), so
	// it goes straight into Date.
	const when = (ms: number) =>
		new Date(ms).toLocaleString(undefined, { dateStyle: 'medium', timeStyle: 'short' });
</script>

<svelte:head><title>Share a secret · note</title></svelte:head>

<div class="flex min-h-full items-center px-4 py-10 sm:px-6">
	<div class="mx-auto w-full max-w-[560px] sm:-mt-10">
		<h1 class="font-display text-3xl font-bold tracking-tight">Share a secret</h1>
		<p class="mt-2 text-[15px] leading-relaxed text-muted">
			For passwords and keys. The link opens once, then the secret is gone.
		</p>

		{#if created}
			<div
				class="mt-7 overflow-hidden rounded-box border border-line bg-card shadow-soft"
				data-testid="secret-link"
			>
				<div class="p-4 sm:p-5">
					<label for="secret-link" class="flex items-center gap-2 text-sm font-medium">
						<span class="grid h-5 w-5 place-items-center rounded-full bg-brand-soft text-brand">
							<Icon name="check" size={12} />
						</span>
						Link ready
					</label>
					<input
						id="secret-link"
						readonly
						value={created.link}
						class="focus-ring mt-3 block w-full rounded-field border border-line bg-base-100 px-3 py-2.5 font-mono text-xs text-muted"
						onfocus={(event) => event.currentTarget.select()}
					/>
					<p class="mt-3 text-[13px] leading-relaxed text-muted">
						{#if created.locked}
							Copy it now: it is not shown again. Give the passphrase by a different channel,
							such as a call, never next to the link.
						{:else}
							Copy it now: it is not shown again. Whoever opens it first reads the secret.
						{/if}
					</p>
				</div>
				<div
					class="flex flex-wrap items-center justify-between gap-3 border-t border-line px-4 py-3 sm:px-5"
				>
					<p class="flex items-center gap-1.5 text-[13px] text-muted">
						<Icon name="clock" size={13} />
						Expires {when(created.expiresAt)}
					</p>
					<button
						type="button"
						class="focus-ring flex min-h-9 items-center gap-2 rounded-selector bg-brand px-4 text-sm font-medium text-primary-content"
						onclick={copy}
					>
						<Icon name={copied ? 'check' : 'copy'} size={14} />
						<span aria-live="polite">{copied ? 'Copied' : 'Copy link'}</span>
					</button>
				</div>
			</div>
			<button
				type="button"
				class="focus-ring mt-4 flex min-h-9 items-center gap-2 rounded-selector px-3 text-sm text-brand hover:bg-brand-soft"
				onclick={() => (created = null)}
			>
				<Icon name="plus" size={14} />
				Share another
			</button>
		{:else}
			<form
				class="mt-7 overflow-hidden rounded-box border border-line bg-card shadow-soft focus-within:border-brand"
				onsubmit={create}
			>
				<label for="secret-text" class="sr-only">Secret</label>
				<textarea
					id="secret-text"
					bind:value={text}
					maxlength={MAX_CHARS}
					rows="7"
					required
					spellcheck="false"
					autocomplete="off"
					autocapitalize="off"
					placeholder="Paste the password, key or token"
					class="block w-full resize-none bg-transparent p-4 font-mono text-sm leading-relaxed outline-none placeholder:text-muted/70 sm:p-5"
				></textarea>

				<div class="flex items-center gap-3 border-t border-line px-4 sm:px-5">
					<label for="secret-passphrase" class="shrink-0 text-[13px] text-muted">Passphrase</label>
					<input
						id="secret-passphrase"
						bind:value={passphrase}
						type={showPassphrase ? 'text' : 'password'}
						minlength="6"
						maxlength="200"
						spellcheck="false"
						autocomplete="off"
						autocapitalize="off"
						placeholder="Optional, 6+ characters. The recipient must type it."
						class="min-h-11 min-w-0 flex-1 bg-transparent font-mono text-sm outline-none placeholder:font-sans placeholder:text-muted/70"
					/>
					{#if passphrase}
						<button
							type="button"
							class="focus-ring shrink-0 rounded-selector px-2 py-1 text-[13px] text-brand hover:bg-brand-soft"
							aria-pressed={showPassphrase}
							aria-controls="secret-passphrase"
							onclick={() => (showPassphrase = !showPassphrase)}
						>
							{showPassphrase ? 'Hide' : 'Show'}
						</button>
					{/if}
				</div>

				<div
					class="flex flex-wrap items-center justify-between gap-3 border-t border-line px-4 py-3 sm:px-5"
				>
					<div class="flex items-center gap-2.5">
						<span id="secret-ttl" class="text-[13px] text-muted">Expires in</span>
						<div
							role="radiogroup"
							aria-labelledby="secret-ttl"
							class="flex rounded-selector bg-base-300 p-0.5"
						>
							{#each expiries as expiry (expiry.secs)}
								<label
									class="flex min-h-8 cursor-pointer items-center rounded-selector px-3 text-[13px] text-muted has-checked:bg-base-100 has-checked:font-medium has-checked:text-base-content has-focus-visible:outline-2 has-focus-visible:outline-offset-2 has-focus-visible:outline-brand"
								>
									<input
										type="radio"
										name="ttl"
										class="sr-only"
										value={expiry.secs}
										bind:group={ttl}
									/>
									{expiry.label}
								</label>
							{/each}
						</div>
					</div>
					<button
						type="submit"
						disabled={busy}
						class="focus-ring flex min-h-9 items-center gap-2 rounded-selector bg-brand px-4 text-sm font-medium text-primary-content disabled:opacity-60"
					>
						<Icon name="link" size={14} />
						{busy ? 'Encrypting…' : 'Create link'}
					</button>
				</div>
			</form>

			<p class="mt-4 text-[13px] leading-relaxed text-muted">
				Encrypted in this browser before upload. The key lives only in the link, so the server
				stores text it cannot read.
			</p>
		{/if}
	</div>
</div>
