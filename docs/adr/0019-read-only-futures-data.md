# 0019. Read-only futures market data

Status: Accepted, 2026-12-27. Changes a non-goal of the main PRD.

## Context

The main PRD listed futures as a non-goal ("crypto spot only for now").
On 2026-12-27 the owner asked for the features CoinGlass-style sites have,
and most of those are about perpetual futures: funding rates, open
interest, liquidations and long/short ratios.

When this was written, only Hyperliquid answered from the maintainer's
network. Binance futures, OKX, Bybit and Deribit were DNS-blocked (note
0006), and GitHub's US runners cannot reach Binance futures or Bybit
either. Update 2026-12-28: the block on Binance futures, OKX and Bybit
lifted on the network side, and all four sources were then checked live
(see below).

## Decision

- **Read-only market data.** Funding rates, open interest, liquidations and
  long/short ratios for USD-margined perpetuals. Still no orders, no
  exchange API keys, nothing that touches funds.
- **Sources:** Hyperliquid, Binance USDⓈ-M, OKX and Bybit, through their
  public endpoints. Snapshots are polled every minute (long/short every 5
  minutes); liquidations come from each exchange's public stream.
  `FUTURES_EXCHANGES` picks the sources and defaults to all four.
- **Unreachable is a state, not an error.** An exchange that fails backs off
  up to 15 minutes and shows as "not reachable" on the Futures page.
- **Not checked live is labeled.** Adapters are built from published docs
  and tested against saved examples. Anything not yet seen working against
  the real exchange is marked "not checked live" on the page. As of
  2026-12-28 that is only the Binance and Bybit liquidation streams, which
  connected but saw no liquidations in a quiet market. The
  `live-exchanges` workflow runs `futures_check` against all four; Binance
  and Bybit report "not reachable" there because they refuse US runners.
- **Separate from the spot engine.** Futures data lives in its own module
  and service. It joins screener rows by base asset, the same way market
  cap does (0018).
- **Storage.** Open interest samples (every 5 minutes, per exchange and
  coin) go into a TimescaleDB table kept 30 days, so changes over 1h, 4h
  and 24h survive a restart and the page can draw a coin's history.
  Funding is not stored; it is read fresh every minute.

## Consequences

- More upstream connections and a little more memory.
- Coins are matched across venues by base symbol. Hyperliquid's "kPEPE"
  style names (1,000 units) are mapped back to the base coin.
- The main PRD's non-goal now reads: stocks and forex; futures only as
  read-only market data.
