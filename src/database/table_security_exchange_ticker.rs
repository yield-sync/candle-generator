use sqlx::{ FromRow, MySqlPool };


#[derive(Debug, FromRow)]
pub struct TickerCik
{
	pub ticker: String,
	pub security_cik: String,
}


/**
* Every (ticker, CIK) pair. service-security writes these rows; this service only reads them, then asks service-asset
* for each CIK's asset id.
*/
pub async fn ticker_ciks(db: &MySqlPool) -> Result<Vec<TickerCik>, sqlx::Error>
{
	sqlx::query_as::<_, TickerCik>(
		"SELECT ticker, security_cik FROM security_exchange_ticker ORDER BY ticker, exchange"
	).fetch_all(
		db
	).await
}
