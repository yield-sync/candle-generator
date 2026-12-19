// Tabs inside /** */ comments are the house style (see service-security)
#![allow(clippy::tabs_in_doc_comments)]

mod api;
mod config;
mod database;
mod database_schema;
mod handler;
mod logger;
mod service_asset;
mod state;
mod util;

use std::error::Error;
use std::str::FromStr;
use std::time::Duration;

use dotenvy::dotenv;
use futures_util::future::select_all;
use sqlx::mysql::{ MySqlConnectOptions, MySqlPoolOptions };
use sqlx::MySqlPool;
use tokio::net::TcpListener;
use tokio::signal::unix::{ signal, SignalKind };

use crate::config::Config;
use crate::handler::handler_candle_generator;
use crate::state::AppState;

type AppResult<T> = Result<T, Box<dyn Error>>;


async fn connect(config: &Config) -> AppResult<MySqlPool>
{
	// Session time zone UTC: DATETIME values are read and written as UTC, and FROM_UNIXTIME() is UTC
	let options: MySqlConnectOptions = MySqlConnectOptions::from_str(&config.database_url)?.timezone(
		Some("+00:00".to_string())
	);

	log_info!("Connecting to {}", config.database_url_redacted());

	database_schema::create_database(&options).await?;

	// One connection each for the websocket inserts, the derivative builder and the pruner, plus headroom
	let pool: MySqlPool = MySqlPoolOptions::new().max_connections(5).acquire_timeout(
		Duration::from_secs(10)
	).connect_with(
		options
	).await?;

	database_schema::prepare(&pool).await?;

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

	// [::] so Railway's private network (IPv6) can reach it; 0.0.0.0 on machines without IPv6
	let listener: TcpListener = match TcpListener::bind(format!("[::]:{}", config.port)).await
	{
		Ok(listener) => listener,
		Err(_) => TcpListener::bind(format!("0.0.0.0:{}", config.port)).await?,
	};

	log_info!("🟢 Candle API listening on port {}", config.port);

	let state: AppState = AppState::new(pool.clone(), config);

	let mut tasks = handler_candle_generator::spawn(&state);

	let api_state: AppState = state.clone();

	tasks.push(
		tokio::spawn(
			async move
			{
				if let Err(error) = axum::serve(listener, api::app(api_state)).await
				{
					log_error!("🔴 Candle API stopped: {}", error);
				}
			}
		)
	);

	// The tasks loop forever. If one stops it panicked (or the API stopped): exit non-zero so the platform restarts it.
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
