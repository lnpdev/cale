<script lang="ts">
	import type { Container, Port } from '#lib/api.ts';
	import StateLabel from './StateLabel.svelte';

	let { container }: { container: Container } = $props();

	const formatPort = ({ private: inside, public: outside, protocol }: Port) =>
		outside === null ? `${inside}/${protocol}, not published` : `${outside} to ${inside}/${protocol}`;
</script>

<h1>{container.name}</h1>
<p><StateLabel state={container.state} text={container.status} /></p>

<dl>
	<dt>Image</dt>
	<dd>{container.image}</dd>

	<dt>Ports</dt>
	<dd>
		{#each container.ports as port (formatPort(port))}
			<div>{formatPort(port)}</div>
		{:else}
			None
		{/each}
	</dd>

	{#if container.config_files}
		<dt>Compose file</dt>
		<dd>{container.config_files}</dd>
	{/if}

	<dt>ID</dt>
	<dd>{container.id.slice(0, 12)}</dd>
</dl>

<style>
	h1 {
		font-size: 2rem;
		font-weight: 600;
		line-height: 1.15;
		letter-spacing: -0.02em;
		overflow-wrap: anywhere;
	}

	p {
		margin-top: var(--space-2);
	}

	dl {
		display: grid;
		grid-template-columns: 8rem minmax(0, 1fr);
		margin-top: var(--space-4);
		border-top: 1px solid var(--color-line);
	}

	dt,
	dd {
		padding: 0.625rem 0;
		border-bottom: 1px solid var(--color-line);
		overflow-wrap: anywhere;
	}

	dt {
		color: var(--color-muted);
	}
</style>
