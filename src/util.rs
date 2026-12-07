/**
* Normalize a ticker to the SEC format stored in security_exchange_ticker: uppercase, share-class separator "-"
* (Massive sends "BRK.B", SEC stores "BRK-B"). Only A-Z, 0-9 and "-" are kept, max 10 characters.
*/
pub fn normalize_ticker(input: &str) -> String
{
	input.trim().to_uppercase().chars().map(|c| if c == '.' || c == '/' { '-' } else { c }).filter(
		|c| c.is_ascii_alphanumeric() || *c == '-'
	).take(10).collect()
}


#[cfg(test)]
mod tests
{
	use super::*;


	#[test]
	fn tickers()
	{
		assert_eq!(normalize_ticker("brk.b"), "BRK-B");
		assert_eq!(normalize_ticker(" AAPL "), "AAPL");
		assert_eq!(normalize_ticker("A%B_C"), "ABC");
		assert_eq!(normalize_ticker("ABCDEFGHIJKLMNOP"), "ABCDEFGHIJ");
	}
}
