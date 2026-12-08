use rust_decimal::Decimal;
use sqlx::{ MySql, MySqlPool, QueryBuilder };


/// Supported candle timeframes, in minutes
pub const TIMEFRAMES: [u16; 6] = [1, 3, 5, 15, 60, 1440];

/// Asset ids per set-based statement; keeps IN lists and the rows each statement touches bounded
const ASSET_CHUNK: usize = 500;


#[derive(Debug, Clone)]
pub struct NewCandle
{
	pub asset_id: i32,
	pub open: Decimal,
	pub close: Decimal,
	pub high: Decimal,
	pub low: Decimal,
	pub volume: i64,
	pub unix_ms_start: i64,
	pub unix_ms_end: i64,
}


fn push_in_list(builder: &mut QueryBuilder<MySql>, ids: &[i32])
{
	builder.push("(");

	let mut separated = builder.separated(", ");

	for id in ids
	{
		separated.push_bind(*id);
	}

	separated.push_unseparated(")");
}


/**
* Upsert many candles in one statement (re-delivered candles overwrite instead of failing)
*/
pub async fn insert_batch(db: &MySqlPool, timeframe: u16, candles: &[NewCandle]) -> Result<u64, sqlx::Error>
{
	if candles.is_empty()
	{
		return Ok(0);
	}

	let mut affected: u64 = 0;

	// 11 placeholders per row; 1000 rows stays far below MySQL's 65,535 placeholder limit
	for chunk in candles.chunks(1000)
	{
		let mut builder: QueryBuilder<MySql> = QueryBuilder::new(
			r#"
				INSERT INTO asset_candle (
					asset_id,
					timeframe,
					open,
					close,
					high,
					low,
					volume,
					start,
					end,
					unix_ms_start,
					unix_ms_end
				)
			"#,
		);

		builder.push_values(
			chunk,
			|mut row, candle|
			{
				row.push_bind(
					candle.asset_id
				).push_bind(
					timeframe
				).push_bind(
					candle.open
				).push_bind(
					candle.close
				).push_bind(
					candle.high
				).push_bind(
					candle.low
				).push_bind(
					candle.volume
				).push(
					"FROM_UNIXTIME("
				).push_bind_unseparated(
					candle.unix_ms_start / 1000
				).push_unseparated(
					")"
				).push(
					"FROM_UNIXTIME("
				).push_bind_unseparated(
					candle.unix_ms_end / 1000
				).push_unseparated(
					")"
				).push_bind(
					candle.unix_ms_start
				).push_bind(
					candle.unix_ms_end
				);
			},
		);

		builder.push(
			r#"
				ON DUPLICATE KEY UPDATE
					open = VALUES(open),
					close = VALUES(close),
					high = VALUES(high),
					low = VALUES(low),
					volume = VALUES(volume),
					end = VALUES(end),
					unix_ms_end = VALUES(unix_ms_end)
			"#,
		);

		affected += builder.build().execute(db).await?.rows_affected();
	}

	Ok(affected)
}

/**
* Asset ids that have candles in a timeframe (loose index scan on the (asset_id, timeframe, ...) key)
*/
pub async fn distinct_asset_ids(db: &MySqlPool, timeframe: u16) -> Result<Vec<i32>, sqlx::Error>
{
	let rows: Vec<(i32,)> = sqlx::query_as("SELECT DISTINCT asset_id FROM asset_candle WHERE timeframe = ?").bind(
		timeframe
	).fetch_all(
		db
	).await?;

	Ok(rows.into_iter().map(|r| r.0).collect())
}

/**
* Build `target` candles for the window [start_ms, end_ms] from `source` candles, set-based, for the given assets.
*
* @dev A source candle belongs to the window when unix_ms_start >= start and unix_ms_end <= end. Minute candles end at
* exactly the window end (Massive "e" = s + 60000), so "<=" is required to include the last one.
* @returns rows affected
*/
pub async fn aggregate(
	db: &MySqlPool,
	asset_ids: &[i32],
	source: u16,
	target: u16,
	start_ms: i64,
	end_ms: i64,
) -> Result<u64, sqlx::Error>
{
	let mut affected: u64 = 0;

	for chunk in asset_ids.chunks(ASSET_CHUNK)
	{
		let mut builder: QueryBuilder<MySql> = QueryBuilder::new(
			r#"
				INSERT INTO asset_candle (
					asset_id,
					timeframe,
					open,
					close,
					high,
					low,
					volume,
					start,
					end,
					unix_ms_start,
					unix_ms_end
				) SELECT w.asset_id,
			"#,
		);

		builder.push_bind(target);
		builder.push(", w.open, w.close, w.high, w.low, w.volume, FROM_UNIXTIME(");
		builder.push_bind(start_ms / 1000);
		builder.push("), FROM_UNIXTIME(");
		builder.push_bind(end_ms / 1000);
		builder.push("), ");
		builder.push_bind(start_ms);
		builder.push(", ");
		builder.push_bind(end_ms);
		builder.push(
			r#"
				FROM (
					SELECT DISTINCT
						asset_id,
						FIRST_VALUE(open) OVER (PARTITION BY asset_id ORDER BY unix_ms_start ASC) AS open,
						FIRST_VALUE(close) OVER (PARTITION BY asset_id ORDER BY unix_ms_start DESC) AS close,
						MAX(high) OVER (PARTITION BY asset_id) AS high,
						MIN(low) OVER (PARTITION BY asset_id) AS low,
						SUM(volume) OVER (PARTITION BY asset_id) AS volume
					FROM asset_candle
					WHERE timeframe =
			"#
		);
		builder.push_bind(source);
		builder.push(" AND unix_ms_start >= ");
		builder.push_bind(start_ms);
		builder.push(" AND unix_ms_end <= ");
		builder.push_bind(end_ms);
		builder.push(" AND asset_id IN ");
		push_in_list(&mut builder, chunk);
		builder.push(
			") w ON DUPLICATE KEY UPDATE open = VALUES(open), close = VALUES(close), high = VALUES(high), \
			low = VALUES(low), volume = VALUES(volume)"
		);

		affected += builder.build().execute(db).await?.rows_affected();
	}

	Ok(affected)
}

/**
* Keep only the newest `keep` candles per asset in a timeframe
* @returns rows deleted
*/
pub async fn prune(db: &MySqlPool, asset_ids: &[i32], timeframe: u16, keep: u32) -> Result<u64, sqlx::Error>
{
	let mut deleted: u64 = 0;

	for chunk in asset_ids.chunks(ASSET_CHUNK)
	{
		let mut builder: QueryBuilder<MySql> = QueryBuilder::new(
			r#"
				DELETE ac FROM asset_candle ac
				JOIN (
					SELECT asset_id, unix_ms_start AS cutoff
					FROM (
						SELECT
							asset_id,
							unix_ms_start,
							ROW_NUMBER() OVER (PARTITION BY asset_id ORDER BY unix_ms_start DESC) AS rn
						FROM asset_candle
						WHERE timeframe =
			"#
		);

		builder.push_bind(timeframe);
		builder.push(" AND asset_id IN ");
		push_in_list(&mut builder, chunk);
		builder.push(") ranked WHERE rn = ");
		builder.push_bind(keep);
		builder.push(") c ON ac.asset_id = c.asset_id AND ac.timeframe = ");
		builder.push_bind(timeframe);
		builder.push(" AND ac.unix_ms_start < c.cutoff");

		deleted += builder.build().execute(db).await?.rows_affected();
	}

	Ok(deleted)
}


/**
* A stored candle, read back by the database tests. The API server owns reading candles for clients.
*/
#[cfg(test)]
#[derive(Debug, sqlx::FromRow)]
pub struct Candle
{
	pub open: Decimal,
	pub close: Decimal,
	pub high: Decimal,
	pub low: Decimal,
	pub volume: i64,
	pub unix_ms_start: i64,
	pub unix_ms_end: i64,
}


/**
* Most recent `limit` candles, oldest first
*/
#[cfg(test)]
pub async fn select_recent(
	db: &MySqlPool,
	asset_id: i32,
	timeframe: u16,
	limit: u32,
) -> Result<Vec<Candle>, sqlx::Error>
{
	sqlx::query_as::<_, Candle>(
		r#"
			SELECT * FROM (
				SELECT open, close, high, low, volume, unix_ms_start, unix_ms_end
				FROM asset_candle
				WHERE asset_id = ? AND timeframe = ?
				ORDER BY unix_ms_start DESC
				LIMIT ?
			) recent
			ORDER BY unix_ms_start ASC
		"#
	).bind(
		asset_id
	).bind(
		timeframe
	).bind(
		limit
	).fetch_all(
		db
	).await
}
