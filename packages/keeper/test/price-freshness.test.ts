import assert from "node:assert/strict";
import test from "node:test";

import { isProviderPriceStale, DEFAULT_MAX_PRICE_AGE_MS } from "../src/keeper.ts";

const now = 1_000_000_000;

test("price-freshness: a fresh reading within maxAge is not stale", () => {
  assert.equal(
    isProviderPriceStale({ source: "dexscreener", timestampMs: now - 5_000 }, 30_000, now),
    false,
  );
});

test("price-freshness: the provider's `:last-known` hold-over is ALWAYS stale (R20-4)", () => {
  // Even with a fresh-looking timestamp, a `:last-known` source is a hold-over the
  // provider serves when its upstreams are down — it must never be republished on-chain.
  assert.equal(
    isProviderPriceStale({ source: "jupiter:last-known", timestampMs: now }, 30_000, now),
    true,
  );
});

test("price-freshness: a reading older than maxAge is stale", () => {
  assert.equal(
    isProviderPriceStale({ source: "dexscreener", timestampMs: now - 45_000 }, 30_000, now),
    true,
  );
});

test("price-freshness: DEFAULT_MAX_PRICE_AGE_MS is a sane positive default", () => {
  assert.ok(DEFAULT_MAX_PRICE_AGE_MS > 0 && DEFAULT_MAX_PRICE_AGE_MS <= 60_000);
});
