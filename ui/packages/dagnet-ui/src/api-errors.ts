export class ApiError extends Error {
	constructor(
		message: string,
		readonly status: number
	) {
		super(message);
		this.name = 'ApiError';
	}
}

/** The server took the run, but reading it back failed: the run is under way, so it isn't a refusal. */
export class RunStartedError extends ApiError {
	constructor(message: string, status: number) {
		super(message, status);
		this.name = 'RunStartedError';
	}
}

/** Nothing changed: these paused sensors would turn on with missed events, and neither the change nor their code says what to do with them. */
export class SensorChoiceNeeded extends ApiError {
	constructor(
		message: string,
		readonly sensors: { id: string; name: string; backlog: { events: number; more: boolean } }[]
	) {
		super(message, 409);
		this.name = 'SensorChoiceNeeded';
	}
}

/** A server or recording without the read, such as the static demo's without node states. */
export function isUnsupported(error: unknown): boolean {
	return error instanceof ApiError && (error.status === 404 || error.status === 405 || error.status === 501);
}

/** A status that refuses a read: the session (401), the person's access (403), or what it names is gone (404). */
export function isRefusalStatus(status: number): boolean {
	return status === 401 || status === 403 || status === 404;
}

/** The server refused the read or no longer has what it names, so an earlier answer must not stay on screen. */
export function isRefusal(error: unknown): boolean {
	return error instanceof ApiError && isRefusalStatus(error.status);
}

/**
 * A refusal of the session or the person's access, which a page shows at once and never retries quietly. A 404 is
 * a refusal too, but may only mean a read came early, such as just after a launch, so it is retried first.
 */
export function isAccessRefusal(error: unknown): boolean {
	return error instanceof ApiError && (error.status === 401 || error.status === 403);
}

/** The server has no such thing, or none yet. */
export function isNotFound(error: unknown): boolean {
	return error instanceof ApiError && error.status === 404;
}

/**
 * The server's message for a failed `response` whose body read as `body`, parsed JSON or text: a JSON error's text,
 * or a 4xx plain-text body such as a request the route couldn't read; never an HTML page, nor a 5xx's own text, which
 * can name internal types. When the server logged the failure it names the request, so a person can quote it.
 */
export function errorText(body: unknown, response: Response): string {
	const plain = typeof body === 'string' && body.trim() && response.status < 500 && response.headers.get('content-type')?.startsWith('text/plain') ? body.trim() : null;
	const fields = (typeof body === 'object' && body !== null ? body : {}) as { message?: unknown; error?: unknown; request_id?: unknown };
	const said = fields.message ?? fields.error;
	const message = plain ?? (typeof said === 'string' ? said : `${response.status} ${response.statusText}`);
	return typeof fields.request_id === 'string' ? `${message} (request ${fields.request_id})` : message;
}

/** The error for a failed `response`, reading its body. */
export async function responseError(response: Response): Promise<ApiError> {
	const text = await response.text().catch(() => '');
	let body: unknown = text;
	try {
		body = JSON.parse(text);
	} catch {
		// A plain-text or empty body.
	}
	return new ApiError(errorText(body, response), response.status);
}
