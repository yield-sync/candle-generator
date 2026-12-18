static M0001_INITIAL_TABLES: &[&str] = &[
	r#"
		CREATE TABLE IF NOT EXISTS asset_candle (
			asset_id INT NOT NULL,
			FOREIGN KEY (asset_id) REFERENCES asset(id) ON DELETE CASCADE,

			timeframe SMALLINT NOT NULL, -- minutes: 1, 3, 5, 15, 60, 1440

			open DECIMAL(20,8) NOT NULL,
			close DECIMAL(20,8) NOT NULL,
			high DECIMAL(20,8) NOT NULL,
			low DECIMAL(20,8) NOT NULL,
			volume BIGINT NOT NULL,
			start DATETIME NOT NULL,
			end DATETIME NOT NULL,
			unix_ms_start BIGINT NOT NULL,
			unix_ms_end BIGINT NOT NULL,

			-- Constraints
			UNIQUE KEY unique_asset_candle (asset_id, timeframe, unix_ms_start),
			INDEX idx_symbol_timeframe_time (asset_id, timeframe, unix_ms_start)
		);
	"#,
];

/**
* Numbered migrations for the tables this service owns. Each runs once and is recorded in
* service_candle_schema_migration. Never edit one that has been deployed; add a new one instead.
*/
pub static MIGRATIONS: &[(&str, &[&str])] = &[
	("0001_initial_tables", M0001_INITIAL_TABLES),
];
