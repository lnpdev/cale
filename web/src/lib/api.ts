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

export interface Stack {
	name: string;
	containers: Container[];
}

export interface StackListing {
	stacks: Stack[];
	standalone: Container[];
}

type Fetch = typeof fetch;

async function request<T>(path: string, init?: RequestInit, fetcher: Fetch = fetch): Promise<T> {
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

	return response.status === 204 ? (undefined as T) : response.json();
}

function post<T>(path: string, body?: unknown): Promise<T> {
	return request<T>(path, {
		method: 'POST',
		headers: body === undefined ? undefined : { 'Content-Type': 'application/json' },
		body: JSON.stringify(body)
	});
}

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

export const getStacks = (environment = 'local') =>
	request<StackListing>(`/environments/${encodeURIComponent(environment)}/stacks`);
