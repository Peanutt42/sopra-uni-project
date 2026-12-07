use crate::{platform, screens::GameScreen};
use ordermap::OrderSet;
use serde::{Deserialize, Serialize};
use sphynx_logging::debug;
use std::borrow::Cow;
use web_time::Instant;

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct GameSaveName(String);
impl std::fmt::Display for GameSaveName {
	fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
		write!(f, "{}", self.0)
	}
}
impl GameSaveName {
	pub fn from_str(str: impl Into<String>) -> Option<Self> {
		let str = str.into();
		if Self::is_valid(&str) {
			Some(Self(str))
		} else {
			None
		}
	}

	pub fn get_str(&self) -> &str {
		&self.0
	}

	pub fn is_valid(str: &str) -> bool {
		str.chars().all(|c| {
			(c.is_ascii_uppercase() && c.is_ascii_alphabetic())
				|| c.is_ascii_digit()
				|| c.is_ascii_whitespace()
				|| c == '-'
				|| c == '_'
				|| c == '('
				|| c == ')'
		})
	}
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GameSaveFormat<'a> {
	/// Cow to allow serializing with a &'a reference and to deserialize into Owned ('static)
	pub game_screen: Cow<'a, GameScreen>,
	pub hecs_world_snapshot: sphynx_hecs_component::serialization::Snapshot<serde_json::Value>,
}
impl<'a> GameSaveFormat<'a> {
	pub fn serialize_to_json(self) -> serde_json::Result<String> {
		serde_json::to_string(&self)
	}

	pub fn deserialize_from_json(json: &str) -> serde_json::Result<GameSaveFormat<'static>> {
		serde_json::from_str(json)
	}
}

pub fn read_game_save(name: &GameSaveName) -> Result<(GameScreen, hecs::World), String> {
	let start = Instant::now();
	let result = read_game_save_impl(name);
	debug!(Game, "read_game_save {name} took {:?}", start.elapsed());
	result
}
fn read_game_save_impl(name: &GameSaveName) -> Result<(GameScreen, hecs::World), String> {
	let format = platform::read_game_save(name)?; // either native or web

	let hecs_world: hecs::World =
		sphynx_hecs_component::serialization::deserialize_snapshot(format.hecs_world_snapshot)
			.map_err(|e| e.to_string())?;

	Ok((format.game_screen.into_owned(), hecs_world))
}

pub fn write_game_save(game_screen: &GameScreen, hecs_world: &hecs::World, name: &GameSaveName) {
	let start = Instant::now();
	platform::write_game_save(
		name,
		GameSaveFormat {
			game_screen: Cow::Borrowed(game_screen),
			hecs_world_snapshot: sphynx_hecs_component::serialization::serialize_snapshot(
				hecs_world,
			)
			.expect("serializing hecs world should never fail"),
		},
	);
	debug!(Game, "write_game_save {name} took {:?}", start.elapsed());
}

pub fn delete_game_save(name: &GameSaveName) {
	let start = Instant::now();
	platform::delete_game_save(name);
	debug!(Game, "delete_game_save {name} took {:?}", start.elapsed());
}

pub fn collect_game_saves() -> OrderSet<GameSaveName> {
	let start = Instant::now();
	let result = platform::collect_game_saves();
	debug!(Game, "collect_game_saves took {:?}", start.elapsed());
	result
}
