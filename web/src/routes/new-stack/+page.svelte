<script lang="ts">
	import { beforeNavigate, goto } from '$app/navigation';
	import { ApiError, controlStack, createStack } from '#lib/api.ts';
	import CodeEditor from '#lib/components/CodeEditor.svelte';
	import Field from '#lib/components/Field.svelte';
	import PageTitle from '#lib/components/PageTitle.svelte';
	import Shell from '#lib/components/Shell.svelte';
	import { link } from '#lib/machine.ts';
	import type { PageProps } from './$types';

	let { data }: PageProps = $props();

	let name = $state('');
	let compose = $state('');
	let env = $state('');
	let error = $state('');
	let pending = $state(false);
	let created = false;

	const ready = $derived(name.trim() !== '' && compose.trim() !== '');

	async function create() {
		if (!ready || pending) return;
		const stack = name.trim();
		pending = true;
		error = '';
		try {
			await createStack(stack, compose, env);
		} catch (cause) {
			error = cause instanceof ApiError ? cause.message : 'Something went wrong, try again';
			pending = false;
			return;
		}

		created = true;
		// If it cannot start, the page of the stack still has a Deploy button.
		await controlStack(stack, 'deploy').catch(() => {});
		await goto(link(`/stacks/${encodeURIComponent(stack)}`));
	}

	function submit(event: SubmitEvent) {
		event.preventDefault();
		create();
	}

	beforeNavigate(({ type, cancel }) => {
		// The deployment that follows has to start on the same machine.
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
	<PageTitle title="New stack" back={{ href: '/', label: 'All stacks' }} />

	<form onsubmit={submit}>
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
