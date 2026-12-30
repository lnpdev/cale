<script lang="ts">
	import { onMount } from 'svelte';
	import { goto } from '$app/navigation';
	import { ApiError, openLogs } from '#lib/api.ts';

	/** Name of the container. Not its id, which changes on each redeploy. */
	let { container }: { container: string } = $props();

	const MAX_LINES = 5000;
	const RETRY_DELAY = 2000;
	/** Lines are added in batches, a chatty container would freeze the page otherwise. */
	const BATCH_DELAY = 100;
	/** Terminal colors and cursor moves. */
	const ESCAPE_CODES = /\x1b\[[0-9;?]*[ -/]*[@-~]/g;

	interface Line {
		id: number;
		/** Such as "2026-12-30T10:00:00.123456789Z", so times compare as text. */
		time: string;
		text: string;
	}

	let lines = $state.raw<Line[]>([]);
	let error = $state('');
	let loaded = $state(false);
	let showTimes = $state(false);

	onMount(() => {
		const abort = new AbortController();
		let batch: Line[] = [];
		let timer: ReturnType<typeof setTimeout> | undefined;
		let nextId = 0;
		let lastTime = '';

		function flush() {
			timer = undefined;
			lines = [...lines, ...batch].slice(-MAX_LINES);
			batch = [];
		}

		function add(raw: string, after: string) {
			const space = raw.indexOf(' ');
			const time = raw.slice(0, space);
			// Already shown before the connection was opened again.
			if (space < 0 || time <= after) return;

			lastTime = time;
			const text = raw.slice(space + 1).replace(ESCAPE_CODES, '').trimEnd();
			batch.push({ id: nextId++, time, text });
			timer ??= setTimeout(flush, BATCH_DELAY);
		}

		async function read() {
			const after = lastTime;
			const since = after ? Date.parse(`${after.slice(0, 19)}Z`) / 1000 : 0;
			const body = await openLogs(container, since, abort.signal);
			error = '';
			loaded = true;
			if (!body) return;

			const reader = body.getReader();
			const decoder = new TextDecoder();
			let rest = '';
			while (true) {
				const { done, value } = await reader.read();
				const parts = (rest + decoder.decode(value, { stream: !done })).split('\n');
				rest = parts.pop() ?? '';
				for (const part of parts) add(part, after);
				if (done) break;
			}
			if (rest) add(rest, after);
		}

		// The stream ends when the container stops, trying again catches its next start.
		async function follow() {
			while (!abort.signal.aborted) {
				try {
					await read();
				} catch (cause) {
					if (abort.signal.aborted) return;
					if (cause instanceof ApiError && cause.code === 'unauthorized') {
						await goto('/login');
						return;
					}
					error = cause instanceof ApiError ? cause.message : 'Connection lost, trying again';
				}
				await new Promise((resolve) => setTimeout(resolve, RETRY_DELAY));
			}
		}
		follow();

		return () => {
			abort.abort();
			clearTimeout(timer);
		};
	});
</script>

<section>
	<div class="bar">
		<h2>Logs</h2>
		<label><input type="checkbox" bind:checked={showTimes} /> Show times (UTC)</label>
	</div>

	{#if error}
		<p class="error" role="alert">{error}</p>
	{/if}

	<!-- Reversed, so the browser stays at the end, unless you scroll up to read. -->
	<div class="scroll">
		<div class="lines">
			{#each lines as { id, time, text } (id)}
				<div>
					{#if showTimes}<span class="time">{time.slice(0, 19).replace('T', ' ')}</span>{/if}{text}
				</div>
			{:else}
				<p>{loaded ? 'No logs yet' : 'Loading logs...'}</p>
			{/each}
		</div>
	</div>
</section>

<style>
	section {
		margin-top: var(--space-4);
	}

	.bar {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		justify-content: space-between;
		gap: var(--space-2);
		margin-bottom: var(--space-2);
	}

	h2 {
		font-size: 1.375rem;
		font-weight: 600;
	}

	label {
		cursor: pointer;
	}

	input {
		accent-color: var(--color-accent);
	}

	.scroll {
		display: flex;
		flex-direction: column-reverse;
		height: 60vh;
		overflow-y: auto;
		border: 1px solid var(--color-line);
		border-radius: var(--radius);
	}

	.lines {
		/* Keeps a few lines at the top. */
		margin-bottom: auto;
		padding: var(--space-2) 1rem;
		font-family: var(--font-mono);
		font-size: 0.875rem;
		line-height: 1.6;
	}

	.lines div {
		min-height: 1lh;
		white-space: pre-wrap;
		overflow-wrap: anywhere;
	}

	.time {
		margin-right: 1rem;
		color: var(--color-muted);
	}

	p {
		color: var(--color-muted);
	}

	.error {
		margin-bottom: var(--space-2);
		color: var(--color-fault);
	}
</style>
