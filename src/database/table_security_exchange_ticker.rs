use sqlx::{ FromRow, MySqlPool };


#[derive(Debug, FromRow)]
pub struct TickerAsset
{
	pub ticker: String,
	pub asset_id: i32,
}


/**
* Every (ticker, asset_id) pair for securities in the dataset. These rows are written by the
* database-security-synchronizer; this service only reads them to decide which candles to store.
*/
pub async fn ticker_asset_ids(db: &MySqlPool) -> Result<Vec<TickerAsset>, sqlx::Error>
{
	sqlx::query_as::<_, TickerAsset>(
		r#"
			SELECT sxt.ticker, s.asset_id
			FROM security_exchange_ticker sxt
			JOIN security s ON s.cik = sxt.security_cik
			ORDER BY sxt.ticker, sxt.exchange
		"#
	).fetch_all(
		db
	).await
}
