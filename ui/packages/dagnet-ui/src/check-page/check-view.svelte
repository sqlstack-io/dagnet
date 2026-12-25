<script lang="ts">
	import type { Snippet } from 'svelte';
	import Button from '@sqlstack/ui-kit/button/button.svelte';
	import KeyValues from '@sqlstack/ui-kit/key-values.svelte';
	import DataTable from '@sqlstack/ui-kit/list/data-table.svelte';
	import StatusLabel from '@sqlstack/ui-kit/list/status-label.svelte';
	import type { TableColumn } from '@sqlstack/ui-kit/list/table-columns';
	import PageBody from '@sqlstack/ui-kit/page-body.svelte';
	import Panel from '@sqlstack/ui-kit/panel.svelte';
	import { formatAgo, formatStamp } from '@sqlstack/ui-kit/time';
	import OutcomeStrip from '../outcome-strip.svelte';
	import { cellText, checkOutcomeLabel, checkOutcomeTone, checkValue, type CheckEvaluation, type CheckOutcome, type EvaluationMode } from '../checks';

	/** One result as the history lists it, with the run that evaluated it. */
	type HistoryRow = CheckEvaluation & { run: { label: string; title: string; href: string | null } };
	/** Rows a failing result kept, as the product stored them. */
	type Evidence = { columns: string[]; rows: unknown[][]; truncated: boolean };
	type Facts = { label: string; value?: string; title?: string; help?: string; tone?: string; mono?: boolean; content?: Snippet }[];

	// A check's page below the top bar: its name and newest outcome, recent results and their history with any
	// evidence they kept, and the check's definition in a side panel. The host adds sections (SQLBuild's SQL that
	// ran) and the rail's rows.
	let {
		id,
		name,
		outcome,
		facts = null,
		description = null,
		backHref,
		error = null,
		missing,
		now,
		history,
		evaluationMode,
		results = true,
		historyHelp,
		evidence = null,
		definition,
		node = null,
		latest = null,
		sections
	}: {
		id: string;
		/** Undefined while reading; null when the snapshot has no such check. */
		name: string | null | undefined;
		outcome: CheckOutcome | null;
		/** One line of its attributes beside the name, with a tooltip explaining them. */
		facts?: { text: string; title: string } | null;
		description?: string | null;
		backHref: string;
		error?: string | null;
		missing: Snippet;
		now: number;
		/** Newest first. */
		history: HistoryRow[];
		evaluationMode: EvaluationMode;
		/** Shows each result's violations or measurement; off for checks that only pass or fail. */
		results?: boolean;
		historyHelp?: string;
		/** Reads a result's kept rows; null where the product keeps none. `refusal` says why the person may not. */
		evidence?: { refusal: string | null; load: (resultId: string) => Promise<Evidence> } | null;
		definition: Facts;
		/** Where the check is attached, as links. */
		node?: { label: string; href: string | null }[] | null;
		latest?: Facts | null;
		sections?: Snippet;
	} = $props();

	let shownEvidence = $state<Evidence | null>(null);
	let evidenceFor = $state<string | null>(null);
	let evidenceBusy = $state<string | null>(null);
	let evidenceError = $state<string | null>(null);
	async function showEvidence(resultId: string) {
		if (!evidence) return;
		evidenceBusy = resultId;
		evidenceError = null;
		try {
			shownEvidence = await evidence.load(resultId);
			evidenceFor = resultId;
		} catch (e) {
			evidenceError = e instanceof Error ? e.message : String(e);
		} finally {
			evidenceBusy = null;
		}
	}
	const columns = $derived<TableColumn[]>([
		{ id: 'checked', label: 'Checked', width: '120px' },
		{ id: 'outcome', label: 'Outcome', width: '130px' },
		...(results ? [{ id: 'value', label: evaluationMode === 'measurement' ? 'Measured' : 'Violations', width: '110px', align: 'right' as const }] : []),
		{ id: 'run', label: 'Run', minWidth: 160 },
		...(evidence ? [{ id: 'evidence', label: 'Evidence', width: '120px', truncate: false }] : [])
	]);
</script>

<div class="flex min-h-0 flex-1 flex-col">
	<div class="head">
		<a href={backHref} class="back">← Checks</a>
		<code class="title">{name ?? id}</code>
		{#if name}
			{#if outcome}<StatusLabel tone={checkOutcomeTone[outcome]} label={checkOutcomeLabel[outcome]} />{:else}<StatusLabel tone="var(--sb-text-faint)" label="Not checked yet" muted />{/if}
			{#if facts}<span class="faint" title={facts.title}>{facts.text}</span>{/if}
		{/if}
	</div>
	{#if error}<div class="msg err">Couldn't load this check: {error}</div>{:else if name === null}<div class="msg">{@render missing()}</div>{/if}

	{#if name}
		<div class="split flex min-h-0 flex-1">
			<PageBody padding="18px 24px">
				{#if description}<p class="description">{description}</p>{/if}
				{#if history.length}
					<Panel title="Recent results" note="Last {history.length}">
						<OutcomeStrip outcomes={[...history].reverse().map((e) => e.outcome)} tones={checkOutcomeTone} caption="Last {history.length} results" />
					</Panel>
				{/if}

				<Panel title="History" help={historyHelp}>
					<DataTable class="static" embedded {columns} rows={history} key={(e) => e.id} empty="No results recorded yet.">
						{#snippet row(e)}
							<tr class:selected={evidenceFor === e.id}>
								<td><span title={formatStamp(e.evaluatedAt)}>{formatAgo(e.evaluatedAt, now)}</span></td>
								<td><StatusLabel tone={checkOutcomeTone[e.outcome]} label={checkOutcomeLabel[e.outcome]} /></td>
								{#if results}<td class="num">{checkValue(e, evaluationMode)}</td>{/if}
								<td>{#if e.run.href}<a class="link mono" href={e.run.href} title={e.run.title}>{e.run.label}</a>{:else}<span class="faint" title={e.run.title}>{e.run.label}</span>{/if}</td>
								{#if evidence}
									<td>
										{#if e.evidenceCount}
											<span title={evidence.refusal ?? undefined}>
												<Button variant="outline" size="sm" disabled={evidence.refusal !== null || evidenceBusy === e.id} onclick={() => showEvidence(e.id)}>{e.evidenceCount}{e.evidenceTruncated ? '+' : ''} rows</Button>
											</span>
										{:else}<span class="faint">—</span>{/if}
									</td>
								{/if}
							</tr>
						{/snippet}
					</DataTable>
				</Panel>

				{#if evidenceError}<div class="msg err">{evidenceError}</div>{/if}
				{#if shownEvidence}
					<Panel title="Evidence" note="Sample rows" audited>
						{#snippet actions()}<Button variant="link" size="inline" onclick={() => ((shownEvidence = null), (evidenceFor = null))}>Close</Button>{/snippet}
						<DataTable class="static evidence" embedded columns={shownEvidence.columns.map((col, i) => ({ id: `${i}`, label: col, minWidth: 100 }))} rows={shownEvidence.rows.map((cells, i) => ({ cells, i }))} key={(r) => r.i} empty="No rows were stored.">
							{#snippet row(r)}
								<tr>{#each r.cells as v, j (j)}<td class="mono">{cellText(v)}</td>{/each}</tr>
							{/snippet}
						</DataTable>
						{#if shownEvidence.truncated}<p class="faint note" title="More rows matched than were stored">Truncated</p>{/if}
					</Panel>
				{/if}
				{@render sections?.()}
			</PageBody>
			<aside class="rail sb-scroll">
				<h3>Definition</h3>
				<KeyValues rows={definition} />
				{#if node?.length}
					<h3>{node.length === 1 ? 'Node' : 'Nodes'}</h3>
					<p class="nodes">{#each node as n (n.label)}{#if n.href}<a class="link mono" href={n.href}>{n.label}</a>{:else}<code>{n.label}</code>{/if}{/each}</p>
				{/if}
				{#if latest}
					<h3>Latest</h3>
					<KeyValues rows={latest} />
				{/if}
			</aside>
		</div>
	{/if}
</div>

<style>
	.head {
		display: flex;
		align-items: center;
		gap: 12px;
		padding: 12px 24px;
		border-bottom: 1px solid var(--border);
		font-size: 12.5px;
	}
	.back {
		color: var(--muted-foreground);
		font-size: 13px;
	}
	.title {
		min-width: 0;
		font: 600 14px var(--font-mono);
		overflow-wrap: anywhere;
	}
	.faint {
		color: var(--muted-foreground);
	}
	.msg {
		padding: 14px 24px;
		color: var(--muted-foreground);
		font-size: 13px;
	}
	.err {
		color: var(--sb-error);
	}
	.description {
		margin: 0 0 18px;
		color: var(--muted-foreground);
		font-size: 13px;
	}
	.rail {
		width: 340px;
		flex-shrink: 0;
		overflow: auto;
		padding: 18px 20px;
		border-left: 1px solid var(--border);
		font-size: 12.5px;
	}
	h3 {
		margin: 20px 0 8px;
		color: var(--sb-text-faint);
		font-size: 12px;
		font-weight: 500;
	}
	h3:first-child {
		margin-top: 0;
	}
	.nodes {
		display: flex;
		flex-direction: column;
		gap: 4px;
		margin: 0;
	}
	code,
	.mono {
		font-family: var(--font-mono);
		font-size: 11.5px;
	}
	.link {
		color: var(--primary);
	}
	tr.selected td {
		background: var(--sb-hover);
	}
	.note {
		margin-top: 8px;
		font-size: 12px;
	}
	:global(.evidence) td {
		font-size: 12px;
	}
	/* Below 1024px the sidebar and the side panel leave the page too little room beside each other: the header
	   wraps under the back link, and the side panel follows the page in one scroll. */
	@media (max-width: 1023px) {
		.head {
			flex-wrap: wrap;
			gap: 6px 12px;
			padding: 10px 16px;
		}
		.back {
			flex-basis: 100%;
		}
		.split {
			flex-direction: column;
			overflow-y: auto;
		}
		.split > :global(.page-body) {
			flex: none;
			overflow: visible;
		}
		.rail {
			width: auto;
			overflow: visible;
			border-top: 1px solid var(--border);
			border-left: 0;
		}
	}
</style>
