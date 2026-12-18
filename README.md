# service-candle

Stores candlesticks for Yield Sync. It reads the Massive minute-bar websocket, keeps bars only for stocks already in
the `yield_sync_v1` database, and builds 3m, 5m, 15m, 60m and daily candles from them.

## Who owns which tables

Every Yield Sync service shares one MySQL 8 database (`yield_sync_v1`). Each service creates and changes only its own
tables, listed here. It can read the others, but never changes them.

| Service | Owns |
|---|---|
| server | `user`, `user_recovery`, `user_verification` |
| service-asset | `asset`, `sector`, `industry` |
| service-security | `security`, `security_profile`, `security_exchange_ticker`, `security_estimated_earnings_and_revenue`, `filing`, the `filing_*` tables, `sec_filing_info`, `sec_submission_file_hash`, and the `v_asset_security`, `v_security_*` and `v_stock` views |
| service-cryptocurrency | `cryptocurrency`, `cryptocurrency_platform`, `query_cryptocurrency`, the `v_asset_cryptocurrency` view and the `create_cryptocurrency` procedure |
| service-portfolio | `portfolio`, `portfolio_allocation_sector`, `position`, its triggers and the `v_position_detail` view |
| service-candle | `asset_candle` and the `v_candle_*` views |

The code that actually creates each service's tables is its migrations file.

- **This service** owns `asset_candle` and the `v_candle_*` views. It creates them on start (migrations in
  `src/database_schema/migration.rs`, recorded in `service_candle_schema_migration`).
- **service-asset** owns `asset`. Every 10 minutes this service asks it for every security's CIK and asset id
  (`GET /asset/security`) to know which asset a ticker's candles belong to.
- **service-security** adds securities and their tickers. This service reads `security_exchange_ticker` (ticker ->
  CIK) and never creates securities.
- **server** (the API) reads `asset_candle` and serves it at `GET /api/stock/:cik/candles`.

**Deploy order:** service-asset, then service-security, then this. It exits with an error on start if `asset` or
`security_exchange_ticker` is missing.

## How it works

Three tasks run side by side:

| Task | What it does |
|---|---|
| Websocket | Subscribes to `AM.*` (every stock's minute bar). Each bar's ticker is looked up in a ticker → asset map built from `security_exchange_ticker` (ticker → CIK) and service-asset (CIK → asset id); bars with no match, or on `BLACK_LISTED_SYMBOLS`, are dropped. The rest are upserted as 1m candles. The map reloads every 10 minutes, so stocks service-security adds start getting candles without a restart. Reconnects with exponential backoff (2 s up to 5 min). |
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
docker build -t yield-sync-service-candle .
docker run --env-file .env yield-sync-service-candle
```

It has no HTTP port. On Railway, deploy it as its own service with one replica and no public domain.

## Tests

```shell
cargo test                                   # unit tests
```

Database tests need a fresh `yield_sync_v1` that service-asset, service-security and this service have each set up
(start each once), loaded with the test data:

```shell
mysql yield_sync_v1 < tests/seed.sql
TEST_DATABASE_URL=mysql://root:password@127.0.0.1:3306/yield_sync_v1 cargo test -- --ignored --test-threads=1
```

They modify data, so reload `seed.sql` before each run.
