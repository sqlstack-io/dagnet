// What a graph's layout needs and gives back, as plain data. It holds no layout code, so the page can send a
// layout to the worker and place its answer without loading the layout library.

import type { Edge, Node } from '@xyflow/svelte';

/** Which layout a graph takes. */
export type LayoutRequest = { kind: 'graph'; rankSep?: number; nodeSep?: number } | { kind: 'folder' } | { kind: 'job' } | { kind: 'member' };

/** A card's or box's geometry: all a layout reads of it. */
export type PlainNode = Pick<Node, 'id' | 'type' | 'parentId' | 'position' | 'width' | 'height' | 'measured'>;
export type PlainEdge = Pick<Edge, 'id' | 'source' | 'target'>;

/** The geometry of what is drawn, without the cards' data, which holds functions a worker can't be sent. */
export function plainGraph(nodes: readonly Node[], edges: readonly Edge[]): { nodes: PlainNode[]; edges: PlainEdge[] } {
	return {
		nodes: nodes.map(({ id, type, parentId, position, width, height, measured }) => ({ id, type, parentId, position, width, height, measured })),
		edges: edges.map(({ id, source, target }) => ({ id, source, target }))
	};
}

/**
 * The cards drawn, in the layout's order, each at its laid-out place and, for a box, its laid-out size. A card
 * keeps the size the canvas measured since the layout was asked for.
 */
export function placed(drawn: readonly Node[], laid: readonly PlainNode[]): Node[] {
	const byId = new Map(drawn.map((n) => [n.id, n]));
	return laid.map((l) => {
		const n = byId.get(l.id);
		if (!n) throw new Error(`The layout placed ${l.id}, which is not drawn`);
		const sized = l.width && l.height;
		return { ...n, position: l.position, width: l.width, height: l.height, measured: sized ? l.measured : n.measured };
	});
}
