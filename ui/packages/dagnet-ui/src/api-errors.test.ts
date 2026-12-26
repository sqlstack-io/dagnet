import { describe, expect, it } from 'vitest';
import { ApiError, errorText, isAccessRefusal, isRefusal } from './api-errors';

const reply = (status: number, contentType = 'application/json') => new Response(null, { status, headers: { 'content-type': contentType } });

describe('the refusal rule both apps share', () => {
	it('drops an earlier answer on 401, 403 and 404, and shows only 401 and 403 at once', () => {
		const statuses = [400, 401, 403, 404, 409, 500];
		expect(statuses.map((s) => [s, isRefusal(new ApiError('x', s)), isAccessRefusal(new ApiError('x', s))])).toEqual([
			[400, false, false],
			[401, true, true],
			[403, true, true],
			[404, true, false],
			[409, false, false],
			[500, false, false]
		]);
	});
});

describe("a failed read's message", () => {
	it('names the request the server logged, so a person can quote it', () => {
		expect(errorText({ error: 'run not found', request_id: '0190f2d4-0000-7000-8000-000000000001' }, reply(404))).toBe('run not found (request 0190f2d4-0000-7000-8000-000000000001)');
	});

	it("shows a 4xx plain-text body, but never a 5xx's own text, which can name internal types", () => {
		expect([errorText('Invalid URL: bad run', reply(400, 'text/plain')), errorText('panicked at src/x.rs', reply(500, 'text/plain'))]).toEqual(['Invalid URL: bad run', '500 ']);
	});
});
