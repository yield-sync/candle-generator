// Tabs inside /** */ comments are the house style (see database-security-synchronizer)
#![allow(clippy::tabs_in_doc_comments)]

mod config;
mod database;
mod handler;
mod logger;
mod state;
mod util;

use std::error::Error;
use std::str::FromStr;
use std::time::Duration;

use dotenvy::dotenv;
use futures_util::future::select_all;
use sqlx::mysql::{ MySqlConnectOptions, MySqlPoolOptions };
use sqlx::MySqlPool;
use tokio::signal::unix::{ signal, SignalKind };

use crate::config::Config;
use crate::handler::handler_candle_generator;
use crate::state::AppState;

type AppResult<T> = Result<T, Box<dyn Error>>;


/// Tables this service reads or writes. The schema is built by database-initializer.
const REQUIRED_TABLES: [&str; 3] = ["asset_candle", "security", "security_exchange_ticker"];


async fn connect(config: &Config) -> AppResult<MySqlPool>
{
	// Session time zone UTC: DATETIME values are read and written as UTC, and FROM_UNIXTIME() is UTC
	let options: MySqlConnectOptions = MySqlConnectOptions::from_str(&config.database_url)?.timezone(
		Some("+00:00".to_string())
	);

	log_info!("Connecting to {}", config.database_url_redacted());

	// One connection each for the websocket inserts, the derivative builder and the pruner, plus headroom
	let pool: MySqlPool = MySqlPoolOptions::new().max_connections(5).acquire_timeout(
		Duration::from_secs(10)
	).connect_with(
		options
	).await?;

	let found: Vec<(String,)> = sqlx::query_as(
		"SELECT table_name FROM information_schema.tables WHERE table_schema = DATABASE()"
	).fetch_all(
		&pool
	).await?;

	let found: Vec<String> = found.into_iter().map(|r| r.0.to_lowercase()).collect();

	let missing: Vec<&str> = REQUIRED_TABLES.iter().copied().filter(|t| !found.iter().any(|f| f == t)).collect();

	if !missing.is_empty()
	{
		return Err(format!("Database is missing tables {:?}. Expected yield_sync_v1.", missing).into());
	}

	log_info!("🟢 Connected to MySQL");

	Ok(pool)
}

async fn shutdown_signal()
{
	let mut sigterm = match signal(SignalKind::terminate())
	{
		Ok(sigterm) => sigterm,
		Err(error) =>
		{
			log_error!("Could not listen for SIGTERM: {}", error);

			let _ = tokio::signal::ctrl_c().await;

			return;
		}
	};

	tokio::select!
	{
		_ = tokio::signal::ctrl_c() => log_info!("Received Ctrl+C, shutting down"),
		_ = sigterm.recv() => log_info!("Received SIGTERM, shutting down"),
	}
}


#[tokio::main]
async fn main() -> AppResult<()>
{
	dotenv().ok();

	let _ = rustls::crypto::ring::default_provider().install_default();

	let config: Config = Config::from_env()?;

	let pool: MySqlPool = connect(&config).await?;

	let state: AppState = AppState::new(pool.clone(), config);

	let tasks = handler_candle_generator::spawn(&state);

	// The tasks loop forever. If one stops it panicked: exit non-zero so the platform restarts the service.
	let result: AppResult<()> = tokio::select!
	{
		_ = shutdown_signal() => Ok(()),
		(stopped, index, _) = select_all(tasks) =>
		{
			log_error!("🔴 [CandleGenerator] Task {} stopped: {:?}", index, stopped);

			Err("a candle generator task stopped unexpectedly".into())
		}
	};

	pool.close().await;

	result
}
