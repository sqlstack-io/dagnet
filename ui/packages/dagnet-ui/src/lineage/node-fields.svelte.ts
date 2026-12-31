// Node field preferences for the lineage graph ("Node fields" control).
// Global (applies to all nodes). Persisted to localStorage so a user's
// choice of what to show on nodes survives reloads.

export type NodeFieldKey =
	| 'status'
	| 'checks'
	| 'lastBuilt'
	| 'description'
	| 'tags'
	| 'kind'
	| 'jobConcurrencyLimits'
	| 'columns';

export type NodeField = { key: NodeFieldKey; label: string };

export const NODE_FIELDS: NodeField[] = [
	{ key: 'status', label: 'Status' },
	{ key: 'checks', label: 'Checks' },
	{ key: 'lastBuilt', label: 'Last built' },
	{ key: 'description', label: 'Description' },
	{ key: 'kind', label: 'Kind' },
	{ key: 'jobConcurrencyLimits', label: 'Job concurrency limits' },
	{ key: 'tags', label: 'Tags' },
	{ key: 'columns', label: 'Column count' }
];

const STORAGE_KEY = 'sqlbuild.lineage.nodeFields';

function load(): Partial<Record<NodeFieldKey, boolean>> {
	try {
		const raw = typeof localStorage !== 'undefined' && localStorage.getItem(STORAGE_KEY);
		const saved = raw ? JSON.parse(raw) ?? {} : {};
		if (saved.jobConcurrencyLimits === undefined && typeof saved.jobPools === 'boolean') {
			saved.jobConcurrencyLimits = saved.jobPools;
		}
		return saved;
	} catch {
		return {};
	}
}

class NodeFieldsState {
	private defaults: readonly NodeFieldKey[] = ['status', 'checks', 'lastBuilt', 'kind', 'jobConcurrencyLimits', 'tags'];
	value = $state(this.fields(load()));

	/** Call once at app startup. A person's saved choices take precedence over the host's list. */
	setDefaults(keys: readonly NodeFieldKey[]) {
		this.defaults = keys;
		this.value = this.fields(load());
	}

	private fields(saved: Partial<Record<NodeFieldKey, boolean>>) {
		return Object.fromEntries(NODE_FIELDS.map(({ key }) => [key, saved[key] ?? this.defaults.includes(key)])) as Record<NodeFieldKey, boolean>;
	}

	toggle(key: NodeFieldKey) {
		this.value = { ...this.value, [key]: !this.value[key] };
		this.persist();
	}

	reset() {
		this.value = this.fields({});
		this.persist();
	}

	private persist() {
		if (typeof localStorage !== 'undefined') {
			localStorage.setItem(STORAGE_KEY, JSON.stringify(this.value));
		}
	}
}

export const nodeFields = new NodeFieldsState();
