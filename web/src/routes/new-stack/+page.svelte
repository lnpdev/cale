<script lang="ts">
	import { beforeNavigate, goto } from '$app/navigation';
	import { ApiError, controlStack, createStack } from '#lib/api.ts';
	import CodeEditor from '#lib/components/CodeEditor.svelte';
	import Field from '#lib/components/Field.svelte';
	import PageTitle from '#lib/components/PageTitle.svelte';
	import Shell from '#lib/components/Shell.svelte';
	import { currentMachine, linkTo } from '#lib/machine.ts';
	import type { PageProps } from './$types';

	let { data }: PageProps = $props();

	/** Id of the machine to create it on, the one the list was filtered by at first. */
	let machine = $state(currentMachine());
	const available = $derived(data.machines.some(({ id, connected }) => id === machine && connected));

	let name = $state('');
	let compose = $state('');
	let env = $state('');
	let error = $state('');
	let pending = $state(false);
	let created = false;

	const ready = $derived(available && name.trim() !== '' && compose.trim() !== '');

	async function create() {
		if (!ready || pending) return;
		const stack = name.trim();
		// The choice can change while the requests run, they all have to go to the same machine.
		const target = machine;
		pending = true;
		error = '';
		try {
			await createStack(target, stack, compose, env);
		} catch (cause) {
			error = cause instanceof ApiError ? cause.message : 'Something went wrong, try again';
			pending = false;
			return;
		}

		created = true;
		// If it cannot start, the page of the stack still has a Deploy button.
		await controlStack(stack, 'deploy', target).catch(() => {});
		await goto(linkTo(target, `/stacks/${encodeURIComponent(stack)}`));
	}

	function submit(event: SubmitEvent) {
		event.preventDefault();
		create();
	}

	beforeNavigate(({ type, cancel }) => {
		// Leaving now would hide whether the stack was created.
		if (pending && !created) {
			cancel();
			return;
		}
		if (created || !(compose || env)) return;
		// When leaving the site, cancelling makes the browser ask by itself.
		if (type === 'leave' || !confirm('Discard this new stack?')) cancel();
	});
</script>

<svelte:head>
	<title>New stack | Cale</title>
</svelte:head>

<Shell username={data.user.username} problem="" onretry={() => {}}>
	<PageTitle title="New stack" />

	<form onsubmit={submit}>
		{#if data.machines.length > 1 || !available}
			<div class="name">
				<label for="machine">Machine</label>
				<select id="machine" bind:value={machine} disabled={pending}>
					{#each data.machines as { id, name, connected } (id)}
						<option value={id} disabled={!connected}>{name}{connected ? '' : ' (offline)'}</option>
					{/each}
				</select>
				{#if !available}
					<p class="error">This machine is not available, choose another one.</p>
				{/if}
			</div>
		{/if}

		<div class="name">
			<Field
				label="Name"
				hint="Lowercase letters, digits, dashes and underscores"
				autocomplete="off"
				autocapitalize="none"
				spellcheck="false"
				required
				bind:value={name}
			/>
		</div>

		<section>
			<h2>Compose file</h2>
			<p>Paste or write the content of your compose file.</p>
			<CodeEditor
				content=""
				label="Compose file"
				yaml
				onchange={(content) => (compose = content)}
				onsave={create}
			/>
		</section>

		<section>
			<h2>Environment (.env)</h2>
			<p>Optional, one <code>KEY=value</code> per line.</p>
			<CodeEditor
				content=""
				label="Environment"
				yaml={false}
				onchange={(content) => (env = content)}
				onsave={create}
			/>
		</section>

		{#if error}
			<p class="error" role="alert">{error}</p>
		{/if}
		<button disabled={!ready || pending}>{pending ? 'Creating...' : 'Create and deploy'}</button>
	</form>
</Shell>

<style>
	form {
		display: grid;
		grid-template-columns: minmax(0, 1fr);
		gap: var(--space-4);
	}

	.name {
		max-width: 24rem;
	}

	label {
		display: block;
		margin-bottom: 0.375rem;
		font-weight: 500;
	}

	select {
		width: 100%;
		height: 2.75rem;
		padding: 0 0.75rem;
		border: 1px solid var(--color-edge);
		border-radius: var(--radius);
		background: var(--color-bg);
		color: inherit;
		font: inherit;
	}

	h2 {
		font-size: 1.125rem;
		font-weight: 600;
	}

	section p {
		margin-bottom: var(--space-2);
		color: var(--color-muted);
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

	button:disabled {
		opacity: 0.6;
		cursor: default;
	}

	.error {
		color: var(--color-fault);
	}
</style>
