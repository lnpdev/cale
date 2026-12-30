<script lang="ts">
	import { ApiError, changePassword } from '#lib/api.ts';
	import Field from '#lib/components/Field.svelte';
	import PageTitle from '#lib/components/PageTitle.svelte';
	import Shell from '#lib/components/Shell.svelte';
	import type { PageProps } from './$types';

	let { data }: PageProps = $props();

	let current = $state('');
	let password = $state('');
	let confirmation = $state('');

	let error = $state('');
	let currentError = $state('');
	let confirmationError = $state('');
	let pending = $state(false);
	let changed = $state(false);

	let currentInput = $state<HTMLInputElement>();
	let confirmationInput = $state<HTMLInputElement>();

	async function submit(event: SubmitEvent) {
		event.preventDefault();
		if (pending) return;
		error = currentError = confirmationError = '';
		changed = false;

		if (password !== confirmation) {
			confirmationError = 'Passwords do not match';
			confirmationInput?.select();
			return;
		}

		pending = true;
		try {
			await changePassword(current, password);
			current = password = confirmation = '';
			changed = true;
		} catch (cause) {
			const message = cause instanceof ApiError ? cause.message : 'Something went wrong, try again';
			if (cause instanceof ApiError && cause.code === 'wrong_password') {
				currentError = message;
				currentInput?.select();
			} else {
				error = message;
			}
		} finally {
			pending = false;
		}
	}
</script>

<svelte:head>
	<title>Account | Cale</title>
</svelte:head>

<Shell username={data.user.username} problem="" onretry={() => {}}>
	<PageTitle title="Account" back={{ href: '/', label: 'All stacks' }} />

	<form onsubmit={submit}>
		<h2>Change password</h2>
		<!-- Tells password managers which account to update. -->
		<input type="text" autocomplete="username" value={data.user.username} readonly hidden />
		<Field
			label="Current password"
			error={currentError}
			type="password"
			autocomplete="current-password"
			required
			bind:value={current}
			bind:input={currentInput}
		/>
		<Field
			label="New password"
			hint="At least 12 characters"
			type="password"
			autocomplete="new-password"
			minlength={12}
			required
			bind:value={password}
		/>
		<Field
			label="Confirm new password"
			error={confirmationError}
			type="password"
			autocomplete="new-password"
			required
			bind:value={confirmation}
			bind:input={confirmationInput}
		/>
		<button disabled={pending}>{pending ? 'Changing password...' : 'Change password'}</button>
		<p role="status">{changed ? 'Password changed. Your other devices were logged out.' : ''}</p>
		{#if error}<p class="error" role="alert">{error}</p>{/if}
	</form>
</Shell>

<style>
	form {
		display: grid;
		gap: 1.125rem;
		max-width: 21.25rem;
	}

	h2 {
		font-size: 1.375rem;
		font-weight: 600;
	}

	button {
		height: 2.75rem;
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
		opacity: 0.7;
		cursor: default;
	}

	.error {
		color: var(--color-fault);
	}
</style>
