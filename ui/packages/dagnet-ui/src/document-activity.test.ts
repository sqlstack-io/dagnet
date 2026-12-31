import { afterEach, expect, it, vi } from 'vitest';
import { visibleInterval, visibleStream } from './document-activity';

afterEach(() => {
	vi.unstubAllGlobals();
	vi.useRealTimers();
});

it('catches up once, keeping short absences connected and closing a long absence', () => {
	vi.useFakeTimers();
	const page = Object.assign(new EventTarget(), { hidden: true });
	vi.stubGlobal('document', page);
	const show = (visible: boolean) => {
		page.hidden = !visible;
		page.dispatchEvent(new Event('visibilitychange'));
	};
	const close = vi.fn();
	const open = vi.fn(() => close);
	const tick = vi.fn();
	const stopStream = visibleStream(open);
	const stopTimer = visibleInterval(tick, 1000);
	try {
		vi.advanceTimersByTime(5000);
		expect(open).not.toHaveBeenCalled();
		expect(tick).not.toHaveBeenCalled();
		show(true);
		vi.advanceTimersByTime(0);
		expect(tick).toHaveBeenCalledTimes(1);
		show(false);
		vi.advanceTimersByTime(59_999);
		show(true);
		vi.advanceTimersByTime(1);
		expect(open).toHaveBeenCalledTimes(1);
		expect(close).not.toHaveBeenCalled();
		expect(tick).toHaveBeenCalledTimes(2);
		show(false);
		vi.advanceTimersByTime(60_000);
		expect(close).toHaveBeenCalledTimes(1);
		show(true);
		expect(open).toHaveBeenCalledTimes(2);
	} finally {
		stopStream();
		stopTimer();
	}
	show(false);
	show(true);
	vi.advanceTimersByTime(1000);
	expect(close).toHaveBeenCalledTimes(2);
	expect(open).toHaveBeenCalledTimes(2);
	expect(tick).toHaveBeenCalledTimes(2);
});
