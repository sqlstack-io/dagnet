// What the Artifact store page reads of `dgn server`: each target's store as configured, and whether it answered just now.
import type { components } from '@sqlstack/dagnet-ui/schema';
import { formatAgo, formatStamp } from '@sqlstack/ui-kit/time';
import { readAt } from '$lib/runs';

export type ArtifactStore = components['schemas']['ArtifactStoreSource'] & { id: string };

/** Every target's artifact store; each read lists the store, so it is a fresh check. */
export async function listArtifactStores(): Promise<ArtifactStore[]> {
	const stores = await readAt<components['schemas']['ArtifactStoreSource'][]>('/api/admin/artifact-stores');
	return stores.map((s) => ({ ...s, id: s.target }));
}

/** e.g. "S3 · aws · eu-north-1", or "Local folder". */
export const storeSubtitle = (s: ArtifactStore) => (s.kind === 's3' ? ['S3', s.cloud, s.region].filter(Boolean).join(' · ') : 'Local folder');

/** e.g. "reachable 3s ago". */
export const checkWords = (s: ArtifactStore, now: number) => `${s.reachable ? 'reachable' : 'couldn’t reach'} ${formatAgo(s.checked_at, now)}`;

/** The tooltip: the exact time, and what the store said when it didn't answer. */
export const checkTitle = (s: ArtifactStore) => [formatStamp(s.checked_at), s.problem].filter(Boolean).join('\n');

/** The store's source as key-value rows: where it is, never how the server signs in to it. */
export function sourceRows(s: ArtifactStore): { label: string; value: string; mono?: boolean; tone?: string; help?: string }[] {
	if (s.kind !== 's3') return [{ label: 'Kind', value: 'Local folder' }, { label: 'Folder', value: s.prefix, mono: true }];
	return [
		{ label: 'Kind', value: 'S3' },
		{ label: 'Cloud', value: s.cloud === 'aws' ? 'AWS' : `S3-compatible · ${s.cloud}`, help: 'AWS, or the endpoint of an S3-compatible service the server is set to use' },
		{ label: 'Region', value: s.region ?? '—', mono: !!s.region },
		{ label: 'Bucket', value: s.bucket ?? '—', mono: true },
		{ label: 'Path prefix', value: s.prefix || '(bucket root)', mono: !!s.prefix, tone: s.prefix ? undefined : 'var(--sb-text-faint)' }
	];
}
