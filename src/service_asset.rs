use std::collections::HashMap;

use serde::Deserialize;

use crate::config::Config;


#[derive(Deserialize)]
struct SecurityAsset
{
	cik: String,
	asset_id: i32,
}

/**
* CIK -> asset id for every security, from service-asset (which owns the asset table).
*/
pub async fn security_asset_ids(config: &Config) -> Result<HashMap<String, i32>, String>
{
	let response = reqwest::Client::new().get(format!("{}/asset/security", config.service_asset_url)).bearer_auth(
		&config.service_asset_key
	).send().await.map_err(
		|e| format!("service-asset request failed: {}", e)
	)?;

	let status = response.status();

	if !status.is_success()
	{
		return Err(format!("service-asset returned {}", status));
	}

	let rows: Vec<SecurityAsset> = response.json().await.map_err(|e| format!("service-asset sent bad JSON: {}", e))?;

	Ok(rows.into_iter().map(|row| (row.cik, row.asset_id)).collect())
}
