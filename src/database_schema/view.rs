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
