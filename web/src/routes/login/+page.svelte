<script lang="ts">
	import { onMount } from 'svelte';
	import { goto } from '$app/navigation';
	import { ApiError, login } from '#lib/api.ts';
	import Mark from '#lib/components/Mark.svelte';

	let username = $state('');
	let password = $state('');
	let error = $state('');
	let pending = $state(false);

	let usernameInput: HTMLInputElement;
	let passwordInput: HTMLInputElement;

	onMount(() => usernameInput.focus());

	async function submit(event: SubmitEvent) {
		event.preventDefault();
		if (pending) return;

		pending = true;
		error = '';
		try {
			await login(username, password);
			await goto('/', { replace: true });
		} catch (cause) {
			error = cause instanceof ApiError ? cause.message : 'Something went wrong, try again';
			passwordInput.select();
		} finally {
			pending = false;
		}
	}
</script>

<svelte:head>
	<title>Log in | Cale</title>
</svelte:head>

<div class="page">
	<div class="brand">
		<div class="mark"><Mark /></div>
	</div>

	<main>
		<form onsubmit={submit}>
			<h1>Welcome back ! Log in to Cale</h1>

			<div class="field">
				<label for="username">Username</label>
				<input
					id="username"
					autocomplete="username"
					autocapitalize="none"
					spellcheck="false"
					required
					bind:value={username}
					bind:this={usernameInput}
				/>
			</div>

			<div class="field">
				<label for="password">Password</label>
				<input
					id="password"
					type="password"
					autocomplete="current-password"
					required
					aria-describedby="login-error"
					bind:value={password}
					bind:this={passwordInput}
				/>
				<p id="login-error" class="error" role="alert">{error}</p>
			</div>

			<button disabled={pending}>{pending ? 'Logging in...' : 'Log in'}</button>
		</form>
	</main>
</div>

<style>
	.page {
		display: grid;
		grid-template-columns: repeat(2, minmax(0, 1fr));
		min-height: 100dvh;
	}

	.brand {
		display: flex;
		align-items: end;
		padding: 3rem;
		background: var(--color-zinc);
	}

	.mark {
		width: min(100%, 25rem);
	}

	main {
		display: flex;
		align-items: end;
		justify-content: center;
		padding: 3rem var(--space-4);
	}

	form {
		display: grid;
		gap: 1.125rem;
		width: min(100%, 21.25rem);
	}

	h1 {
		margin-bottom: var(--space-2);
		font-size: 2rem;
		font-weight: 600;
		line-height: 1.15;
		letter-spacing: -0.02em;
	}

	.field {
		display: grid;
		gap: 0.375rem;
	}

	label {
		font-weight: 500;
	}

	input {
		width: 100%;
		height: 2.75rem;
		padding: 0 0.75rem;
		border: 1px solid var(--color-edge);
		border-radius: var(--radius);
		background: var(--color-bg);
	}

	/* Keeps its height when empty, so the form does not jump when an error shows up. */
	.error {
		min-height: 1.5rem;
		color: var(--color-fault);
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

	@media (max-width: 45rem) {
		.page {
			grid-template-columns: minmax(0, 1fr);
			grid-template-rows: auto 1fr;
		}

		.brand {
			padding: var(--space-4);
		}

		.mark {
			width: 6rem;
		}

		main {
			align-items: start;
			padding-block: var(--space-5);
		}
	}
</style>
