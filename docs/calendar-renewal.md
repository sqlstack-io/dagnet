# Renew a serving calendar from a host

A host publishes `calendar_renewals` keyed by schedule name alongside `schedules`, or
passes the pair to `publish_calendars` when it installs the default snapshot. Omit the
entry for cron or a finite list. `evaluated_through` is the exclusive end of the initial
UTC evaluation, even when there are no dates. `horizon_seconds` specifies how far to
extend from the later of that end and the database time.

Use the location credential and release header for both POSTs under
`/api/v1/locations/{location_id}/targets/{target}/snapshots/calendars`:

1. Send the session UUID as JSON to `/poll` regularly, even when idle. This advertises
   support. A null response means no work. Otherwise keep `request` intact. Use the
   returned `source` for uploads. For a plain checkout, prove the manifest digest and
   environment hash match before executing code. Never substitute the latest files.
2. Evaluate only `request.callback` for `[start, end)`. Calls can repeat after a
   disconnect. Send `CalendarReply` to `/complete`, with the original request and a
   `completed` answer containing `times`, `evaluated_through` equal to `end`, and a
   future `refresh_at` before `end`. An empty array still advances coverage. Report
   `source_unavailable`, `callback_failed` or `unsupported` without exception text.

The server returns the stored outcome (`renewed`, `failed`, `expired` or `superseded`)
on redelivery. Only the scheduler creates another attempt. Neither endpoint publishes
a snapshot. The standalone Python project API does not define calendar callbacks.
