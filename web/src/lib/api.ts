export class ApiError extends Error {
	constructor(
		readonly status: number,
		readonly code: string,
		message: string
	) {
		super(message);
		this.name = 'ApiError';
	}
}

export interface Health {
	status: string;
	version: string;
}

export interface User {
	id: number;
	username: string;
}

export type ContainerState =
	| 'running'
	| 'unhealthy'
	| 'restarting'
	| 'paused'
	| 'stopped'
	| 'failed';

export interface Port {
	private: number;
	public: number | null;
	protocol: string;
}

export interface Container {
	id: string;
	name: string;
	service: string | null;
	config_files: string | null;
	image: string;
	state: ContainerState;
	status: string;
	ports: Port[];
}

/** Whether there is something to stop, a container in a restart loop counts. */
export const isActive = ({ state }: Container) => state !== 'stopped' && state !== 'failed';

export interface Stack {
	name: string;
	/** Empty when the stack is not deployed. */
	containers: Container[];
}

export interface StackListing {
	stacks: Stack[];
	standalone: Container[];
}

export interface ComposeFile {
	path: string;
	content: string;
}

export interface EnvFile {
	path: string;
	/** `null` when the stack has no .env file. */
	content: string | null;
}

export type ContainerAction = 'start' | 'stop' | 'restart' | 'remove';

/** `deploy` applies the compose and .env files, `update` pulls the images first. */
export type StackAction = ContainerAction | 'deploy' | 'update';

/** An action run on a stack. */
export interface Deployment {
	action: StackAction | 'rollback';
	status: 'running' | 'succeeded' | 'failed';
	log: string;
}

/** A past deployment of a stack. */
export interface HistoryEntry {
	id: number;
	/** `save` is not a deployment: files kept before a rollback replaced them. */
	action: 'deploy' | 'update' | 'rollback' | 'save';
	username: string;
	/** `interrupted` when Cale stopped before the end. */
	status: Deployment['status'] | 'interrupted';
	/** Unix times in seconds. */
	started_at: number;
	finished_at: number | null;
}

export interface HistoryDetails extends HistoryEntry {
	log: string;
	compose: ComposeFile[];
	/** Values never leave the server. `variables` is `null` when the file cannot be decrypted. */
	env: { path: string; variables: string[] | null }[];
	/** Exact images used, `digest` is `null` when the image was built on the host. */
	images: { service: string; image: string; image_id: string; digest: string | null }[];
}

export interface Volume {
	name: string;
	/** ISO date. */
	created_at: string | null;
}

type Fetch = typeof fetch;

/** Throws an `ApiError` unless the server answers with a success. */
async function fetchApi(path: string, init?: RequestInit, fetcher: Fetch = fetch) {
	const response = await fetcher(`/api${path}`, init).catch(() => {
		throw new ApiError(0, 'unreachable', 'Cannot reach the server');
	});

	if (!response.ok) {
		// The body is not JSON when a proxy in front of Cale fails.
		const body = await response.json().catch(() => null);
		throw new ApiError(
			response.status,
			body?.code ?? 'unknown',
			body?.message ?? `Request failed with status ${response.status}`
		);
	}

	return response;
}

async function request<T>(path: string, init?: RequestInit, fetcher?: Fetch): Promise<T> {
	const response = await fetchApi(path, init, fetcher);
	return response.status === 204 ? (undefined as T) : response.json();
}

function send<T>(method: 'POST' | 'PUT', path: string, body?: unknown): Promise<T> {
	return request<T>(path, {
		method,
		headers: body === undefined ? undefined : { 'Content-Type': 'application/json' },
		body: JSON.stringify(body)
	});
}

const post = <T>(path: string, body?: unknown) => send<T>('POST', path, body);

export const getHealth = () => request<Health>('/health');

/** Returns `null` when nobody is logged in. Pass the `fetch` given to `load` functions. */
export async function getCurrentUser(fetcher?: Fetch): Promise<User | null> {
	try {
		return await request<User>('/auth/me', undefined, fetcher);
	} catch (error) {
		if (error instanceof ApiError && error.code === 'unauthorized') return null;
		throw error;
	}
}

/** True until the first account is created. */
export async function isSetupRequired(fetcher?: Fetch): Promise<boolean> {
	const { required } = await request<{ required: boolean }>('/setup', undefined, fetcher);
	return required;
}

/** Asks the server to print the setup code in its logs. */
export const printSetupCode = () => post<void>('/auth/register/code');

export const register = (code: string, username: string, password: string) =>
	post<User>('/auth/register', { code, username, password });

export const login = (username: string, password: string) =>
	post<User>('/auth/login', { username, password });

export const logout = () => post<void>('/auth/logout');

/** Logs out every other device. */
export const changePassword = (current: string, password: string) =>
	post<void>('/auth/password', { current, password });

// The only environment until agents exist.
const STACKS = '/environments/local/stacks';

export const getStacks = () => request<StackListing>(STACKS);

/** Only writes the files, deploy it with `controlStack`. */
export const createStack = (name: string, compose: string, env: string) =>
	post<void>(STACKS, { name, compose, env });

/** Drops a removed stack from the list with its history, its files are kept. */
export const forgetStack = (stack: string) =>
	request<void>(`${STACKS}/${encodeURIComponent(stack)}`, { method: 'DELETE' });

/** Follows the logs of a container. `since` is a Unix time in seconds, 0 for no limit. */
export async function openLogs(container: string, since: number, signal: AbortSignal) {
	const path = `/environments/local/containers/${encodeURIComponent(container)}/logs?since=${since}`;
	const response = await fetchApi(path, { signal });
	return response.body;
}

export const getComposeFiles = (stack: string) =>
	request<ComposeFile[]>(`${STACKS}/${encodeURIComponent(stack)}/compose`);

/** `previous` is the content the edit started from. Fails if the file changed since. */
export const saveComposeFile = (
	stack: string,
	path: string,
	content: string,
	previous: string | null
) =>
	send<void>('PUT', `${STACKS}/${encodeURIComponent(stack)}/compose`, { path, content, previous });

/** The last action run on a stack, `null` when there was none since Cale started. */
export const getDeployment = (stack: string) =>
	request<Deployment | null>(`${STACKS}/${encodeURIComponent(stack)}/deployment`);

/** Only starts the action, follow it with `getDeployment`. */
export const controlStack = (stack: string, action: StackAction) =>
	post<void>(`${STACKS}/${encodeURIComponent(stack)}/deployment`, { action });

/** Volumes that are not in the files of the stack anymore, nor in a container. */
export const getUnusedVolumes = (stack: string) =>
	request<Volume[]>(`${STACKS}/${encodeURIComponent(stack)}/unused-volumes`);

/** Deletes its data for good. */
export const deleteVolume = (stack: string, volume: string) =>
	request<void>(
		`${STACKS}/${encodeURIComponent(stack)}/unused-volumes/${encodeURIComponent(volume)}`,
		{ method: 'DELETE' }
	);

/** Newest first. */
export const getHistory = (stack: string) =>
	request<HistoryEntry[]>(`${STACKS}/${encodeURIComponent(stack)}/history`);

export const getHistoryDetails = (stack: string, id: string) =>
	request<HistoryDetails>(
		`${STACKS}/${encodeURIComponent(stack)}/history/${encodeURIComponent(id)}`
	);

/** Only starts it, follow it with `getDeployment`. */
export const rollBack = (stack: string, id: number) =>
	post<void>(`${STACKS}/${encodeURIComponent(stack)}/history/${id}/rollback`);

/** Answers once the action is done, stopping can take a while. */
export const controlContainer = (id: string, action: ContainerAction) =>
	post<void>(`/environments/local/containers/${encodeURIComponent(id)}/${action}`);

export const getEnvFile = (stack: string) =>
	request<EnvFile>(`${STACKS}/${encodeURIComponent(stack)}/env`);

/** `previous` is the content the edit started from. Fails if the file changed since. */
export const saveEnvFile = (stack: string, content: string, previous: string | null) =>
	send<void>('PUT', `${STACKS}/${encodeURIComponent(stack)}/env`, { content, previous });
