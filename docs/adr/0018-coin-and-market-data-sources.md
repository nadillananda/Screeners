# 0018. Coin and market-wide data from CoinGecko and alternative.me

Status: Accepted, 2026-12-27.

## Context

PRD 0.4 adds market cap, rank, total market cap, BTC and ETH dominance and
the Crypto Fear & Greed Index. Exchanges do not publish any of these. The
main PRD already named CoinGecko's free tier for market cap (section 7.1)
but left open whether it is enough (open question 3).

## Decision

- **CoinGecko for coins and global numbers.** The server calls
  `/coins/markets` for the top 1,000 coins (four pages of 250) and
  `/global` every 10 minutes. Five calls per 10 minutes is far below even
  the keyless limit. `COINGECKO_API_KEY` adds a free demo key; without it
  the server calls keyless.
- **Matching coins to pairs.** By base symbol. When several coins share a
  symbol, the one with the biggest market cap wins. A short override list
  in `screeners-core` fixes known clashes. Coins outside the top 1,000 get
  no market cap rather than a guess.
- **alternative.me for Fear & Greed,** once an hour, today's value and
  yesterday's.
- **Optional and isolated.** Both run in their own task. Failures back off
  and keep the last good values. `COINGECKO=off` or `FEAR_GREED=off` turns
  a source off, and the columns and strip items for it disappear.
- **Credits** next to the numbers: "Data from CoinGecko" and "Fear & Greed
  from alternative.me", each a link.

## Consequences

- Market cap is per coin, not per pair. Every pair of a coin shows the same
  value.
- Symbol matching can be wrong for small coins; the override list is the
  fix and is easy to extend.
- We could not read CoinGecko's terms page (note 0006), so operators of
  public instances should read it themselves.
- Answers open question 3 of the main PRD: the free tier is enough.
