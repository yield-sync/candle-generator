/**
* Views, dropped and created again on every start so edits here always reach the database.
*
* This service has none now. Nothing read the v_candle_* views (other services ask GET /candles instead), so they are
* only dropped.
*/
pub static RECREATED: &[&str] = &[
	"DROP VIEW IF EXISTS v_candle_1m;",
	"DROP VIEW IF EXISTS v_candle_3m;",
	"DROP VIEW IF EXISTS v_candle_5m;",
	"DROP VIEW IF EXISTS v_candle_15m;",
	"DROP VIEW IF EXISTS v_candle_60m;",
	"DROP VIEW IF EXISTS v_candle_1440m;",
];
