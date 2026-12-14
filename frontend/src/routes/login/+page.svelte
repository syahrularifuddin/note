<script lang="ts">
	import { page } from '$app/state';
	import Icon from '$lib/components/Icon.svelte';

	// Set by the backend when Google sign-in fails.
	const error =
		page.url.searchParams.get('error') === 'google' ? 'Google sign-in failed. Try again.' : null;

	// The Google round trip lands on "/", so park the deep link for the layout.
	function keepNext() {
		const next = page.url.searchParams.get('next');
		// Only same-site paths; never a protocol-relative URL like //evil.example.
		if (next && next.startsWith('/') && !next.startsWith('//')) {
			sessionStorage.setItem('note:next', next);
		}
	}
</script>

<svelte:head><title>Sign in · note</title></svelte:head>

<main class="login-bg grid min-h-dvh place-items-center bg-base-100 px-6">
	<div class="w-full max-w-[340px] text-center" data-testid="login-form">
		<div
			class="mx-auto grid h-12 w-12 place-items-center rounded-[14px] bg-brand text-primary-content shadow-lg"
		>
			<Icon name="page" size={22} />
		</div>

		<h1 class="mt-6 font-display text-[26px] leading-tight font-semibold tracking-tight">
			Sign in to note
		</h1>
		<p class="mt-2 text-[15px] text-muted">Use your Google account to continue.</p>

		{#if error}
			<p
				class="mt-6 flex items-start gap-2 rounded-lg bg-rose-soft px-3 py-2 text-left text-sm text-rose"
				role="alert"
			>
				<Icon name="alert" size={15} class="mt-0.5 shrink-0" />
				{error}
			</p>
		{/if}

		<!-- Google's button spec: light = white / #747775 / #1F1F1F, dark = #131314 /
		     #8E918F / #E3E3E3, Roboto Medium 14/20, the standard "G".
		     A full navigation: the backend redirects to Google. -->
		<a
			href="/api/auth/google"
			data-sveltekit-reload
			onclick={keepNext}
			class="google-button mt-8"
			data-testid="login-google"
		>
			<svg viewBox="0 0 48 48" width="18" height="18" aria-hidden="true">
					<path fill="#EA4335" d="M24 9.5c3.54 0 6.71 1.22 9.21 3.6l6.85-6.85C35.9 2.38 30.47 0 24 0 14.62 0 6.51 5.38 2.56 13.22l7.98 6.19C12.43 13.72 17.74 9.5 24 9.5z" />
					<path fill="#4285F4" d="M46.98 24.55c0-1.57-.15-3.09-.38-4.55H24v9.02h12.94c-.58 2.96-2.26 5.48-4.78 7.18l7.73 6c4.51-4.18 7.09-10.36 7.09-17.65z" />
					<path fill="#FBBC05" d="M10.53 28.59c-.48-1.45-.76-2.99-.76-4.59s.27-3.14.76-4.59l-7.98-6.19C.92 16.46 0 20.12 0 24c0 3.88.92 7.54 2.56 10.78l7.97-6.19z" />
					<path fill="#34A853" d="M24 48c6.48 0 11.93-2.13 15.89-5.81l-7.73-6c-2.15 1.45-4.92 2.3-8.16 2.3-6.26 0-11.57-4.22-13.47-9.91l-7.98 6.19C6.51 42.62 14.62 48 24 48z" />
				</svg>
			Continue with Google
		</a>

		<p class="mt-8 border-t border-line pt-5 text-xs leading-relaxed text-muted">
			Each Google account gets its own private notebook.
		</p>
	</div>
</main>

<style>
	/* One soft highlight behind the mark; no decoration beyond that. */
	.login-bg {
		background-image: radial-gradient(48rem 26rem at 50% 0%, var(--hs-brand-soft), transparent 70%);
	}
	.google-button {
		display: flex;
		height: 44px;
		width: 100%;
		align-items: center;
		justify-content: center;
		gap: 10px;
		border: 1px solid #747775;
		border-radius: 10px;
		background: #ffffff;
		padding: 0 12px;
		color: #1f1f1f;
		font-family: Roboto, system-ui, -apple-system, 'Segoe UI', Arial, sans-serif;
		font-size: 14px;
		font-weight: 500;
		line-height: 20px;
		letter-spacing: 0.25px;
		transition:
			background-color 0.2s,
			box-shadow 0.2s;
	}
	.google-button:hover {
		background: #f2f2f2;
		box-shadow:
			0 1px 2px rgb(60 64 67 / 30%),
			0 1px 3px 1px rgb(60 64 67 / 15%);
	}
	:global([data-theme='halo-dark']) .google-button {
		border-color: #8e918f;
		background: #131314;
		color: #e3e3e3;
	}
	:global([data-theme='halo-dark']) .google-button:hover {
		background: #1f2023;
		box-shadow: none;
	}
	.google-button:focus-visible {
		outline: 2px solid #4285f4;
		outline-offset: 2px;
	}
</style>
