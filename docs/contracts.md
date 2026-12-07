# CONTRACTS — Kazanok sync (1.1)

## `GET /api/sync/state`

Returns `{"rev": <global max changes.id for the user>, "server_ms": <now>}`.

`rev` is the **current server revision**, not a per-client cursor. A client must never pass it as
`since` to `/api/sync/pull` — pending rows below it would be skipped. Clients persist their own
`lastRev` (the `rev` of the last page they applied) and use that.

## `GET /api/sync/pull?since=&limit=`

Returns `{"rev": <cursor>, "more": bool, "rows": [...]}`.

- `rows` — the latest change per `(entity, key)` with `id > since`, ordered by `id`, at most `limit` (1..500, default 200).
- `rev` — the **id of the last row in the page**, or `since` when the page is empty. This is the cursor to pass next; it is never the global max, so a truncated page cannot skip keys.
- `more` — `true` when any change has `id > rev`. The loop ends on `more == false` or an empty page.

## `POST /api/sync/push`

Body `{"ops": [{"op_id","entity","key","base_rev","deleted","data"}]}`, at most 50 ops, at most 256 KiB.

Each op returns `{"op_id","status","rev","data"}` where `status` is `applied` or `conflict`; on
`conflict` the server's `data` is returned and nothing is written. `op_id` is idempotent: a replay
returns the stored result. Order is `changes.id` only — never a client clock.

## Retention

`changes` keeps the 5 000 newest rows per user, `sync_ops` 7 days; both are pruned hourly.