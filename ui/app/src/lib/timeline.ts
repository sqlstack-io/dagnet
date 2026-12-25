import type { Resource } from '@sqlstack/ui-kit/list/resource';
import type { Timeline } from '@sqlstack/dagnet-ui/runs';
import { createResource } from '$lib/resource.svelte';
import { runsClient } from '$lib/runs';

/** The run timeline's read of the chosen location: the window it asks for, read again when runs or ticks change. */
export const readTimeline = (window: () => { since: string; until: string }): Resource<Timeline> =>
	createResource((scope) => runsClient.timeline(scope, window()), ['runs', 'ticks']);
