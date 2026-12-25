// Folders by what needs attention.

import type { GroupStatus } from './types';

/** Whether a folder has failed, changed or behind nodes. */
export function needsAttention(g: GroupStatus): boolean {
	return g.failed > 0 || g.changed > 0 || g.behind > 0;
}

/** Folders by what needs attention: most failed, then most changed, then most behind, then largest, then by name. */
export function sortFolders(groups: readonly GroupStatus[]): GroupStatus[] {
	return [...groups].sort(
		(a, b) => b.failed - a.failed || b.changed - a.changed || b.behind - a.behind || b.total - a.total || a.group.localeCompare(b.group)
	);
}
