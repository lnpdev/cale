<script lang="ts">
	import { onMount } from 'svelte';
	import { indentWithTab } from '@codemirror/commands';
	import { yaml as yamlLanguage } from '@codemirror/lang-yaml';
	import { HighlightStyle, syntaxHighlighting } from '@codemirror/language';
	import { EditorState } from '@codemirror/state';
	import { EditorView, keymap } from '@codemirror/view';
	import { tags } from '@lezer/highlight';
	import { basicSetup } from 'codemirror';

	interface Props {
		/** Only read when the editor is created. */
		content: string;
		label: string;
		yaml: boolean;
		readonly?: boolean;
		onchange?: (content: string) => void;
		/** Ctrl+S or Cmd+S. */
		onsave?: () => void;
	}

	let { content, label, yaml, readonly = false, onchange, onsave }: Props = $props();

	let parent: HTMLDivElement;

	const theme = EditorView.theme({
		'&': { maxHeight: '65vh', color: 'var(--color-ink)', fontSize: '0.9375rem' },
		'&.cm-focused': { outline: 'none' },
		'.cm-scroller': { fontFamily: 'var(--font-mono)', lineHeight: '1.6' },
		'.cm-content': { minHeight: '14rem', caretColor: 'var(--color-ink)' },
		'.cm-cursor': { borderLeftColor: 'var(--color-ink)' },
		'.cm-gutters': {
			border: '0',
			backgroundColor: 'var(--color-zinc)',
			color: 'var(--color-muted)'
		},
		'.cm-activeLine': { backgroundColor: 'transparent' },
		'.cm-activeLineGutter': { backgroundColor: 'transparent', color: 'var(--color-ink)' },
		'&.cm-focused > .cm-scroller > .cm-selectionLayer .cm-selectionBackground, .cm-selectionBackground':
			{ backgroundColor: 'color-mix(in srgb, var(--color-accent) 30%, transparent)' },
		'.cm-panels': { backgroundColor: 'var(--color-zinc)', color: 'var(--color-ink)' },
		'.cm-button': { backgroundImage: 'none' }
	});

	const colors = HighlightStyle.define([
		{ tag: tags.propertyName, color: 'var(--color-accent)' },
		{ tag: tags.comment, color: 'var(--color-muted)' }
	]);

	onMount(() => {
		const view = new EditorView({
			parent,
			state: EditorState.create({
				doc: content,
				extensions: [
					keymap.of([
						{
							key: 'Mod-s',
							preventDefault: true,
							run: () => {
								onsave?.();
								return true;
							}
						},
						// Escape then Tab still leaves the editor with the keyboard.
						indentWithTab
					]),
					basicSetup,
					theme,
					syntaxHighlighting(colors),
					yaml ? yamlLanguage() : [],
					EditorState.readOnly.of(readonly),
					// Without this, saving would silently convert Windows line endings.
					content.includes('\r\n') ? EditorState.lineSeparator.of('\r\n') : [],
					EditorView.contentAttributes.of({ 'aria-label': label }),
					EditorView.updateListener.of((update) => {
						if (update.docChanged) onchange?.(update.state.sliceDoc());
					})
				]
			})
		});

		return () => view.destroy();
	});
</script>

<div class="editor" bind:this={parent}></div>

<style>
	.editor {
		overflow: hidden;
		border: 1px solid var(--color-edge);
		border-radius: var(--radius);
	}

	.editor:focus-within {
		border-color: var(--color-accent);
	}
</style>
