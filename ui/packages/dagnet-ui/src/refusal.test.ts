import { describe, expect, it } from 'vitest';
import { refusalReader } from './refusal';

const refusalOf = refusalReader('dgn');

describe('a refused command', () => {
	it("is read by its code, and says the command's words without it", () => {
		expect(
			[
				"S007: unknown selector name 'zzz'",
				'dgn build: error[C900]: unrecognized arguments: --zz',
				"dgn: error[C900]: argument --concurrency: invalid int value: 'x'"
			].map((error) => refusalOf(error, null)).map((r) => [r.code, r.text])
		).toEqual([
			['S007', "Unknown selector name 'zzz'"],
			['C900', 'Unrecognized arguments: --zz'],
			['C900', "Argument --concurrency: invalid int value: 'x'"]
		]);
	});

	it('reads only its own binary as a coded refusal', () => {
		expect(refusalOf('other build: error[C900]: unrecognized arguments: --zz', null)).toMatchObject({ code: null, text: 'other build: error[C900]: unrecognized arguments: --zz' });
	});

	it('says an unknown selector name as what nothing matches, once the word is known', () => {
		expect(refusalOf("S007: unknown selector name 'zzz'", { start: 0, end: 3 }, 'zzz')).toMatchObject({ code: 'S007', text: 'Nothing matches `zzz`', word: { start: 0, end: 3 } });
		expect(refusalOf("limited_job: S007: unknown selector name 'zzz'", null, 'zzz').text, 'a group member keeps the words').toBe("limited_job: Unknown selector name 'zzz'");
	});

	it('keeps the words as they are when it gives no code', () => {
		expect(refusalOf("Unknown command 'bild'.", null)).toMatchObject({ code: null, text: "Unknown command 'bild'.", full: null });
	});

	it('leaves a message that starts with a quoted or flagged word as written, and keeps every line for the note', () => {
		expect(refusalOf("S013: selector 'test:x' selects a unit test", null).text).toBe("Selector 'test:x' selects a unit test");
		expect(refusalOf('S012: path selectors require an explicit root', null).text).toBe('Path selectors require an explicit root');
		expect(refusalOf('C123: --x\nmore', null)).toMatchObject({ code: 'C123', text: '--x', full: 'C123: --x\nmore' });
	});

	it("reads a group member's refusal by its code, keeping the job it names in front", () => {
		expect(refusalOf("limited_job: S007: unknown selector name 'zzz'", null)).toMatchObject({ code: 'S007', text: "limited_job: Unknown selector name 'zzz'" });
		expect(refusalOf('limited_job: dgn build: error[C900]: unrecognized arguments: --zz', null)).toMatchObject({ code: 'C900', text: 'limited_job: Unrecognized arguments: --zz' });
		// A message with a colon but no code after it stays as written.
		expect(refusalOf('note: something else', null)).toMatchObject({ code: null, text: 'note: something else' });
	});
});
