// The committed WebAssembly parser reads every corpus selection as sqb's Rust parser does: the corpus is what
// `make ui-selector-wasm` writes from the Rust parser's tests, so a stale parser module fails here.
import { describe, expect, it } from 'vitest';
import corpus from './selector-corpus.json';
import { readSelection, SELECTOR_KINDS } from './selector-syntax';

describe('the WebAssembly selector parser', () => {
	it.each(corpus.map((c) => [JSON.stringify(c.input), c] as const))('reads %s as sqb does', (_, { input, tokens }) => {
		expect(readSelection(input)).toEqual(tokens);
	});

	it('names every kind sqb accepts before a colon', () => {
		const named = new Set(corpus.flatMap((c) => c.tokens.flatMap((t) => t.parts.flatMap((p) => ('kind' in p && c.input.includes(`${p.kind}:`) ? [p.kind] : [])))));
		expect([...SELECTOR_KINDS].sort()).toEqual([...named].sort());
	});

});
