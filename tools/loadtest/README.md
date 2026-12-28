# Load test

Opens many WebSocket clients with the default screen, keeps them for a
while, and reports message rate, bytes, delay and the server's CPU and
memory (read from `/metrics`). No dependencies; Node 22 or later.

```sh
ulimit -n 12000                          # open files for this shell
MAX_WS_PER_IP=6000 docker compose up -d server
node tools/loadtest/loadtest.mjs --clients 1000 --seconds 120
node tools/loadtest/loadtest.mjs --clients 5000 --seconds 120 --ramp 250
```

Options: `--url` (default `ws://localhost:8080/ws`), `--metrics` (default
`http://127.0.0.1:9100/metrics`), `--clients`, `--seconds`, `--ramp`
(connections opened per second) and `--sampled` (clients whose messages
are decoded to measure delay; the rest only count bytes).

Results are in [docs/perf.md](../../docs/perf.md).
