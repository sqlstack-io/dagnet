import { describe, expect, it } from 'vitest';
import { declaredColumnLineage, type DeclaringNode } from './declared-lineage';

const node = (key: string, columns: string[], lineage: DeclaringNode['lineage'] = {}): DeclaringNode => ({
	key,
	kind: 'asset',
	status: 'current',
	columns: columns.map((name) => ({ name, type: name === 'id' ? 'int' : null })),
	lineage
});

// raw.id → orders.order_id → report.order_id, raw.id → audit.id (a sibling reader of raw), report.total from orders.amount.
const nodes = [
	node('asset:raw', ['id', 'amount']),
	node('asset:orders', ['order_id', 'amount'], { order_id: [{ node: 'asset:raw', column: 'id' }], amount: [{ node: 'asset:raw', column: 'amount' }] }),
	node('asset:report', ['order_id', 'total'], { order_id: [{ node: 'asset:orders', column: 'order_id' }], total: [{ node: 'asset:orders', column: 'amount' }] }),
	node('asset:audit', ['id'], { id: [{ node: 'asset:raw', column: 'id' }] })
];

describe('declaredColumnLineage', () => {
	it('walks upstream through declarations and downstream by scanning other nodes', () => {
		const lineage = declaredColumnLineage(nodes, 'asset:orders')!;
		expect(lineage.edges).toEqual(
			expect.arrayContaining([
				['asset:raw.id', 'asset:orders.order_id', 'rename'],
				['asset:raw.amount', 'asset:orders.amount', 'passthrough'],
				['asset:orders.order_id', 'asset:report.order_id', 'passthrough'],
				['asset:orders.amount', 'asset:report.total', 'rename']
			])
		);
		expect(lineage.edges).toHaveLength(4);
		expect(lineage.models.map((m) => m.id).sort()).toEqual(['asset:orders', 'asset:raw', 'asset:report']);
	});

	it('leaves out another reader of an upstream column', () => {
		const lineage = declaredColumnLineage(nodes, 'asset:orders')!;
		expect(lineage.models.some((m) => m.id === 'asset:audit')).toBe(false);
	});

	it('is null for a node that declares no columns', () => {
		expect(declaredColumnLineage([node('asset:bare', [])], 'asset:bare')).toBeNull();
	});

	it('names a column an upstream node does not list, with an empty type', () => {
		const lineage = declaredColumnLineage([node('asset:out', ['x'], { x: [{ node: 'asset:elsewhere', column: 'y' }] })], 'asset:out')!;
		expect(lineage.models.find((m) => m.id === 'asset:elsewhere')).toEqual({ id: 'asset:elsewhere', name: 'elsewhere', kind: 'asset', status: 'none', columns: [{ name: 'y', type: '' }] });
	});
});
