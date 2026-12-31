import { isActive, type Stack, type StackAction } from './api.ts';
import { linkTo, logsLink, stackLink, type Machine } from './machine.ts';

/** Something the command palette can open or run. */
export interface Command {
	id: string;
	label: string;
	/** What it is about, such as a stack. */
	target: string;
	/** Name of the machine, to tell apart stacks with the same name. */
	machine?: string;
	/** What it can be found by. The first one counts the most. */
	names: string[];
	/** Words that ask for this command, such as "logs". */
	verbs: string[];
	/** Either an address to open or an action to run. */
	href?: string;
	run?: { machine: string; stack: string; action: StackAction };
}

const PAGES: Command[] = [
	{ label: 'All stacks', href: '/', verbs: ['open', 'home'] },
	{ label: 'New stack', href: '/new-stack', verbs: ['open', 'create', 'add'] },
	{ label: 'Machines', href: '/machines', verbs: ['open', 'agents'] },
	{ label: 'Account', href: '/account', verbs: ['open', 'password'] }
].map((page) => ({ ...page, id: page.href, target: '', names: [page.label.toLowerCase()] }));

function commandsFor(stack: Stack, machine: Machine): Command[] {
	const { name, containers } = stack;
	const base = { target: name, machine: machine.name };
	const id = `${machine.id}/${name}`;
	const place = machine.name.toLowerCase();
	const names = [name.toLowerCase(), place];
	const services = containers.map((c) => (c.service ?? c.name).toLowerCase());

	const action = (action: StackAction, label: string, verbs: string[]): Command => ({
		...base,
		id: `${id} ${action}`,
		label,
		names,
		verbs,
		run: { machine: machine.id, stack: name, action }
	});

	const commands: Command[] = [
		{
			...base,
			id,
			label: 'Open',
			names: [...names, ...services],
			verbs: ['open', 'containers'],
			href: linkTo(machine.id, stackLink(name))
		}
	];

	if (containers.length) {
		commands.push({
			...base,
			id: `${id} logs`,
			label: 'Logs',
			names,
			verbs: ['logs'],
			href: linkTo(machine.id, stackLink(name, 'logs'))
		});
	}
	if (containers.length > 1) {
		for (const container of containers) {
			const service = container.service ?? container.name;
			commands.push({
				...base,
				id: `${id} logs ${container.id}`,
				label: 'Logs',
				target: `${name} / ${service}`,
				names: [...names, service.toLowerCase(), container.name.toLowerCase()],
				verbs: ['logs'],
				href: logsLink(machine.id, container.name, name)
			});
		}
	}

	commands.push(
		{
			...base,
			id: `${id} files`,
			label: 'Files',
			names,
			verbs: ['files', 'edit', 'compose', 'env', '.env'],
			href: linkTo(machine.id, stackLink(name, 'files'))
		},
		{
			...base,
			id: `${id} history`,
			label: 'History',
			names,
			verbs: ['history', 'rollback'],
			href: linkTo(machine.id, stackLink(name, 'history'))
		}
	);

	if (!containers.length) return [...commands, action('deploy', 'Deploy', ['deploy', 'redeploy'])];

	commands.push(
		action('deploy', 'Redeploy', ['redeploy', 'deploy']),
		action('update', 'Pull and redeploy', ['pull', 'update', 'redeploy'])
	);
	if (containers.some(isActive)) {
		commands.push(action('restart', 'Restart', ['restart']), action('stop', 'Stop', ['stop']));
	} else {
		commands.push(action('start', 'Start', ['start']));
	}
	return commands;
}

/** Each stack is opened by its first command, those come before anything else. */
export function listCommands(stacks: { stack: Stack; machine: Machine }[]): Command[] {
	const lists = stacks.map(({ stack, machine }) => commandsFor(stack, machine));
	return [
		...lists.map(([open]) => open),
		...PAGES,
		...lists.flatMap(([, ...others]) => others)
	];
}

export const wordsOf = (query: string) => query.toLowerCase().split(/\s+/).filter(Boolean);

/** How well a word matches a name, 0 when it does not. */
function rate(word: string, name: string) {
	if (name === word) return 4;
	const parts = name.split(/[-_.\s]+/);
	if (parts.includes(word)) return 3;
	if (parts.some((part) => part.startsWith(word))) return 2;
	return name.includes(word) ? 1 : 0;
}

function score(words: string[], { names, verbs, run }: Command) {
	let total = 0;
	let named = false;
	let asked = false;

	for (const word of words) {
		const name = Math.max(
			...names.map((name, index) => {
				const rating = rate(word, name);
				return rating && index === 0 ? rating + 1 : rating;
			})
		);
		// A letter or two is not enough to offer something that acts on containers.
		const verb =
			run && word.length < 3
				? 0
				: Math.max(...verbs.map((verb) => (verb === word ? 3 : verb.startsWith(word) ? 2 : 0)));
		if (!name && !verb) return 0;

		named ||= name > 0;
		asked ||= verb > 0;
		total += Math.max(name, verb);
	}

	// Actions need both what to do and where, so Enter never runs one on an arbitrary stack.
	if (run && !(words.length > 1 && named && asked)) return 0;
	return total;
}

/** Best matches first. */
export function findCommands(commands: Command[], query: string): Command[] {
	const words = wordsOf(query);
	if (!words.length) return commands.filter(({ label, target }) => label === 'Open' || !target);

	return commands
		.map((command) => ({ command, score: score(words, command) }))
		.filter(({ score }) => score > 0)
		.sort((a, b) => b.score - a.score)
		.map(({ command }) => command);
}
