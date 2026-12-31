// The selector parser (dagnet-selector-syntax), built to WebAssembly by `make ui-selector-wasm` and
// inlined in the bundle, so the UI splits and reads selections exactly as the CLI does. Compiled once, synchronously:
// it is a few tens of kilobytes, well under the size browsers allow on the main thread.

import wasm from './selector-syntax-wasm';

type Exports = {
	memory: WebAssembly.Memory;
	alloc(length: number): number;
	free(pointer: number, length: number): void;
	selection(pointer: number, length: number, kindsPointer: number, kindsLength: number): bigint;
	kinds(): bigint;
};

/** One comma part of a token, as the parser reads it; offsets are into the whole selection text. */
export type ParsedPart = { start: number; end: number } & (
	| { kind: string; value: string; upstream: boolean; downstream: boolean }
	| { path: [string, string]; upstream: boolean; downstream: boolean }
	| { error: { code: string; message: string } }
);
/** One whitespace-separated token and its comma parts. */
export type ParsedToken = { start: number; end: number; parts: ParsedPart[] };

const exports = (() => {
	// A loop, not `Uint8Array.from` with a mapping function, which would call it once for each of the tens of thousands of bytes.
	const text = atob(wasm.slice(wasm.indexOf(',') + 1));
	const bytes = new Uint8Array(text.length);
	for (let i = 0; i < text.length; i++) bytes[i] = text.charCodeAt(i);
	return new WebAssembly.Instance(new WebAssembly.Module(bytes)).exports as unknown as Exports;
})();

function json(packed: bigint): unknown {
	const pointer = Number(packed >> 32n);
	const length = Number(packed & 0xffffffffn);
	const text = new TextDecoder().decode(new Uint8Array(exports.memory.buffer, pointer, length));
	exports.free(pointer, length);
	return JSON.parse(text);
}

/** Copies `text` into the parser's memory as UTF-8: its pointer and length, which the caller gives back to `free`. */
function written(text: string): [number, number] {
	const bytes = new TextEncoder().encode(text);
	const pointer = exports.alloc(bytes.length);
	new Uint8Array(exports.memory.buffer, pointer, bytes.length).set(bytes);
	return [pointer, bytes.length];
}

/** Every kind a selector may name before `:` in SQLBuild and Dagnet. */
export const SELECTOR_KINDS = json(exports.kinds()) as readonly string[];

let kinds: readonly string[] = SELECTOR_KINDS;

/** Reads selections with a product's own kinds, such as SQLTide's `pipeline` and `model`, in place of `SELECTOR_KINDS`; call it once, before the app reads any selection. */
export function setSelectorKinds(own: readonly string[]): void {
	kinds = own;
}

/** The kinds a selector may name before `:` in this app. */
export const selectorKinds = (): readonly string[] => kinds;

/** `text`'s tokens and their parts, as `sqb build -s` reads them, or the product's CLI with its own kinds. */
export function readSelection(text: string): ParsedToken[] {
	const [pointer, length] = written(text);
	const [kindsPointer, kindsLength] = written(kinds.join('\n'));
	const tokens = json(exports.selection(pointer, length, kindsPointer, kindsLength)) as ParsedToken[];
	exports.free(pointer, length);
	exports.free(kindsPointer, kindsLength);
	return tokens;
}
