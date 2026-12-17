use sqlx::MySqlPool;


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

/**
* Views, dropped and created again on every start so edits here always reach the database.
*/
pub static RECREATED: &[&str] = &[
	/*
	* v_candle_1m
	*/
	"DROP VIEW IF EXISTS v_candle_1m;",
	"CREATE VIEW v_candle_1m AS SELECT * FROM asset_candle WHERE timeframe = 1;",

	/*
	* v_candle_3m
	*/
	"DROP VIEW IF EXISTS v_candle_3m;",
	"CREATE VIEW v_candle_3m AS SELECT * FROM asset_candle WHERE timeframe = 3;",

	/*
	* v_candle_5m
	*/
	"DROP VIEW IF EXISTS v_candle_5m;",
	"CREATE VIEW v_candle_5m AS SELECT * FROM asset_candle WHERE timeframe = 5;",

	/*
	* v_candle_15m
	*/
	"DROP VIEW IF EXISTS v_candle_15m;",
	"CREATE VIEW v_candle_15m AS SELECT * FROM asset_candle WHERE timeframe = 15;",

	/*
	* v_candle_60m
	*/
	"DROP VIEW IF EXISTS v_candle_60m;",
	"CREATE VIEW v_candle_60m AS SELECT * FROM asset_candle WHERE timeframe = 60;",

	/*
	* v_candle_1440m
	*/
	"DROP VIEW IF EXISTS v_candle_1440m;",
	"CREATE VIEW v_candle_1440m AS SELECT * FROM asset_candle WHERE timeframe = 1440;",
];

/// Tables other services own that this service reads or points at
const REQUIRED_TABLES: [&str; 2] = ["asset", "security_exchange_ticker"];

/**
* Creates this service's tables (migrations run once each), then recreates its views.
*/
pub async fn prepare(db: &MySqlPool) -> Result<(), Box<dyn std::error::Error>>
{
	let found: Vec<(String,)> = sqlx::query_as(
		"SELECT table_name FROM information_schema.tables WHERE table_schema = DATABASE()"
	).fetch_all(
		db
	).await?;

	let missing: Vec<&str> = REQUIRED_TABLES.iter().copied().filter(
		|required| !found.iter().any(|(table,)| table == required)
	).collect();

	if !missing.is_empty()
	{
		return Err(
			format!("Missing tables {:?}. Start service-asset and service-security first.", missing).into()
		);
	}

	sqlx::query(
		r#"
			CREATE TABLE IF NOT EXISTS service_candle_schema_migration (
				name VARCHAR(255) NOT NULL PRIMARY KEY,
				applied_at DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP
			)
		"#
	).execute(
		db
	).await?;

	let applied: Vec<(String,)> = sqlx::query_as("SELECT name FROM service_candle_schema_migration").fetch_all(
		db
	).await?;

	for (name, statements) in MIGRATIONS
	{
		if applied.iter().any(|(applied_name,)| applied_name == name)
		{
			continue;
		}

		for statement in statements.iter()
		{
			sqlx::raw_sql(statement).execute(db).await.map_err(|e| format!("Migration {} failed: {}", name, e))?;
		}

		sqlx::query("INSERT INTO service_candle_schema_migration (name) VALUES (?)").bind(name).execute(db).await?;
	}

	for statement in RECREATED
	{
		sqlx::raw_sql(statement).execute(db).await?;
	}

	Ok(())
}
