/** The browser tab's title: the page's subject, or its section when it has none, then the product's name. */
export function pageTitle(product: string, section: string, subject?: string | null): string {
	return [subject?.trim() || section, product].join(' · ');
}
