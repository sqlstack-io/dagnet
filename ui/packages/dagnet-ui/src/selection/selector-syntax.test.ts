// The committed WebAssembly parser reads every corpus selection as sqb's Rust parser does: the corpus is what
// `make ui-selector-wasm` writes from the Rust parser's tests, so a stale parser module fails here.
import { afterEach, describe, expect, it } from 'vitest';
import corpus from './selector-corpus.json';
import { readSelection, SELECTOR_KINDS, setSelectorKinds } from './selector-syntax';
import { isKnownType, parseSelection } from './syntax';

describe('the WebAssembly selector parser', () => {
	it.each(corpus.map((c) => [JSON.stringify(c.input), c] as const))('reads %s as sqb does', (_, { input, tokens }) => {
		expect(readSelection(input)).toEqual(tokens);
	});

	it('names every kind sqb accepts before a colon', () => {
		const named = new Set(corpus.flatMap((c) => c.tokens.flatMap((t) => t.parts.flatMap((p) => ('kind' in p && c.input.includes(`${p.kind}:`) ? [p.kind] : [])))));
		expect([...SELECTOR_KINDS].sort()).toEqual([...named].sort());
	});

	describe("with a product's own kinds", () => {
		afterEach(() => setSelectorKinds(SELECTOR_KINDS));

		it('accepts only those kinds before a colon', () => {
			setSelectorKinds(['pipeline', 'model']);
			const [own, other] = parseSelection('+pipeline:orders,model:daily_revenue+ tag:finance');
			expect(own.parts.map((p) => [p.kind, p.value, p.up, p.down])).toEqual([
				['pipeline', 'orders', true, false],
				['model', 'daily_revenue', false, true]
			]);
			expect(other.parts[0]).toMatchObject({ type: 'tag', kind: null, error: { code: 'S005' } });
			expect([isKnownType('pipeline'), isKnownType('tag')]).toEqual([true, false]);
		});
	});

});
