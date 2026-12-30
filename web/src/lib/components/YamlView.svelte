<script lang="ts">
	let { content }: { content: string } = $props();

	// Optional list dashes, then a key followed by a colon and a space or the end of the line.
	const KEY = /^(\s*(?:-\s+)*)("[^"]*"|'[^']*'|[^\s#'"][^#]*?)(:(?:\s.*)?)$/;

	/** Just enough highlighting to read a compose file, not a YAML parser. */
	function parse(text: string) {
		if (/^\s*#/.test(text)) return { comment: text };
		const match = KEY.exec(text);
		return match ? { indent: match[1], key: match[2], rest: match[3] } : { rest: text };
	}

	const lines = $derived(content.trimEnd().split(/\r?\n/).map(parse));
</script>

<div class="code">
	{#each lines as line}
		<div class="line">{line.indent}<span class="key">{line.key}</span>{line.rest}<span class="comment">{line.comment}</span></div>
	{/each}
</div>

<style>
	.code {
		overflow-x: auto;
		padding: var(--space-3) 0;
		border: 1px solid var(--color-line);
		border-radius: var(--radius);
		font-family: var(--font-mono);
		font-size: 0.875rem;
		line-height: 1.6;
		counter-reset: line;
	}

	.line {
		width: max-content;
		min-height: 1lh;
		padding-right: var(--space-3);
		white-space: pre;
		counter-increment: line;
	}

	/* Generated content, so line numbers are not copied with the text. */
	.line::before {
		content: counter(line);
		display: inline-block;
		width: 3rem;
		margin-right: var(--space-3);
		color: var(--color-muted);
		text-align: right;
	}

	.key {
		color: var(--color-accent);
	}

	.comment {
		color: var(--color-muted);
	}
</style>
