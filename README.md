# Yield Sync Candle Generator

Stores candlesticks for Yield Sync. It reads the Massive minute-bar websocket, keeps bars only for stocks already in
the `yield_sync_v1` database, and builds 3m, 5m, 15m, 60m and daily candles from them.

- **database-initializer** builds the schema.
- **database-security-synchronizer** adds securities and their tickers. This service never creates them.
- **This service** writes `asset_candle`. It reads `security` and `security_exchange_ticker` to decide what to keep.
- **server** (the API) reads `asset_candle` and serves it at `GET /api/stock/:cik/candles`.

## How it works

Three tasks run side by side:

| Task | What it does |
|---|---|
| Websocket | Subscribes to `AM.*` (every stock's minute bar). Each bar's ticker is looked up in a ticker → asset map built from `security_exchange_ticker`; bars with no match, or on `BLACK_LISTED_SYMBOLS`, are dropped. The rest are upserted as 1m candles. The map reloads every 10 minutes, so stocks the synchronizer adds start getting candles without a restart. Reconnects with exponential backoff (2 s up to 5 min). |
| Rollups | 20 seconds past every minute, builds the most recently closed window of each timeframe in order: 3m and 5m from 1m, 15m from 5m, 60m from 15m, daily from 60m. One set-based query per timeframe covers every asset. The daily window is New York midnight to midnight (23 or 25 hours around DST). On the delayed feed, windows are built 15 minutes late to match. |
| Pruner | Every 30 minutes, keeps only the newest `APP__CANDLESTICKS__MAXIMUM_CANDLES_PER_INTERVAL` candles per asset per timeframe. |

If any task stops (a panic), the process exits non-zero so the platform restarts it.

**Run exactly one instance.** Two would open two websockets and build and prune the same candles twice.

## Run

```shell
cp .env.example .env    # then fill it in
cargo run --release
```

Docker:

```shell
docker build -t yield-sync-candle-generator .
docker run --env-file .env yield-sync-candle-generator
```

It has no HTTP port. On Railway, deploy it as its own service with one replica and no public domain.

## Tests

```shell
cargo test                                   # unit tests
```

Database tests need a fresh `yield_sync_v1` built by database-initializer, loaded with the test data:

```shell
mysql yield_sync_v1 < tests/seed.sql
TEST_DATABASE_URL=mysql://root:password@127.0.0.1:3306/yield_sync_v1 cargo test -- --ignored --test-threads=1
```

They modify data, so reload `seed.sql` before each run.
