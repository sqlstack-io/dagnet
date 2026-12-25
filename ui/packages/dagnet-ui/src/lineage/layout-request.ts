// Runs a graph's layout on plain data: the layout worker runs it off the page's thread. A layout reads only each
// card's and box's id, type, parent and size, and the edges' ends; it answers with each one's place, and each box's
// size.

import type { Edge, Node } from '@xyflow/svelte';
import { layoutFolderGraph } from './folder-graph';
import { layoutJobGraph } from './job-graph';
import { layoutGraph } from '@sqlstack/ui-kit/graph/layout';
import { layoutMemberGraph } from './member-graph';
import { plainGraph, type LayoutRequest, type PlainEdge, type PlainNode } from './layout-geometry';

/** Lays a plain graph out; what the worker runs. */
export function runLayout(request: LayoutRequest, nodes: PlainNode[], edges: PlainEdge[]): PlainNode[] {
	const [n, e] = [nodes as Node[], edges as Edge[]];
	const laid = request.kind === 'folder' ? layoutFolderGraph(n, e) : request.kind === 'job' ? layoutJobGraph(n, e) : request.kind === 'member' ? layoutMemberGraph(n, e) : layoutGraph(n, e, request);
	return plainGraph(laid, []).nodes;
}
