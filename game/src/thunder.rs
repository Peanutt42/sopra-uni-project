use crate::{BoardSize, Orientation, Position};
use ewebsock::{WsEvent, WsMessage, WsReceiver, WsSender};
use sphynx_logging::debug;
use thiserror::Error;

/// interface to communicate between game and blocking websocket connection
/// this could have been a HTTP GET Request-Response, but here we are:
/// <https://i.programmerhumor.io/2025/10/4fcad8fb132bb61c9b33367294066742c443b0139dc02809d0c63a21e1613882.png>
pub struct ThunderQuery {
	url: String,
	sender: WsSender,
	receiver: WsReceiver,
	request_to_send: Option<Request>,
	first_response: Option<Response>,
}
impl std::fmt::Debug for ThunderQuery {
	fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
		f.debug_struct("ThunderQuery")
			.field("url", &self.url)
			.field("request_to_send", &self.request_to_send)
			.field("first_response", &self.first_response)
			.finish_non_exhaustive()
	}
}
impl ThunderQuery {
	pub fn new(url: String, request: Request) -> Result<Self, String> {
		// TODO: timeout?
		let (sender, receiver) = ewebsock::connect(&url, ewebsock::Options::default())?;

		Ok(Self {
			receiver,
			sender,
			url,
			request_to_send: Some(request),
			first_response: None,
		})
	}

	pub fn poll(&mut self) -> Option<Result<[Response; 2], ServerError>> {
		while let Some(event) = self.receiver.try_recv() {
			match event {
				WsEvent::Opened => {
					debug!(Game, "thunder event ws connection opened to {}", self.url);
					if let Some(request) = self.request_to_send.take() {
						let request_json = request.as_json();
						// send request twice, both for human player and for ai player
						self.sender.send(WsMessage::Text(request_json.clone()));
						self.sender.send(WsMessage::Text(request_json));
					}
				}
				WsEvent::Message(WsMessage::Text(json)) => {
					if self.request_to_send.is_some() {
						unreachable!("holy time machine!");
					}

					let response = match Response::from_json(&json) {
						Ok(response) => response,
						Err(e) => return Some(Err(e)),
					};

					match self.first_response.take() {
						Some(first_response) => {
							return Some(Ok([first_response, response]));
						}
						None => {
							self.first_response = Some(response);
						}
					}
				}
				WsEvent::Message(_) => {
					return Some(Err(ServerError::NonTextMessage));
				}
				WsEvent::Error(error) => {
					return Some(Err(ServerError::Websocket(error)));
				}
				WsEvent::Closed => {
					debug!(Game, "thunder event ws connection closed");
				}
			}
		}

		None
	}
}

#[derive(Debug, Clone, Copy)]
pub struct Request {
	pub board_size: BoardSize,
}
impl Request {
	fn as_json(&self) -> String {
		serde_json::json!({
			"messageType": "LIGHTNING_REQUEST",
			"fieldSize": &self.board_size
		})
		.to_string()
	}
}

#[derive(Debug, Clone)]
pub enum Response {
	NoLightning,
	LightningStruck { position: Position },
}
impl Response {
	fn from_json(json_str: &str) -> Result<Response, ServerError> {
		let json: serde_json::Value = serde_json::from_str(json_str)?;

		let message_type_str = match json.get("messageType").and_then(|v| v.as_str()) {
			Some(message_type_str) => message_type_str,
			None => return Err(ServerError::MissingField("messageType")),
		};

		match message_type_str {
			"REQUEST_ERROR" => {
				let error = json.get("error").and_then(|v| v.as_str());
				Err(ServerError::Internal(error.map(|e| e.to_string())))
			}
			"NO_LIGHTNING" => Ok(Response::NoLightning),
			"LIGHTNING_STRUCK" => {
				let Some(position) = json.get("position") else {
					return Err(ServerError::MissingField("position"));
				};
				let position: Position = serde_json::from_value(position.clone())?;
				Ok(Response::LightningStruck { position })
			}
			_ => Err(ServerError::UnknownMessageType(
				message_type_str.to_string(),
			)),
		}
	}

	pub fn get_affected_cells(self, board_size: &BoardSize) -> Vec<Position> {
		match self {
			Self::NoLightning => vec![],
			Self::LightningStruck { position } => {
				let mut cells = Vec::<Position>::with_capacity(5);
				if board_size.in_bounds(position) {
					cells.push(position);
				}
				for orientation in Orientation::ALL {
					let cell = orientation.step() + position;
					if board_size.in_bounds(cell) {
						cells.push(cell);
					}
				}
				cells
			}
		}
	}
}

#[derive(Debug, Error)]
pub enum ServerError {
	#[error("REQUEST_ERROR: internal thunder server error{}", .0.as_ref().map(|e| format!(": {e}")).unwrap_or(", but no error message was given".to_string()))]
	Internal(Option<String>),
	#[error("server returned invalid response not matching any valid schema")]
	Schema(#[from] serde_json::Error),
	#[error("field {0} was missing from server response")]
	MissingField(&'static str),
	#[error("server responded with unknown messageType {0}")]
	UnknownMessageType(String),
	#[error("server sent a non-text message")]
	NonTextMessage,
	#[error("websocket(ewebsock) error: {0}")]
	Websocket(String),
}
