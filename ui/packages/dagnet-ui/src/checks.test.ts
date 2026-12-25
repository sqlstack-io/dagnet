import { describe, expect, it } from 'vitest';
import { cellText, parseOutcomeFilter } from './checks';

describe('parseOutcomeFilter', () => {
	it('reads the outcome a link asks for', () => {
		expect(parseOutcomeFilter('failing')).toBe('failing');
		expect(parseOutcomeFilter('warn')).toBe('warn');
	});

	it('shows every check for a missing or unknown outcome', () => {
		expect(parseOutcomeFilter(null)).toBe('all');
		expect(parseOutcomeFilter('broken')).toBe('all');
	});
});

describe('an evidence cell', () => {
	it('renders structured values as JSON and missing keys as NULL', () => {
		expect([cellText({ sku: 7 }), cellText([1, 'a']), cellText(null), cellText(undefined), cellText(false), cellText(3.5)]).toEqual(['{"sku":7}', '[1,"a"]', 'NULL', 'NULL', 'false', '3.5']);
	});
});
