# Check a UI change

From `ui/`, run `npm ci` with Node 24, then `npm run check:literals -- origin/main`.
Stage new files so Git includes them. Use the branch you are targeting as the
base. CI compares against the pull request or merge group base, or the previous
commit on a push. Fetch missing history before running the check.

Use the shared tokens in `packages/ui-kit/src/layout.css` for new styles.
Keep existing declarations when editing unrelated content nearby.

| Type token (`--type-`) | Size in pixels |
| --- | --- |
| caption, label, small, body | 10, 11, 12, 13 |
| control, heading, title, display | 14, 16, 20, 24 |

`--space-1` through `--space-10` give 2, 4, 6, 8, 10, 12, 16, 20, 24 and
32 pixels. Pick colours by purpose so they follow the theme. For example:

```css
.summary {
    font-size: var(--type-body);
    color: var(--foreground);
    gap: var(--space-4);
}
```

The check reads CSS, Svelte style blocks, inline styles and arbitrary utility
values. Review suggested tokens before using them: a length can differ by one
pixel. When no token fits, use an existing shared style or propose a token.
For a deliberate exception, explain the exact property and value immediately
before the declaration:

```css
.grid {
    /* ui-literal: gap: 3px; reason: align with the chart grid */
    gap: 3px;
}
```

For inline styles use an HTML comment before the element. Each comment covers
one declaration. Remove it when the value changes. CI lists new exceptions and
reports their count alongside the total.
