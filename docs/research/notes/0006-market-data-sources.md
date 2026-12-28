# 0006. Market data sources beyond spot exchanges

| | |
|---|---|
| Author | @nadillananda (with Claude) |
| Date | 2026-12-27 |
| Sources | Public API docs and terms pages, read with plain HTTP requests; sample API calls from the maintainer's network |
| Status | Reviewed |

## Question

PRD 0.4 adds market cap, global market numbers, the Fear & Greed Index and
futures data. Which free sources can we use, what do their terms ask, and
which of them answer from the maintainer's network?

## What we checked

### Reachability (2026-12-27)

| Host | Result |
|---|---|
| `data-api.binance.vision` | Works (already our spot default) |
| `api.coingecko.com` | Works without a key |
| `api.alternative.me` | Works |
| `api.hyperliquid.xyz` | Works |
| `api.llama.fi` | Works (not used yet) |
| `api.binance.com`, `stream.binance.com`, `fapi.binance.com`, `fstream.binance.com`, `dapi.binance.com`, `eapi.binance.com` | DNS-blocked by the local network |
| `www.deribit.com` | DNS-blocked |
| OKX, Bybit, Kraken, Coinbase | DNS-blocked (known since 2026-12-23) |

We did not try to get around any block.

Update 2026-12-28: `fapi.binance.com`, `fstream.binance.com`, OKX and Bybit
resolve normally again from the maintainer's network (the change was on the
network side). The futures sources were checked live from then on.

### Terms and limits

| Source | What we found | Confidence |
|---|---|---|
| CoinGecko | The docs list three ways in: keyless (rate limited per IP, shared with everyone on that IP), a free demo key (100 calls a minute, sent in the `x-cg-demo-api-key` header) and paid plans. `/coins/markets` takes up to 250 coins per page and returns market cap, rank, supply and price change over 1h to 1y. `/global` returns total market cap and dominance. The API terms page on www.coingecko.com showed a "verifying you are human" check to plain HTTP requests, twice, so we did not read it and did not try to get past the check. Their usual practice for free use is a visible credit, so we show one. | Medium: docs read, terms page not read |
| alternative.me | The API page says the data may be used in any way, commercial projects included, that the API may change or stop at any time, and that a link or a "data from alternative.me" note is appreciated but not required. Limit: 60 requests a minute; the index updates once a day. | Confirmed |
| Hyperliquid | The docs describe a public info API for outside developers, with SDKs and CCXT support. Limits: 1,200 weight a minute per IP; `metaAndAssetCtxs` and `predictedFundings` cost 20 each. The terms page at app.hyperliquid.xyz only renders with JavaScript, so a plain request returned no text. | Medium: docs read, terms page not readable without a browser |
| Binance futures, OKX, Bybit | Public market data endpoints, the same kind we already use for spot. Not readable or callable from this network except OKX docs; adapters follow their published API docs. | Medium |

### Sample answers

- `alternative.me/fng/?limit=2` returned today's value (16, "Extreme Fear")
  and yesterday's (15).
- CoinGecko `/coins/markets` returned BTC with market cap, rank 1 and
  supply; `/global` returned total market cap by currency.
- Hyperliquid `metaAndAssetCtxs` returned each perpetual's funding, open
  interest, mark price and 24h volume. `predictedFundings` returned
  predicted funding for Binance, Bybit and Hyperliquid per coin, with each
  venue's funding interval.

## Requirements for Screeners

- R1. Market cap and rank from CoinGecko `/coins/markets`, top 1,000 coins,
  every 10 minutes. Global numbers from `/global` on the same schedule.
  Optional demo key. A visible "Data from CoinGecko" credit. (PRD 0.4 C1,
  C3)
- R2. Fear & Greed from alternative.me once an hour, with a credit next to
  the number. (C3)
- R3. Futures data from Hyperliquid by default, since it is the one futures
  source that answers here; `predictedFundings` also gives Binance and Bybit
  funding. Binance, OKX and Bybit adapters follow their docs and show "not
  reachable" when blocked. (C9)
- R4. Every outside source is optional and the app keeps working without it.
- R5. Before a public deployment, the operator should read CoinGecko's API
  terms in a browser, since we could not.

## Links

- PRD 0.4 sections C and 8
- ADR 0018, ADR 0019
- Note 0001 (terms check)
