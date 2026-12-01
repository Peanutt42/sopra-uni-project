use thiserror::Error;

use crate::{BoardState, Config, FieldSize, Player, Position, Ship, ShipType};

#[derive(Debug, Clone, Error)]
pub enum PlacementViolation {
	#[error("cells {overlapping_cells:?} overlap")]
	Overlap {
		violating_ship: Ship,
		overlapping_cells: Vec<Position>,
	},
	#[error(
		"ship {violating_ship:?} is out of the board field bounds {field_size:?}, see {out_of_bounds_cells:?}"
	)]
	OutOfBoardFieldBounds {
		violating_ship: Ship,
		out_of_bounds_cells: Vec<Position>,
		field_size: FieldSize,
	},
	#[error(
		"board belongs to {board_owner:?}, but the ship {violating_ship:?} was specified with owner {used_owner:?}"
	)]
	InvalidShipOwner {
		board_owner: Player,
		used_owner: Player,
		violating_ship: Ship,
	},
	#[error(
		"wrong amount of ships with type {ship_type:?} (expected {expected_amount}, placed: {placed_amount})"
	)]
	WrongAmountOfShips {
		ship_type: ShipType,
		expected_amount: usize,
		placed_amount: usize,
	},
	#[error(
		"more ships placed than allowed (expected: {expected_total_ship_amount}, placed: {total_placed_ship_amount})"
	)]
	TooManyShipsPlaced {
		expected_total_ship_amount: usize,
		total_placed_ship_amount: usize,
	},
}

pub fn validate_ship_placement(
	config: &Config,
	player: Player,
	placements: Vec<Ship>,
) -> Result<BoardState, PlacementViolation> {
	let mut board_state = BoardState::new(config.board.clone());

	// check that the ai placed all needed ships (first check: all needed are placed)
	let needed_ships = config.normalized_ships();
	for needed_ship in needed_ships.iter() {
		let expected_amount = needed_ship.amount.get();
		let matching_ship_count = placements
			.iter()
			.filter(|s| s.ship_type() == needed_ship.ship_type)
			.count();
		if matching_ship_count != expected_amount {
			return Err(PlacementViolation::WrongAmountOfShips {
				ship_type: needed_ship.ship_type,
				expected_amount,
				placed_amount: matching_ship_count,
			});
		}
	}
	// second check: ai placed no additional ships
	let total_needed_ship_count = needed_ships.iter().map(|s| s.amount.get()).sum();
	if placements.len() > total_needed_ship_count {
		return Err(PlacementViolation::TooManyShipsPlaced {
			expected_total_ship_amount: total_needed_ship_count,
			total_placed_ship_amount: placements.len(),
		});
	}

	// check that all ships are inside the board_field and are owned by `Player::AI`
	for ship in placements.iter() {
		let out_of_bounds_cells = ship
			.occupied_cells()
			.into_iter()
			.filter(|&cell| !board_state.in_bounds(cell))
			.collect::<Vec<_>>();
		if !out_of_bounds_cells.is_empty() {
			return Err(PlacementViolation::OutOfBoardFieldBounds {
				violating_ship: ship.clone(),
				out_of_bounds_cells,
				field_size: board_state.field_size,
			});
		}

		if *ship.owner() != player {
			return Err(PlacementViolation::InvalidShipOwner {
				board_owner: player,
				used_owner: ship.owner().clone(),
				violating_ship: ship.clone(),
			});
		}
	}

	// check for any overlap between ships
	for ship in placements {
		let cells = ship.occupied_cells();
		let overlapping_cells = board_state.blocking_cells(&cells, None);
		if !overlapping_cells.is_empty() {
			return Err(PlacementViolation::Overlap {
				violating_ship: ship,
				overlapping_cells,
			});
		}
		board_state.ships.push(ship);
	}

	Ok(board_state)
}
