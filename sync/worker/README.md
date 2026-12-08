# RuneMate sync Worker

Stores ciphertext envelopes only. Same HTTP contract as `runemate-sync-host`:

- `POST /v1/events` with `{ "items": [Envelope, ...] }`
- `GET /v1/events?after=<cursor>`
- Optional `Authorization: Bearer <SYNC_BEARER>`

## Local

```sh
npx wrangler dev
```

Point RuneMate Settings → Sync URL at the printed origin (no trailing path beyond the host; the client appends `/v1/events`).

## Bindings

Create a KV namespace named `RUNEMATE_HUB` and bind it in the dashboard or wrangler. Set secret `SYNC_BEARER` to match the app.

## Do not deploy from agents

Deploy only when you choose to. Tailscale and MyFritz users can run `cargo run -p sync-host` on a machine they already reach instead.
