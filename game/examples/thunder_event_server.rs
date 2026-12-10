use rand::{Rng, RngExt};
use serde::Deserialize;
use serde_json::json;
use std::net::{TcpListener, TcpStream};
use tungstenite::{Message, accept};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FieldSize {
	x: i64,
	y: i64,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Request {
	#[serde(rename = "messageType")]
	message_type: String,
	#[serde(rename = "fieldSize")]
	field_size: FieldSize,
}

fn main() {
	let port = std::env::var("PORT").unwrap_or_else(|_| "8080".into());
	let chance: f64 = std::env::var("LIGHTNING_CHANCE")
		.ok()
		.and_then(|s| s.parse().ok())
		.unwrap_or(0.25);

	let listener = TcpListener::bind(format!("localhost:{port}")).expect("bind failed");
	println!(
		"listening on ws://localhost:{port} (strike chance {}%)",
		chance * 100.0
	);

	for stream in listener.incoming().flatten() {
		std::thread::spawn(move || handle_connection(stream, chance));
	}
}

fn error(msg: impl Into<String>) -> serde_json::Value {
	json!({ "messageType": "REQUEST_ERROR", "error": msg.into() })
}

fn handle_request(text: &str, rng: &mut impl Rng, chance: f64) -> serde_json::Value {
	let req: Request = match serde_json::from_str(text) {
		Ok(r) => r,
		Err(e) => return error(e.to_string()),
	};
	if req.message_type != "LIGHTNING_REQUEST" {
		return error(format!("Unknown messageType: {}", req.message_type));
	}
	let FieldSize { x, y } = req.field_size;
	if x < 1 || y < 1 {
		return error("Too small: expected number to be >=1");
	}

	if rng.random_bool(chance) {
		let pos = json!({ "x": rng.random_range(0..x), "y": rng.random_range(0..y) });
		json!({ "messageType": "LIGHTNING_STRUCK", "position": pos })
	} else {
		json!({ "messageType": "NO_LIGHTNING" })
	}
}

fn handle_connection(stream: TcpStream, chance: f64) {
	let peer = stream.peer_addr().unwrap();
	let mut ws = match accept(stream) {
		Ok(ws) => ws,
		Err(e) => {
			eprintln!("[{peer:?}] handshake failed: {e}");
			return;
		}
	};
	println!("[{peer:?}] connected");
	let mut rng = rand::rng();

	loop {
		match ws.read() {
			Ok(Message::Text(text)) => {
				let reply_json = handle_request(&text, &mut rng, chance);
				println!("[{peer:?}] {text}  ->  {reply_json}");
				if let Err(e) = ws.send(Message::Text(reply_json.to_string())) {
					eprintln!("[{peer:?}] send failed: {e}");
					break;
				}
			}
			Ok(Message::Close(_)) => break,
			Ok(_) => {} // ignore non-text message
			Err(e) => {
				eprintln!("[{peer:?}] read ended: {e}");
				break;
			}
		}
	}
	println!("[{peer:?}] disconnected");
}
