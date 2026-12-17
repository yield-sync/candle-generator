-- Test data for the ignored database tests. Load into a fresh yield_sync_v1 set up by service-asset, service-security
-- and service-candle.
SET time_zone = '+00:00';


-- Securities the way service-asset and service-security create them (unpadded CIK, SEC dash-format tickers)
INSERT INTO asset (id, security_cik, industry, sector, name, type) VALUES (1, '320193', 'Other', 'Other', 'Apple Inc.', 'security');
INSERT INTO security (asset_id, cik) VALUES (1, '320193');
INSERT INTO security_exchange_ticker (security_cik, exchange, ticker) VALUES ('320193', 'Nasdaq', 'AAPL');

INSERT INTO asset (id, security_cik, industry, sector, name, type) VALUES (2, '1067983', 'Other', 'Other', 'Berkshire Hathaway', 'security');
INSERT INTO security (asset_id, cik) VALUES (2, '1067983');
INSERT INTO security_exchange_ticker (security_cik, exchange, ticker) VALUES ('1067983', 'NYSE', 'BRK-A'), ('1067983', 'NYSE', 'BRK-B');

-- Security with no ticker: never gets candles
INSERT INTO asset (id, security_cik, industry, sector, name, type) VALUES (3, '999', 'Other', 'Other', 'Tickerless Corp', 'security');
INSERT INTO security (asset_id, cik) VALUES (3, '999');

-- 1m candles for AAPL
INSERT INTO asset_candle (asset_id, timeframe, open, close, high, low, volume, start, end, unix_ms_start, unix_ms_end) VALUES
(1, 1, 200.1, 201.2, 201.5, 199.9, 1000, FROM_UNIXTIME(1764000000), FROM_UNIXTIME(1764000060), 1764000000000, 1764000060000),
(1, 1, 201.2, 202.0, 202.4, 201.0, 1500, FROM_UNIXTIME(1764000060), FROM_UNIXTIME(1764000120), 1764000060000, 1764000120000),
(1, 1, 202.0, 200.5, 202.1, 200.2, 900,  FROM_UNIXTIME(1764000120), FROM_UNIXTIME(1764000180), 1764000120000, 1764000180000);
