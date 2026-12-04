use crate::{Position, ShipType, does_there_exists_any_possible_valid_placement};
use serde::{Deserialize, Serialize};
use sphynx_logging::debug;
use std::collections::HashMap;
use thiserror::Error;
use web_time::Instant;

// loading and saving uses localStorage
#[cfg(target_arch = "wasm32")]
mod web;
#[cfg(target_arch = "wasm32")]
use web::{load, save};

// loading and saving uses relative config file
#[cfg(not(target_arch = "wasm32"))]
mod native;
#[cfg(not(target_arch = "wasm32"))]
use native::{load, save};

#[derive(Debug, Clone, Serialize, Deserialize)]
struct SavedConfigFormat {
	pub server: WSServerConfig,
	pub board: BoardSize,
	pub ships: Vec<ShipConfig>,
	#[serde(rename = "lightningEvent")]
	pub lightning_event: LightningEventConfig,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Config {
	pub server: WSServerConfig,
	pub board: BoardSize,
	pub ship_amounts: HashMap<ShipType, usize>,
	#[serde(rename = "lightningEvent")]
	pub lightning_event: LightningEventConfig,
}
impl Default for Config {
	fn default() -> Self {
		Self {
			server: WSServerConfig::default(),
			board: BoardSize::default(),
			ship_amounts: [
				(ShipType::Explorer, 3),
				(ShipType::Cruiser, 2),
				(ShipType::Mothership, 1),
			]
			.into_iter()
			.collect(),
			lightning_event: LightningEventConfig::default(),
		}
	}
}
impl From<SavedConfigFormat> for Config {
	fn from(value: SavedConfigFormat) -> Self {
		let mut ship_amounts = HashMap::new();
		for ship_config in value.ships {
			*ship_amounts.entry(ship_config.ship_type).or_insert(0) += ship_config.amount;
		}

		Self {
			server: value.server,
			board: value.board,
			lightning_event: value.lightning_event,
			ship_amounts,
		}
	}
}
impl Config {
	pub fn load_from_json(json: &str) -> Result<Self, LoadConfigError> {
		let config: SavedConfigFormat = serde_json::from_str(json)?;

		Ok(Self::validate(config)?)
	}

	pub fn load() -> Self {
		load() // either in ./native.rs or ./web.rs
	}

	pub fn save_to_json(&self) -> serde_json::Result<String> {
		let saved_config = SavedConfigFormat {
			server: self.server.clone(),
			board: self.board,
			lightning_event: self.lightning_event.clone(),
			ships: self
				.ship_amounts
				.iter()
				.map(|(&ship_type, &amount)| ShipConfig { ship_type, amount })
				.collect(),
		};
		serde_json::to_string_pretty(&saved_config)
	}

	pub fn save(&self) {
		save(self); // either in ./native.rs or ./web.rs
	}

	/// returns whether the configuration can be played with
	// TODO: also check if there exists at least one possible valid placement using backtracking, if
	// the simple checks both fail
	fn validate(config: SavedConfigFormat) -> Result<Self, ConfigValidationError> {
		let mut ship_amounts = HashMap::new();
		for ship_config in config.ships {
			*ship_amounts.entry(ship_config.ship_type).or_insert(0) += ship_config.amount;
		}

		if config.board.x == 0 || config.board.y == 0 {
			return Err(ConfigValidationError::EmptyBoard);
		}

		let max_ship_length = ship_amounts
			.keys()
			.map(ShipType::cell_count)
			.max()
			.unwrap_or(0);

		if max_ship_length > config.board.x.max(config.board.y) {
			return Err(ConfigValidationError::ShipDoesNotFit {
				cell_count: max_ship_length,
				board_size: config.board,
			});
		}

		let total_field_cell_count = config.board.x.saturating_mul(config.board.y);
		let total_ship_cell_count =
			ship_amounts
				.iter()
				.fold(0usize, |total, (ship_type, amount)| {
					total.saturating_add(ship_type.cell_count().saturating_mul(*amount))
				});

		if total_field_cell_count < total_ship_cell_count {
			return Err(ConfigValidationError::TooSmallFieldSize {
				total_field_cell_count,
				total_ship_cell_count,
			});
		}

		let backtracking_start = Instant::now();
		let found_possible_placement = does_there_exists_any_possible_valid_placement(
			config.board,
			ship_amounts
				.iter()
				.flat_map(|(&ship_type, &amount)| (0..amount).map(move |_| ship_type))
				.collect::<Vec<_>>(),
		);
		debug!(
			Game,
			"configuration validation whether a possible placement exists took {:?}",
			Instant::now() - backtracking_start
		);
		if !found_possible_placement {
			return Err(ConfigValidationError::NoPossibleShipPlacement);
		}

		Ok(Self {
			server: config.server,
			board: config.board,
			lightning_event: config.lightning_event,
			ship_amounts,
		})
	}
}

#[derive(Debug, Error)]
pub enum LoadConfigError {
	#[error("failed to parse JSON file: {0}")]
	ParseJSON(#[from] serde_json::Error),
	#[error("validation error: {0}")]
	Validation(#[from] ConfigValidationError),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum ConfigValidationError {
	#[error("the board must have at least one cell in each direction")]
	EmptyBoard,
	#[error("a ship occupying {cell_count} cells does not fit on a {board_size} board")]
	ShipDoesNotFit {
		cell_count: usize,
		board_size: BoardSize,
	},
	#[error(
		"there are only {total_field_cell_count} cells on the board but all ships occupy {total_ship_cell_count} cells in total"
	)]
	TooSmallFieldSize {
		total_field_cell_count: usize,
		total_ship_cell_count: usize,
	},
	#[error("the board does not have enough space to fit all ships in the configuration")]
	NoPossibleShipPlacement,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct WSServerConfig {
	// TODO: parse dont validate: String -> URL
	/// None -> disabled
	pub url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ShipConfig {
	#[serde(rename = "type")] // type is keyword
	pub ship_type: ShipType,
	pub amount: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LightningEventConfig {
	pub enabled: bool,
	/// first round is 0
	#[serde(rename = "startRound")]
	pub start_round: usize,
}
impl Default for LightningEventConfig {
	fn default() -> Self {
		Self {
			enabled: true,
			start_round: 0,
		}
	}
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct BoardSize {
	pub x: usize,
	pub y: usize,
}
impl Default for BoardSize {
	fn default() -> Self {
		Self { x: 10, y: 5 }
	}
}
impl BoardSize {
	pub fn new(x: usize, y: usize) -> Self {
		Self { x, y }
	}
	pub fn in_bounds(&self, position: Position) -> bool {
		(0..self.x as i32).contains(&position.x) && (0..self.y as i32).contains(&position.y)
	}
}
impl std::fmt::Display for BoardSize {
	fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
		write!(f, "{}x{}", self.x, self.y)
	}
}
