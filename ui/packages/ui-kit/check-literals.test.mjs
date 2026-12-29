import assert from 'node:assert/strict';
import test from 'node:test';
import { checkFile } from './check-literals.mjs';

const added = [{ oldLine: 0, removed: 0, newLine: 1, added: 100 }];
const css = value => checkFile('card.css', '', `.card { ${value} }`, added);

test('a multiline edit checks the entire declaration but not its unchanged neighbour', () => {
	const before = '.a { padding:\n  4px; gap: 2px; }';
	const result = checkFile('card.css', before, before.replace('4px', '8px'),
		[{ oldLine: 2, removed: 1, newLine: 2, added: 1 }]);
	assert.equal(result.errors.length, 1);
	assert.match(result.errors[0], /card.css:1 padding: 8px.*--space-4/);
});

test('the closest token must be unique, comparable and in the right scale', () => {
	assert.match(css('font-size: 13px').errors[0], /--type-body/);
	assert.match(css('gap: 15px').errors[0], /--space-7/);
	for (const value of ['gap: 3px', 'gap: 6em', 'font-size: 42px', 'color: #ffffff']) {
		assert.match(css(value).errors[0], /No matching token/);
	}
	assert.deepEqual(css('margin: 0 var(--space-1); color: var(--foreground)').errors, []);
});

test('style blocks, inline declarations, directives and arbitrary utilities are checked', () => {
	const source = `<div class="md:gap-[5px] text-[11px]" style="padding: 7px" style:color="#abc"></div>
		<style>.card { margin: 4px; }</style>`;
	const { errors } = checkFile('card.svelte', '', source, added);
	assert.equal(errors.length, 5);
	for (const value of ['5px', '11px', '7px', '#abc', '4px']) assert.ok(errors.some(e => e.includes(value)));
});

test('one reason covers one exact declaration only', () => {
	const note = '/* ui-literal: gap: 3px; reason: align with chart */';
	const result = css(`${note} gap: 3px; gap: 3px;`);
	assert.equal(result.exceptions.length, 1);
	assert.match(result.exceptions[0], /align with chart/);
	assert.equal(result.errors.length, 1);
	for (const bad of [note.replace('3px', '*'), note.replace('align with chart', ''), note.replace('gap', 'padding'), note.replace('3px', '4px')]) {
		assert.match(css(`${bad} gap: 3px`).errors.join('\n'), /unmatched/);
	}
	const before = `.a {\n${note}\ngap: 3px;\n}`;
	const stale = checkFile('card.css', before, before.replace('gap: 3px;\n', ''),
		[{ oldLine: 3, removed: 1, newLine: 2, added: 0 }]);
	assert.match(stale.errors[0], /stale/);
});

test('removing an exception exposes its declaration, not the next unchanged neighbour', () => {
	const before = '.a {\n/* ui-literal: gap: 3px; reason: align */\ngap: 3px;\npadding: 5px;\n}';
	for (const removed of [1, 2]) {
		const lines = before.split('\n');
		lines.splice(1, removed);
		const result = checkFile('card.css', before, lines.join('\n'),
			[{ oldLine: 2, removed, newLine: 1, added: 0 }]);
		assert.equal(result.errors.length, 2 - removed);
	}
});

test('inline exceptions follow element boundaries and text utilities accept percentage sizes', () => {
	const source = `<!-- ui-literal: gap: 3px; reason: align -->
		<div class={cls} style="gap: 3px"><span class="text-[120%]"></span></div>`;
	const result = checkFile('card.svelte', '', source, added);
	assert.equal(result.exceptions.length, 1);
	assert.equal(result.errors.length, 1);
	assert.match(result.errors[0], /font-size: 120%/);
});

test('utility exceptions do not move to another property', () => {
	const before = `<!-- ui-literal: color: #fff; reason: white ink -->\n<span class="text-[#fff]"></span>`;
	const result = checkFile('card.svelte', before, before.replace('text-', 'bg-'),
		[{ oldLine: 2, removed: 1, newLine: 2, added: 1 }]);
	assert.match(result.errors.join('\n'), /background-color: #fff/);
	assert.match(result.errors.join('\n'), /stale/);
});

test('ignore comments and expression identifiers, retain literal branches and distinct utility roles', () => {
	const script = `const url = "https://example.com"; const gap = "gap-[3px]"; // formerly gap-[5px]`;
	const result = checkFile('row.ts', '', script, added);
	assert.equal(result.errors.length, 1);
	assert.match(result.errors[0], /gap: 3px/);
	const source = `<!-- retired: gap-[5px] -->
		<span style:color={row.red} style="background: {row.blue ? 'white' : row.grey}"
			class="pt-[3px] shadow-[#fff] gap-y-[4px]"></span>`;
	const { errors } = checkFile('card.svelte', '', source, added);
	assert.equal(errors.length, 4);
	for (const label of ['background: white', 'padding-top: 3px', 'box-shadow: #fff', 'row-gap: 4px']) {
		assert.ok(errors.some(e => e.includes(label)), label);
	}
});

test('nested colours and relative lengths have no token, and line height is not a size', () => {
	assert.deepEqual(css('color: rgb(var(--channels-2)); background: hsl(var(--tone) / var(--alpha))').errors, []);
	const { errors } = css('gap: 3vmin; font-size: 2cap; color: rgb(10 20 30 / var(--opacity)); font: 13px/20px sans-serif');
	assert.equal(errors.length, 4);
	for (const value of ['3vmin', '2cap', 'rgb(10 20 30 / var(--opacity))']) {
		assert.ok(errors.some(e => e.includes(`${value}. No matching token`)));
	}
	assert.match(errors[3], /13px.*--type-body/);
});
