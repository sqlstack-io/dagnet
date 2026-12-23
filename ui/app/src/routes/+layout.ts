// A static bundle `dgn server` serves: no server rendering, and every read happens in the browser.
export const ssr = false;
export const prerender = false;
export const trailingSlash = 'never';

// The first paint waits for the web fonts, up to a limit, so text doesn't reflow when they arrive.
// The build imports this module outside a browser to read its options.
const FONTS = ['13px "Inter Variable"', '600 15px "Space Grotesk Variable"', '12px "IBM Plex Mono"', '500 12px "IBM Plex Mono"'];
const fontsReady =
	typeof document === 'undefined'
		? Promise.resolve()
		: Promise.race([Promise.all(FONTS.map((font) => document.fonts.load(font))).catch(() => undefined), new Promise((resolve) => setTimeout(resolve, 1500))]);

export const load = async () => {
	await fontsReady;
};
