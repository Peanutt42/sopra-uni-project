use game::{
	BoardSize,
	thunder::{Request, ThunderQuery},
};
use std::io::Write;

fn main() {
	const DEFAULT_URL: &str = "wss://exia.informatik.uni-ulm.de/lightning/ws";
	let mut url = input(&format!("Lightning server url (empty -> {DEFAULT_URL})"));
	if url.trim().is_empty() {
		url = DEFAULT_URL.to_string();
		println!("using default url = {DEFAULT_URL}");
	}

	let mut x = 10;
	if let Ok(new_x) = input(&format!("board width (invalid/empty -> {x})")).parse() {
		x = new_x;
	}
	let mut y = 5;
	if let Ok(new_y) = input(&format!("board height (invalid/empty -> {y})")).parse() {
		y = new_y;
	}

	let request = Request {
		board_size: BoardSize::new(x, y),
	};

	let mut query = ThunderQuery::new(url, request).expect("failed to create thunder query");

	loop {
		if let Some(result) = query.poll() {
			match result {
				Ok([response1, response2]) => {
					println!("received responses: {response1:?} and {response2:?}");
					break;
				}
				Err(e) => panic!("{e}"),
			}
		}
	}
}

fn input(prompt: &str) -> String {
	print!("{prompt}: ");
	std::io::stdout().flush().unwrap();
	std::io::stdin().lines().next().unwrap().unwrap()
}
