mod migration;
mod view;

use sqlx::MySqlPool;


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

	for (name, statements) in migration::MIGRATIONS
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

	for statement in view::RECREATED
	{
		sqlx::raw_sql(statement).execute(db).await?;
	}

	Ok(())
}
