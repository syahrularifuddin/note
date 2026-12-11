<script lang="ts">
	import { onMount } from 'svelte';
	import { goto } from '$app/navigation';
	import { page } from '$app/state';
	import { api, ApiError } from '$lib/api';
	import Icon from '$lib/components/Icon.svelte';
	import { session } from '$lib/session.svelte';

	let password = $state('');
	// Set by the backend when Google sign-in fails.
	let error = $state<string | null>(
		page.url.searchParams.get('error') === 'google'
			? 'Google sign-in failed. Try again.'
			: null
	);
	let busy = $state(false);
	let google = $state(false);
	let input = $state<HTMLInputElement>();
	onMount(() => {
		input?.focus();
		api.providers().then(
			(providers) => (google = providers.google),
			() => {}
		);
	});

	async function submit(event: SubmitEvent) {
		event.preventDefault();
		if (busy) return;
		error = null;
		busy = true;
		try {
			await api.login(password);
			session.set(true);
			const next = page.url.searchParams.get('next');
			// Only same-site paths; never a protocol-relative URL like //evil.example.
			const safe = next && next.startsWith('/') && !next.startsWith('//');
			await goto(safe ? next : '/', { replaceState: true });
		} catch (err) {
			if (err instanceof ApiError && err.status === 401) {
				error = 'That password is not right.';
			} else if (err instanceof ApiError && err.status === 429) {
				error = 'Too many attempts. Wait a few minutes and try again.';
			} else {
				error = 'Could not reach the server. Try again.';
			}
			password = '';
			input?.focus();
		} finally {
			busy = false;
		}
	}
</script>

<svelte:head><title>Sign in · note</title></svelte:head>

<main class="relative grid min-h-dvh place-items-center overflow-hidden bg-base-100 px-4">
	<div
		class="pointer-events-none absolute -top-40 -right-32 h-96 w-96 rounded-full bg-brand-soft blur-3xl"
	></div>
	<div
		class="pointer-events-none absolute -bottom-48 -left-24 h-96 w-96 rounded-full bg-lilac-soft blur-3xl"
	></div>

	<div class="relative w-full max-w-sm">
		<div class="mb-6 flex items-center gap-2 px-1">
			<div class="grid h-9 w-9 place-items-center rounded-xl bg-brand text-primary-content">
				<Icon name="page" size={18} />
			</div>
			<span class="font-display text-xl font-bold tracking-tight">note</span>
		</div>

		<form
			onsubmit={submit}
			class="hs-card rounded-[20px] p-6"
			data-testid="login-form"
		>
			<h1 class="font-display text-2xl font-bold tracking-tight">Welcome back</h1>
			<p class="mt-1 text-sm text-muted">This notebook is private. Enter the password.</p>

			<label class="mt-6 block">
				<span class="font-mono text-[11px] uppercase tracking-wide text-muted">Password</span>
				<input
					bind:this={input}
					bind:value={password}
					type="password"
					name="password"
					autocomplete="current-password"
					required
					class="mt-1.5 w-full rounded-field border border-line bg-base-100 px-4 py-3 text-base outline-none transition focus:border-brand focus:ring-2 focus:ring-brand/20"
					data-testid="password"
				/>
			</label>

			{#if error}
				<p class="mt-3 flex items-start gap-2 rounded-xl bg-rose-soft px-3 py-2 text-sm text-rose" role="alert">
					<Icon name="alert" size={15} class="mt-0.5 shrink-0" />
					{error}
				</p>
			{/if}

			<button
				type="submit"
				disabled={busy || !password}
				class="mt-5 w-full rounded-selector bg-brand px-5 py-2.5 font-medium text-primary-content transition hover:opacity-90 disabled:opacity-50"
				data-testid="login-submit"
			>
				{busy ? 'Signing in…' : 'Open notebook'}
			</button>

			{#if google}
				<!-- A full navigation: the backend redirects to Google. -->
				<a
					href="/api/auth/google"
					data-sveltekit-reload
					class="mt-3 block w-full rounded-selector border border-line px-5 py-2.5 text-center font-medium transition hover:bg-base-200"
					data-testid="login-google"
				>
					Continue with Google
				</a>
			{/if}
		</form>

		<p class="mt-5 text-center text-sm text-muted">your notes, your server.</p>
	</div>
</main>
