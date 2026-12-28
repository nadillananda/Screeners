import { formatPct, formatPrice, formatUsd, formatVolume } from '../../lib/format'
import { navigate } from '../../lib/router'
import styles from './MarketStrip.module.css'
import { useScreenerStore } from './store'

/** A plain word for the average RSI across the market. */
function mood(rsi: number): string {
  if (rsi < 35) return 'Weak'
  if (rsi < 45) return 'Soft'
  if (rsi <= 55) return 'Neutral'
  if (rsi <= 65) return 'Firm'
  return 'Strong'
}

export function MarketStrip() {
  const s = useScreenerStore((st) => st.summary)
  const paused = useScreenerStore((st) => st.loaded && !st.fresh)
  if (!s) return <div className={styles.strip} aria-hidden="true" />
  const moving = s.gainers + s.losers
  const upShare = moving > 0 ? (s.gainers / moving) * 100 : 50

  return (
    <section className={styles.strip} aria-label="Market summary" data-paused={paused}>
      <div className={styles.item} title="Pairs up versus down over 24 hours">
        <span className={styles.label}>Breadth</span>
        <span className={styles.breadth}>
          <span className={styles.up}>▲ {s.gainers}</span>
          <span className={styles.bar} aria-hidden="true">
            <span style={{ width: `${upShare}%` }} />
          </span>
          <span className={styles.down}>▼ {s.losers}</span>
        </span>
      </div>
      <div className={styles.item} title="24h volume over pairs priced in USD stablecoins">
        <span className={styles.label}>24h volume</span>
        <b>${formatVolume(s.usd_volume_24h)}</b>
      </div>
      {s.global && (
        <div
          className={styles.item}
          title="Every coin's market cap added up, and its change over 24 hours (CoinGecko)"
        >
          <span className={styles.label}>Market cap</span>
          <b>{formatUsd(s.global.total_market_cap)}</b>
          <span className={s.global.market_cap_change_24h_pct >= 0 ? styles.up : styles.down}>
            {formatPct(s.global.market_cap_change_24h_pct)}
          </span>
        </div>
      )}
      {s.global && (
        <div
          className={styles.item}
          title={`Bitcoin's share of the total market cap. Ether's is ${s.global.eth_dominance.toFixed(1)}% (CoinGecko)`}
        >
          <span className={styles.label}>BTC dominance</span>
          <b>{s.global.btc_dominance.toFixed(1)}%</b>
        </div>
      )}
      {s.fear_greed && (
        <a
          className={styles.item}
          href="https://alternative.me/crypto/fear-and-greed-index/"
          target="_blank"
          rel="noreferrer"
          title={`Crypto Fear & Greed Index from alternative.me, 0 is extreme fear and 100 extreme greed${s.fear_greed.yesterday != null ? `. Yesterday: ${s.fear_greed.yesterday}` : ''}`}
        >
          <span className={styles.label}>Fear &amp; Greed</span>
          <b>{s.fear_greed.value}</b>
          <span className={styles.muted}>{s.fear_greed.label}</span>
        </a>
      )}
      {s.avg_rsi != null && (
        <div
          className={styles.item}
          title="Average RSI 14 over tracked pairs. Around 50 is neutral"
        >
          <span className={styles.label}>Momentum</span>
          <span className={styles.gauge} aria-hidden="true">
            <span style={{ left: `${Math.min(100, Math.max(0, s.avg_rsi))}%` }} />
          </span>
          <b>
            {mood(s.avg_rsi)} <span className={styles.muted}>({s.avg_rsi.toFixed(0)})</span>
          </b>
        </div>
      )}
      <div className={styles.leaders}>
        {s.leaders.map((q) => (
          <button
            key={q.id}
            type="button"
            className={styles.leader}
            onClick={() => navigate({ chart: q.id })}
            title={`Open the ${q.base} chart`}
          >
            <b>{q.base}</b>
            <span>{formatPrice(q.price)}</span>
            <span className={q.change_24h_pct >= 0 ? styles.up : styles.down}>
              {formatPct(q.change_24h_pct)}
            </span>
          </button>
        ))}
      </div>
    </section>
  )
}
