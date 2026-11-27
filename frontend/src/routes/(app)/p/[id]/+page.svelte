<script lang="ts">
	import { page } from '$app/state';
	import PageView from '$lib/components/PageView.svelte';

	const id = $derived(page.params.id ?? '');
</script>

{#key id}
	<PageView {id} />
{/key}
