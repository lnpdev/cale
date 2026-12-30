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

async function get<T>(path: string): Promise<T> {
	const response = await fetch(`/api${path}`);

	if (!response.ok) {
		// The body is not JSON when a proxy in front of Cale fails.
		const body = await response.json().catch(() => null);
		throw new ApiError(
			response.status,
			body?.code ?? 'unknown',
			body?.message ?? `Request failed with status ${response.status}`
		);
	}

	return response.json();
}

export const getHealth = () => get<Health>('/health');
