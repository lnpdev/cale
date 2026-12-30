<script lang="ts">
	import { onMount } from 'svelte';
	import { goto } from '$app/navigation';
	import { ApiError, getStacks, type StackListing } from '#lib/api.ts';
	import ContainerDetail from '#lib/components/ContainerDetail.svelte';
	import ContainerList from '#lib/components/ContainerList.svelte';
	import Header from '#lib/components/Header.svelte';
	import type { PageProps } from './$types';

	const REFRESH_INTERVAL = 5000;

	let { data }: PageProps = $props();

	let listing = $state.raw<StackListing>();
	let problem = $state('');
	// By name and not by id: a redeploy recreates the container under the same name.
	let picked = $state<string>();

	const containers = $derived(
		listing ? [...listing.stacks.flatMap((stack) => stack.containers), ...listing.standalone] : []
	);
	const selected = $derived(containers.find((c) => c.name === picked) ?? containers[0]);

	async function refresh() {
		try {
			listing = await getStacks();
			problem = '';
			// Opens on the first problem. Set only once, or a restart loop would move the selection.
			picked ??= containers.find((c) =>
				['failed', 'restarting', 'unhealthy'].includes(c.state)
			)?.name;
			picked ??= containers[0]?.name;
		} catch (cause) {
			if (cause instanceof ApiError && cause.code === 'unauthorized') {
				await goto('/login');
				return;
			}
			// The last known list stays on screen.
			problem = cause instanceof ApiError ? cause.message : 'Something went wrong';
		}
	}

	onMount(() => {
		let timer: ReturnType<typeof setTimeout>;
		let stopped = false;

		// Waits for the answer before scheduling the next call, so slow ones never pile up.
		async function poll() {
			if (!document.hidden) await refresh();
			if (!stopped) timer = setTimeout(poll, REFRESH_INTERVAL);
		}
		poll();

		return () => {
			stopped = true;
			clearTimeout(timer);
		};
	});
</script>

<svelte:head>
	<title>Containers | Cale</title>
</svelte:head>

<div class="page">
	<Header username={data.user.username} />

	{#if problem}
		<div class="problem" role="alert">
			<p>{problem}</p>
			<button onclick={refresh}>Retry</button>
		</div>
	{/if}

	{#if selected && listing}
		<div class="split">
			<nav aria-label="Containers">
				{#each listing.stacks as stack (stack.name)}
					<ContainerList
						title={stack.name}
						containers={stack.containers}
						selected={selected.name}
						onselect={(name) => (picked = name)}
					/>
				{/each}
				{#if listing.standalone.length}
					<ContainerList
						title="Without a stack"
						containers={listing.standalone}
						selected={selected.name}
						onselect={(name) => (picked = name)}
					/>
				{/if}
			</nav>
			<main><ContainerDetail container={selected} /></main>
		</div>
	{:else if listing}
		<main>
			<h1>No containers yet</h1>
			<p>Start a stack with <code>docker compose up -d</code> and it shows up here.</p>
		</main>
	{:else if !problem}
		<main><p>Loading containers...</p></main>
	{/if}
</div>

<style>
	.page {
		display: flex;
		flex-direction: column;
		min-height: 100dvh;
	}

	.problem {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: var(--space-3);
		padding: var(--space-2) 1.25rem;
		border-bottom: 1px solid var(--color-line);
		color: var(--color-fault);
	}

	.problem button {
		min-height: 2.25rem;
		padding: 0 0.875rem;
		border: 1px solid var(--color-edge);
		border-radius: var(--radius);
		background: none;
		color: var(--color-ink);
		cursor: pointer;
	}

	.problem button:hover {
		background: var(--color-zinc);
	}

	.split {
		flex-grow: 1;
		display: grid;
		grid-template-columns: 20rem minmax(0, 1fr);
	}

	nav {
		display: grid;
		align-content: start;
		gap: var(--space-4);
		padding: var(--space-4) 0.75rem;
		border-right: 1px solid var(--color-line);
	}

	main {
		padding: 1.75rem 2.25rem;
	}

	h1 {
		margin-bottom: var(--space-2);
		font-size: 2rem;
		font-weight: 600;
		line-height: 1.15;
		letter-spacing: -0.02em;
	}

	@media (max-width: 45rem) {
		.split {
			grid-template-columns: minmax(0, 1fr);
			align-content: start;
		}

		/* The detail goes first, otherwise picking a container changes nothing on screen. */
		main {
			order: -1;
			padding: var(--space-4) 1.25rem;
		}

		nav {
			border-top: 1px solid var(--color-line);
			border-right: 0;
		}
	}
</style>
