import { execFileSync } from 'node:child_process';
import { appendFileSync, readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { color } from 'd3-color';
import postcss from 'postcss';
import { parse } from 'svelte/compiler';

const layout = fileURLToPath(new URL('./src/layout.css', import.meta.url));
const tokens = [];
postcss.parse(readFileSync(layout, 'utf8')).walkDecls(/^--/, d => {
	if ([':root', '.dark'].includes(d.parent.selector)) tokens.push([d.prop, d.value, d.parent.selector]);
});
const fallback = 'No matching token. Use an existing shared style or propose a new token.';
const spacing = /^(?:(?:scroll-)?(?:gap|margin|padding)(?:-|$)|(?:row|column)-gap$|(?:letter|word|border)-spacing$|text-indent$)/;
const length = /(?<![\w.-])-?(?:\d*\.)?\d+(?:px|r?(?:em|ch|ex|cap|ic|lh)|pt|(?:[sld]?v|cq)(?:[whib]|min|max)|%|cm|mm|in|pc|q)(?![\w-])/gi;
const colour = /#[\da-f]{3,8}\b|(?<![\w-])(?:rgba?|hsla?|hwb|oklch|oklab|lab|lch|color)\((?:[^()]|\((?:[^()]|\([^()]*\))*\))*\)|(?<![\w-])[a-z]+(?![\w-])/gi;
const utilityProperties = {
	bg: 'background-color', border: 'border-color', outline: 'outline-color', ring: '--tw-ring-color',
	shadow: 'box-shadow', tracking: 'letter-spacing', 'gap-x': 'column-gap', 'gap-y': 'row-gap',
	'space-x': 'margin-inline-end', 'space-y': 'margin-block-end'
};
const sides = { t: 'top', r: 'right', b: 'bottom', l: 'left', x: 'inline', y: 'block', s: 'inline-start', e: 'inline-end' };

function suggestion(prop, literal, theme) {
	let matches = [];
	if (/^\d*\.?\d+px$/.test(literal)) {
		const prefix = prop.startsWith('font') ? '--type-' : '--space-';
		let best = 1;
		for (const [name, value] of tokens) {
			if (!name.startsWith(prefix) || !value.endsWith('px')) continue;
			const distance = Math.abs(parseFloat(value) - parseFloat(literal));
			if (distance < best) matches = [];
			if (distance <= best) { best = distance; matches.push(name); }
		}
	} else if (theme) {
		const role = { color: '--foreground', background: '--background', 'background-color': '--background', 'border-color': '--border' }[prop];
		matches = tokens.filter(([name, value, scope]) => name === role && scope === theme && literal.toLowerCase() === value.toLowerCase()).map(([name]) => name);
	}
	return matches.length === 1 ? `Use var(${matches[0]}).` : fallback;
}

function declarations(file, text) {
	const entries = [];
	const tags = new Map();
	const starts = [0];
	for (const match of text.matchAll(/\n/g)) starts.push(match.index + 1);
	function add(start, end, property, value, theme) {
		const prop = property.toLowerCase();
		const literals = [];
		const clean = value.replace(/\/\*[\s\S]*?\*\/|url\([^)]*\)/g, '');
		if (spacing.test(prop) || prop === 'font-size' || prop === 'font') {
			const size = prop === 'font' ? clean.split(/\/(?![^()]*\))/)[0] : clean;
			literals.push(...(size.match(length) ?? []).filter(item => parseFloat(item) !== 0));
		}
		if (/^(?:--|color$|background|border|outline|fill|stroke|box-shadow|text-shadow|.*-color$)/.test(prop)) {
			for (const value of clean.match(colour) ?? []) {
				if (value.includes('(')) {
					const channels = value.slice(value.indexOf('(') + 1).replace(/var\(\s*--[\w-]+\s*\)/gi, '');
					if (/\d|#/.test(channels)) literals.push(value);
				} else if (value.startsWith('#') || (value.toLowerCase() !== 'transparent' && color(value))) literals.push(value);
			}
		}
		if (literals.length) entries.push({start, end, prop, value, theme, literals: [...new Set(literals)]});
	}
	function css(source, offset) {
		postcss.parse(source, {from: file}).walkDecls(d => {
			const selector = d.parent.selector;
			if (resolve(file) === layout && d.prop.startsWith('--') && [':root', '.dark'].includes(selector)) return;
			const theme = /^\.dark\b/.test(selector) ? '.dark' : selector === ':root' ? ':root' : null;
			add(offset + d.source.start.offset, offset + d.source.end.offset, d.prop, d.value, theme);
		});
	}
	if (file.endsWith('.css')) css(text, 0);
	if (file.endsWith('.svelte')) {
		const ast = parse(text, {modern: true, filename: file});
		if (ast.css) css(ast.css.content.styles, ast.css.content.start);
		function visit(node) {
			if (!node || typeof node !== 'object') return;
			if (node.attributes?.length) tags.set(node.start, node.attributes.at(-1).end);
			if (node.type === 'StyleDirective' || (node.type === 'Attribute' && node.name === 'style')) {
				// Preserve offsets and string literals, but never interpret JS names as CSS.
				const raw = text.slice(node.start, node.end).split('');
				function mask(part) {
					if (!part || typeof part !== 'object') return;
					if (part.type === 'Identifier') raw.fill(' ', part.start - node.start, part.end - node.start);
					for (const child of Object.values(part)) mask(child);
				}
				mask(node.value);
				if (node.type === 'StyleDirective') return add(node.start, node.end, node.name, raw.join(''));
				for (const m of raw.join('').matchAll(/([\w-]+)\s*:\s*([^;]+)/g)) {
					add(node.start + m.index, node.start + m.index + m[0].length, m[1], m[2].replace(/["']$/, ''));
				}
			}
			for (const child of Object.values(node)) visit(child);
		}
		visit(ast.fragment);
	}
	const utility = /(?<![\w-])(text|bg|border|fill|stroke|outline|ring|shadow|gap(?:-[xy])?|space-[xy]|[pm][trblxyse]?|tracking)-\[([^\]]+)\]|\[([\w-]+):([^\]]+)\]/g;
	const visible = text.replace(/<!--[\s\S]*?-->|\/\*[\s\S]*?\*\/|\/\/[^\n]*|(["'`])(?:\\.|(?!\1)[^\\\n])*\1/g,
		(s, quote) => quote ? s : ' '.repeat(s.length));
	for (const m of visible.matchAll(utility)) {
		const key = m[1];
		const value = (m[2] ?? m[4]).replaceAll('_', ' ');
		let prop = m[3] ?? utilityProperties[key] ?? key;
		if (key === 'text') prop = value.match(length) && !value.match(colour)?.some(v => v.includes('(')) ? 'font-size' : 'color';
		if (key && /^[pm]/.test(key)) {
			prop = key[0] === 'p' ? 'padding' : 'margin';
			if (key[1]) prop += `-${sides[key[1]]}`;
		}
		add(m.index, m.index + m[0].length, prop, value);
	}
	entries.sort((a, b) => a.start - b.start);
	const comments = [...text.matchAll(/\/\*\s*ui-literal:([\s\S]*?)\*\/|<!--\s*ui-literal:([\s\S]*?)-->/g)];
	for (const comment of comments) {
		const body = (comment[1] ?? comment[2]).trim();
		const match = /^([\w-]+):\s*(.+?);\s*reason:\s*(\S.*)$/s.exec(body);
		const after = comment.index + comment[0].length;
		const start = after + text.slice(after).match(/^\s*/)[0].length;
		const next = entries.find(d => d.start === start || (d.start > start && d.end <= tags.get(start)));
		if (match && next && next.prop === match[1] && next.literals.includes(match[2]) && !next.exception) {
			next.exception = body;
			next.declarationLine = starts.findLastIndex(n => n <= next.start) + 1;
			next.start = comment.index;
			next.literals = next.literals.filter(value => value !== match[2]);
		} else entries.push({start: comment.index, end: after, invalid: body});
	}
	for (const d of entries) {
		d.first = starts.findLastIndex(n => n <= d.start) + 1;
		d.last = starts.findLastIndex(n => n < d.end) + 1;
	}
	return entries;
}

export function checkFile(file, before, after, hunks) {
	const errors = [], exceptions = [];
	const old = declarations(file, before);
	const current = declarations(file, after);
	const overlaps = (d, line, count) => count && d.first < line + count && d.last >= line;
	// A removed comment can leave the declaration itself outside every added line.
	const uncovered = new Set();
	for (const p of old) {
		if (!p.exception) continue;
		let line = p.declarationLine;
		for (const h of hunks) {
			if (h.oldLine + h.removed <= p.declarationLine) line += h.added - h.removed;
		}
		if (hunks.some(h => overlaps(p, h.oldLine, h.removed) && h.oldLine + h.removed <= p.declarationLine)) {
			uncovered.add(`${line}:${p.prop}:${p.value}`);
		}
	}
	for (const d of current) {
		const edits = hunks.filter(h => overlaps(d, h.newLine, h.added) ||
			(!h.added && h.removed && d.first <= h.newLine && d.last > h.newLine));
		if (!edits.length && d.invalid !== undefined && old.some(p => p.exception === d.invalid)) {
			errors.push(`${file}:${d.first} stale ui-literal: ${d.invalid}`);
		}
		if (!edits.length && (d.exception || !uncovered.has(`${d.first}:${d.prop}:${d.value}`))) continue;
		const same = old.findIndex(p => edits.some(h => overlaps(p, h.oldLine, h.removed)) &&
			p.prop === d.prop && p.value === d.value && p.exception === d.exception && p.invalid === d.invalid);
		if (same !== -1) { old.splice(same, 1); continue; }
		const where = `${file}:${d.first}`;
		if (d.invalid !== undefined) { errors.push(`${where} invalid or unmatched ui-literal: ${d.invalid}`); continue; }
		if (d.exception) exceptions.push(`${where} ${d.exception}`);
		for (const value of d.literals) {
			const hint = /(?:calc|clamp|max|min)\(|\{/.test(d.value) ? fallback : suggestion(d.prop, value, d.theme);
			errors.push(`${where} ${d.prop}: ${value}. ${hint}`);
		}
	}
	return {errors, exceptions};
}

export function check(base) {
	if (!base || /^0+$/.test(base)) throw new Error('Supply a Git base revision for the UI check.');
	const git = (...args) => execFileSync('git', args, {encoding: 'utf8', maxBuffer: 32 * 1024 * 1024});
	const sha = git('rev-parse', '--verify', '--end-of-options', `${base}^{commit}`).trim();
	const paths = ['*.svelte', '*.css', '*.ts', '*.js', '*.tsx', '*.jsx'];
	const files = git('ls-files', '-z', '--', ...paths).split('\0').filter(Boolean);
	const changed = new Set(git('diff', '--no-renames', '--diff-filter=AM', '--name-only', '-z', sha, '--', ...paths).split('\0'));
	const prefix = git('rev-parse', '--show-prefix').trim();
	const errors = [], exceptions = [];
	let total = 0;
	for (const file of files) {
		let after;
		try { after = readFileSync(file, 'utf8'); } catch (e) { if (e.code === 'ENOENT') continue; throw e; }
		total += (after.match(/(?:\/\*|<!--)\s*ui-literal:/g) ?? []).length;
		if (!changed.has(prefix + file)) continue;
		const diff = git('--literal-pathspecs', 'diff', '--no-renames', '--no-ext-diff', '-U0', sha, '--', file);
		const hunks = [...diff.matchAll(/^@@ -(\d+)(?:,(\d+))? \+(\d+)(?:,(\d+))? @@/gm)]
			.map(([, from, removed = 1, to, added = 1]) => ({oldLine: +from, removed: +removed, newLine: +to, added: +added}));
		const before = diff.includes('\n--- /dev/null\n') ? '' : git('show', `${sha}:${prefix}${file}`);
		const result = checkFile(file, before, after, hunks);
		errors.push(...result.errors);
		exceptions.push(...result.exceptions);
	}
	const summary = [`UI exceptions: ${exceptions.length} new, ${total} total`, ...exceptions].join('\n');
	console.log(summary);
	if (process.env.GITHUB_STEP_SUMMARY) appendFileSync(process.env.GITHUB_STEP_SUMMARY, summary.replace(/^/gm, '    ') + '\n');
	if (errors.length) throw new Error(errors.join('\n'));
}

if (import.meta.main) {
	try { check(process.argv[2]); }
	catch (error) { console.error(error.message); process.exitCode = 1; }
}
