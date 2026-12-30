<script lang="ts">
	import { onMount } from 'svelte';
	import { ApiError, createAgent, getAgents, removeAgent, type Agent } from '#lib/api.ts';
	import Field from '#lib/components/Field.svelte';
	import PageTitle from '#lib/components/PageTitle.svelte';
	import PendingRemoval from '#lib/components/PendingRemoval.svelte';
	import Shell from '#lib/components/Shell.svelte';
	import StateLabel from '#lib/components/StateLabel.svelte';
	import { formatDate } from '#lib/history.ts';
	import { linkTo } from '#lib/machine.ts';
	import type { PageProps } from './$types';

	let { data }: PageProps = $props();

	const REFRESH_INTERVAL = 3000;

	let agents = $state.raw<Agent[]>();
	let problem = $state('');
	let removing = $state.raw<Agent>();
	let removeError = $state('');

	let name = $state('');
	let addError = $state('');
	let pending = $state(false);
	/** The machine just added, its token cannot be shown again later. */
	let added = $state.raw<{ id: number; name: string; token: string }>();
	const addedConnected = $derived(agents?.find(({ id }) => id === added?.id)?.connected);

	const messageOf = (cause: unknown) =>
		cause instanceof ApiError ? cause.message : 'Something went wrong, try again';

	async function refresh() {
		try {
			agents = await getAgents();
			problem = '';
		} catch (cause) {
			problem = messageOf(cause);
		}
	}

	onMount(() => {
		let stopped = false;
		let timer: ReturnType<typeof setTimeout>;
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

	async function add(event: SubmitEvent) {
		event.preventDefault();
		if (pending) return;
		pending = true;
		addError = '';
		try {
			added = { name: name.trim(), ...(await createAgent(name)) };
			name = '';
			await refresh();
		} catch (cause) {
			addError = messageOf(cause);
		} finally {
			pending = false;
		}
	}

	async function remove({ id }: Agent) {
		removing = undefined;
		removeError = '';
		try {
			await removeAgent(id);
			if (added?.id === id) added = undefined;
		} catch (cause) {
			removeError = messageOf(cause);
		}
		await refresh();
	}

	const composeFor = (token: string) => `services:
  cale-agent:
    image: ghcr.io/lnpdev/cale:latest
    container_name: cale-agent
    command: agent
    restart: unless-stopped
    environment:
      CALE_SERVER: "${location.origin}"
      CALE_TOKEN: "${token}"
      CALE_STACKS_DIR: /opt/stacks
    volumes:
      - cale-agent-data:/data
      - /var/run/docker.sock:/var/run/docker.sock
      # Lets Cale open the files of stacks that Arcane or Portainer keep in a volume.
      - /var/lib/docker/volumes:/var/lib/docker/volumes
      # Add a line for each other folder that holds stacks, both paths must be identical.
      - /opt/stacks:/opt/stacks

volumes:
  cale-agent-data:
`;
</script>

<svelte:head>
	<title>Machines | Cale</title>
</svelte:head>

<Shell username={data.user.username} {problem} onretry={refresh}>
	<PageTitle title="Machines" back={{ href: '/', label: 'All stacks' }} />

	{#if removeError}
		<p class="error" role="alert">{removeError}</p>
	{/if}

	{#if removing}
		{@const agent = removing}
		{#key agent.id}
			<PendingRemoval
				text="Removing {agent.name} from Cale. Its containers keep running."
				onundo={() => (removing = undefined)}
				onremove={() => remove(agent)}
			/>
		{/key}
	{/if}

	<ul>
		<li>
			<a href="/">Main machine</a>
			<span class="muted">Runs this Cale server</span>
		</li>
		{#each agents ?? [] as agent (agent.id)}
			<li>
				<a href={linkTo(String(agent.id), '/')}>{agent.name}</a>
				<span class="state">
					{#if agent.connected}
						<StateLabel state="running" text="Connected" />
						{#if agent.outdated}
							<span class="muted">Runs another version than this server, update both</span>
						{/if}
					{:else}
						<StateLabel state="stopped" text="Offline" />
						<span class="muted">
							{agent.last_seen_at === null
								? 'Never connected'
								: `Last seen ${formatDate(agent.last_seen_at)}`}
						</span>
					{/if}
				</span>
				<button
					class="remove"
					aria-label="Remove {agent.name}"
					onclick={() => (removing = agent)}
					disabled={removing !== undefined}
				>
					Remove
				</button>
			</li>
		{/each}
	</ul>

	{#if added}
		<section>
			<h2>Connect {added.name}</h2>
			{#if addedConnected}
				<p role="status">
					<StateLabel state="running" text="Connected" />
				</p>
				<a href={linkTo(String(added.id), '/')}>See its stacks</a>
			{:else}
				<p>
					On this machine, save this as <code>compose.yaml</code> in a new folder, then run
					<code>docker compose up -d</code>. Copy it now, the token will not be shown again.
				</p>
				<pre>{composeFor(added.token)}</pre>
				<p>
					<code>CALE_SERVER</code> must be an address of Cale this machine can reach. Use HTTPS unless both
					are on a network you trust: without it, someone in between could take control of this machine.
				</p>
				<p role="status">Waiting for its first connection...</p>
			{/if}
		</section>
	{/if}

	<form onsubmit={add}>
		<h2>Add a machine</h2>
		<Field
			label="Name"
			hint="Such as nas or vps"
			error={addError}
			autocomplete="off"
			spellcheck="false"
			maxlength={64}
			required
			bind:value={name}
		/>
		<button disabled={pending}>{pending ? 'Adding...' : 'Add machine'}</button>
	</form>
</Shell>

<style>
	ul {
		border: 1px solid var(--color-line);
		border-radius: var(--radius);
		list-style: none;
	}

	li {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		gap: 0.25rem var(--space-3);
		min-height: 3.5rem;
		padding: 0.5rem 1rem;
	}

	li + li {
		border-top: 1px solid var(--color-line);
	}

	li a {
		min-width: 12rem;
		font-weight: 600;
		overflow-wrap: anywhere;
	}

	a {
		color: var(--color-accent);
	}

	.state {
		display: flex;
		flex-wrap: wrap;
		gap: 0.25rem var(--space-2);
	}

	.muted,
	section p {
		color: var(--color-muted);
	}

	section,
	form {
		margin-top: var(--space-5);
	}

	h2 {
		font-size: 1.375rem;
		font-weight: 600;
	}

	pre {
		overflow-x: auto;
		margin: var(--space-2) 0;
		padding: var(--space-2) 1rem;
		border: 1px solid var(--color-line);
		border-radius: var(--radius);
		font-size: 0.875rem;
		line-height: 1.6;
		user-select: all;
	}

	form {
		display: grid;
		gap: var(--space-2);
		max-width: 24rem;
	}

	button {
		justify-self: start;
		min-height: 2.75rem;
		padding: 0 1.25rem;
		border: 0;
		border-radius: var(--radius);
		background: var(--color-accent);
		color: var(--color-on-accent);
		font-weight: 600;
		cursor: pointer;
	}

	button:hover {
		background: var(--color-accent-hover);
	}

	.remove {
		min-height: 2.25rem;
		margin-left: auto;
		padding: 0 0.875rem;
		border: 1px solid var(--color-edge);
		background: none;
		color: var(--color-fault);
		font-weight: inherit;
	}

	.remove:hover {
		background: var(--color-zinc);
	}

	button:disabled {
		opacity: 0.6;
		cursor: default;
	}

	.error {
		margin-bottom: var(--space-2);
		color: var(--color-fault);
	}
</style>
