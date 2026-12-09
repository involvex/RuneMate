/**
 * Cloudflare Worker that stores passphrase-sealed event envelopes.
 * Same contract as runemate-sync-host:
 *   POST /v1/events  { items: Envelope[] }
 *   GET  /v1/events?after=<cursor>
 * Authorization: Bearer <SYNC_BEARER>
 *
 * Do not deploy from agents. Documented for the user to run with wrangler.
 */

const STORE_KEY = "runemate-hub-v1";

export default {
  async fetch(request, env) {
    const url = new URL(request.url);
    if (!url.pathname.startsWith("/v1/events")) {
      return json({ error: "not found" }, 404);
    }
    const expected = env.SYNC_BEARER || "";
    if (expected) {
      const got = request.headers.get("Authorization") || "";
      if (got !== `Bearer ${expected}`) {
        return json({ error: "unauthorized" }, 401);
      }
    }
    const hub = (await env.RUNEMATE_HUB?.get(STORE_KEY, { type: "json" })) || {
      next: 0,
      items: [],
    };
    if (request.method === "POST") {
      const body = await request.json();
      const items = Array.isArray(body.items) ? body.items : [];
      for (const item of items) {
        if (!item || !item.id) continue;
        if (hub.items.some((row) => row[1].id === item.id)) continue;
        hub.next += 1;
        hub.items.push([hub.next, item]);
      }
      if (env.RUNEMATE_HUB) {
        await env.RUNEMATE_HUB.put(STORE_KEY, JSON.stringify(hub));
      }
      return json({ cursor: hub.next });
    }
    if (request.method === "GET") {
      const after = Number(url.searchParams.get("after") || "0");
      const items = hub.items
        .filter(([seq]) => seq > after)
        .map(([, item]) => item);
      return json({ cursor: hub.next, items });
    }
    return json({ error: "method not allowed" }, 405);
  },
};

function json(body, status = 200) {
  return new Response(JSON.stringify(body), {
    status,
    headers: { "content-type": "application/json" },
  });
}
