<script lang="ts">
	import { onMount } from 'svelte';
	import { goto } from '$app/navigation';
	import { ApiError, createFirstUser, printSetupCode } from '#lib/api.ts';
	import AuthForm from '#lib/components/AuthForm.svelte';
	import Field from '#lib/components/Field.svelte';

	let code = $state('');
	let username = $state('');
	let password = $state('');
	let confirmation = $state('');

	let error = $state('');
	let codeError = $state('');
	let confirmationError = $state('');
	let pending = $state(false);

	let codeInput = $state<HTMLInputElement>();
	let confirmationInput = $state<HTMLInputElement>();

	const messageOf = (cause: unknown) =>
		cause instanceof ApiError ? cause.message : 'Something went wrong, try again';

	// Not in `load`, which can also run when a link to this page is only hovered.
	onMount(() => {
		codeInput?.focus();
		printSetupCode().catch((cause) => (error = messageOf(cause)));
	});

	async function submit() {
		error = codeError = confirmationError = '';

		if (password !== confirmation) {
			confirmationError = 'Passwords do not match';
			confirmationInput?.select();
			return;
		}

		pending = true;
		try {
			await createFirstUser(code, username, password);
			await goto('/', { replace: true });
		} catch (cause) {
			if (cause instanceof ApiError && cause.code === 'already_set_up') {
				await goto('/login', { replace: true });
			} else if (cause instanceof ApiError && cause.code === 'invalid_setup_code') {
				codeError = cause.message;
				codeInput?.select();
			} else {
				error = messageOf(cause);
			}
		} finally {
			pending = false;
		}
	}
</script>

<svelte:head>
	<title>Set up | Cale</title>
</svelte:head>

<AuthForm
	title="Set up Cale"
	description="Create the first account for this server."
	submitLabel="Create account"
	pendingLabel="Creating account..."
	{pending}
	{error}
	onsubmit={submit}
>
	<Field
		label="Setup code"
		hint="Printed in the server logs when this page opens"
		error={codeError}
		autocomplete="off"
		autocapitalize="none"
		spellcheck="false"
		required
		bind:value={code}
		bind:input={codeInput}
	/>
	<Field
		label="Username"
		autocomplete="username"
		autocapitalize="none"
		spellcheck="false"
		maxlength={32}
		required
		bind:value={username}
	/>
	<Field
		label="Password"
		hint="At least 12 characters"
		type="password"
		autocomplete="new-password"
		minlength={12}
		required
		bind:value={password}
	/>
	<Field
		label="Confirm password"
		error={confirmationError}
		type="password"
		autocomplete="new-password"
		required
		bind:value={confirmation}
		bind:input={confirmationInput}
	/>
</AuthForm>
