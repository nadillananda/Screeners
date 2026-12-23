# Disclaimer

## Independent project

Screeners is an independent open-source project. It is not affiliated with,
endorsed by, or connected to any trading platform, exchange or data vendor.
Product and company names mentioned in this repository belong to their
owners and appear only to describe facts, such as which terms we checked.

## How we research

We use [REA](https://github.com/morluto/rea) to study our own software. We
follow REA's own
[responsible-use guidance](https://github.com/morluto/rea/blob/main/DISCLAIMER.md)
and our research rules in [docs/research/README.md](docs/research/README.md):

- Read a site's terms before looking at it. If the terms do not allow a
  step, we skip it. For example, TradingView's terms forbid using its
  service to build a competing product, so we do not study it at all
  (see [research note 0001](docs/research/notes/0001-terms-check.md)).
- Look at other sites only as an ordinary visitor, and write down general
  patterns in our own words.
- Never copy proprietary code, assets, text, names, layouts or data.
- Never bypass logins, paywalls, bot protection or rate limits.
- Never commit raw captures (HAR files, script sources, screenshots of
  other products).

Pull requests that break these rules will be closed.

## Not financial advice

Screeners shows market data, indicator values and drawing tools. It does not
tell you what to buy or sell. Data can be late, wrong or missing. Use it at
your own risk.

## Market data

Market data comes from public exchange APIs. Each exchange has its own terms
and rate limits. If you run an instance, you are responsible for following
the terms of the exchanges it connects to.
