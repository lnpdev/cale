<script lang="ts">
	import { onMount } from 'svelte';
	import { goto } from '$app/navigation';
	import { ApiError, printSetupCode, register } from '#lib/api.ts';
	import AuthForm from '#lib/components/AuthForm.svelte';
	import Field from '#lib/components/Field.svelte';
	import type { PageProps } from './$types';

	let { data }: PageProps = $props();

	let code = $state('');
	let username = $state('');
	let password = $state('');
	let confirmation = $state('');

	let error = $state('');
	let codeError = $state('');
	let usernameError = $state('');
	let confirmationError = $state('');
	let pending = $state(false);

	let codeInput = $state<HTMLInputElement>();
	let usernameInput = $state<HTMLInputElement>();
	let confirmationInput = $state<HTMLInputElement>();

	const messageOf = (cause: unknown) =>
		cause instanceof ApiError ? cause.message : 'Something went wrong, try again';

	// Not in `load`, which also runs when the link to this page is only hovered.
	onMount(() => {
		codeInput?.focus();
		printSetupCode().catch((cause) => (error = messageOf(cause)));
	});

	async function submit() {
		error = codeError = usernameError = confirmationError = '';

		if (password !== confirmation) {
			confirmationError = 'Passwords do not match';
			confirmationInput?.select();
			return;
		}

		pending = true;
		try {
			await register(code, username, password);
			await goto('/', { replace: true });
		} catch (cause) {
			const reason = cause instanceof ApiError ? cause.code : '';
			if (reason === 'invalid_setup_code') {
				codeError = messageOf(cause);
				codeInput?.select();
			} else if (reason === 'username_taken') {
				usernameError = messageOf(cause);
				usernameInput?.select();
			} else {
				error = messageOf(cause);
			}
		} finally {
			pending = false;
		}
	}
</script>

<svelte:head>
	<title>Create an account | Cale</title>
</svelte:head>

<AuthForm
	title={data.isFirstAccount ? 'Set up Cale' : 'Create an account'}
	description={data.isFirstAccount ? 'Create the first account for this server.' : undefined}
	submitLabel="Create account"
	pendingLabel="Creating account..."
	{pending}
	{error}
	alternative={data.isFirstAccount ? undefined : { label: 'Back to login', href: '/login' }}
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
		error={usernameError}
		autocomplete="username"
		autocapitalize="none"
		spellcheck="false"
		maxlength={32}
		required
		bind:value={username}
		bind:input={usernameInput}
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
