<script lang="ts">
	import { onMount } from 'svelte';
	import { goto } from '$app/navigation';
	import { ApiError, login } from '#lib/api.ts';
	import AuthForm from '#lib/components/AuthForm.svelte';
	import Field from '#lib/components/Field.svelte';

	let username = $state('');
	let password = $state('');
	let error = $state('');
	let pending = $state(false);

	let usernameInput = $state<HTMLInputElement>();
	let passwordInput = $state<HTMLInputElement>();

	onMount(() => usernameInput?.focus());

	async function submit() {
		pending = true;
		error = '';
		try {
			await login(username, password);
			await goto('/', { replace: true });
		} catch (cause) {
			error = cause instanceof ApiError ? cause.message : 'Something went wrong, try again';
			passwordInput?.select();
		} finally {
			pending = false;
		}
	}
</script>

<svelte:head>
	<title>Log in | Cale</title>
</svelte:head>

<AuthForm
	title="Welcome back ! Log in to Cale"
	submitLabel="Log in"
	pendingLabel="Logging in..."
	{pending}
	{error}
	alternative={{ label: 'Create an account', href: '/register' }}
	onsubmit={submit}
>
	<Field
		label="Username"
		autocomplete="username"
		autocapitalize="none"
		spellcheck="false"
		required
		bind:value={username}
		bind:input={usernameInput}
	/>
	<Field
		label="Password"
		type="password"
		autocomplete="current-password"
		required
		bind:value={password}
		bind:input={passwordInput}
	/>
</AuthForm>
