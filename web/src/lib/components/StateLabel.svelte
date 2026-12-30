<!-- Each kind of state has its own shape, so it never relies on color alone. -->
<script lang="ts">
	import type { ContainerState } from '#lib/api.ts';

	let { state, text }: { state: ContainerState; text?: string } = $props();

	const looks = {
		running: { kind: 'ok', label: 'Running' },
		unhealthy: { kind: 'watch', label: 'Unhealthy' },
		restarting: { kind: 'watch', label: 'Restarting' },
		paused: { kind: 'off', label: 'Paused' },
		stopped: { kind: 'off', label: 'Stopped' },
		failed: { kind: 'fault', label: 'Failed' }
	} as const;

	const look = $derived(looks[state]);
</script>

<span class={look.kind}>
	<svg viewBox="0 0 12 12" aria-hidden="true">
		{#if look.kind === 'ok'}
			<path d="M0 0H12V12H0Z" fill="currentColor" />
		{:else if look.kind === 'watch'}
			<path d="M0 12H12V0Z" fill="currentColor" />
		{:else if look.kind === 'off'}
			<path d="M1 1H11V11H1Z" fill="none" stroke="currentColor" stroke-width="2" />
		{:else}
			<path d="M1 1 11 11M11 1 1 11" stroke="currentColor" stroke-width="2.5" />
		{/if}
	</svg>
	{text ?? look.label}
</span>

<style>
	span {
		display: inline-flex;
		align-items: center;
		gap: 0.625rem;
	}

	svg {
		flex: none;
		width: 0.625rem;
	}

	.off {
		color: var(--color-muted);
	}

	.watch {
		color: var(--color-watch);
	}

	.fault {
		color: var(--color-fault);
	}
</style>
