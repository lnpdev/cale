<script lang="ts">
	import type { Container, Port } from '#lib/api.ts';
	import StateLabel from './StateLabel.svelte';

	let { containers }: { containers: Container[] } = $props();

	const formatPort = ({ private: inside, public: outside, protocol }: Port) =>
		outside === null ? `${inside}/${protocol} (not published)` : `${outside} to ${inside}/${protocol}`;
</script>

<div class="scroll">
	<table>
		<thead>
			<tr>
				<th>Container</th>
				<th>State</th>
				<th>Image</th>
				<th>Ports</th>
			</tr>
		</thead>
		<tbody>
			{#each containers as container (container.id)}
				<tr>
					<td>
						<div class="name">{container.service ?? container.name}</div>
						{#if container.service}
							<div class="muted">{container.name}</div>
						{/if}
					</td>
					<td>
						<StateLabel state={container.state} />
						<div class="muted">{container.status}</div>
					</td>
					<td>{container.image}</td>
					<td>
						{#each container.ports as port (formatPort(port))}
							<div>{formatPort(port)}</div>
						{:else}
							<span class="muted">None</span>
						{/each}
					</td>
				</tr>
			{/each}
		</tbody>
	</table>
</div>

<style>
	.scroll {
		overflow-x: auto;
		border: 1px solid var(--color-line);
		border-radius: var(--radius);
	}

	table {
		width: 100%;
		min-width: 44rem;
		border-collapse: collapse;
		text-align: left;
	}

	th,
	td {
		padding: 0.75rem 1rem;
		vertical-align: top;
	}

	th {
		background: var(--color-zinc);
		font-weight: 600;
	}

	td {
		border-top: 1px solid var(--color-line);
		overflow-wrap: anywhere;
	}

	.name {
		font-weight: 600;
	}

	.muted {
		color: var(--color-muted);
	}
</style>
