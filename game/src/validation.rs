use thiserror::Error;

use crate::{BoardSize, BoardState, Config, Orientation, Position, Ship, ShipType};

#[derive(Debug, Clone, Error)]
pub enum PlacementViolation {
	#[error("cells {overlapping_cells:?} overlap")]
	Overlap {
		violating_ship: Ship,
		overlapping_cells: Vec<Position>,
	},
	#[error(
		"ship {violating_ship:?} is out of the board field bounds {board_size}, see {out_of_bounds_cells:?}"
	)]
	OutOfBoardFieldBounds {
		violating_ship: Ship,
		out_of_bounds_cells: Vec<Position>,
		board_size: BoardSize,
	},
	#[error(
		"wrong amount of ships with type {ship_type} (expected {expected_amount}, placed: {placed_amount})"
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
	placements: Vec<Ship>,
) -> Result<BoardState, PlacementViolation> {
	let mut board_state = BoardState::new(config.board);

	// check that the ai placed all needed ships (first check: all needed are placed)
	for (&needed_ship_type, &expected_amount) in config.ship_amounts.iter() {
		let matching_ship_count = placements
			.iter()
			.filter(|s| s.ship_type() == needed_ship_type)
			.count();
		if matching_ship_count != expected_amount {
			return Err(PlacementViolation::WrongAmountOfShips {
				ship_type: needed_ship_type,
				expected_amount,
				placed_amount: matching_ship_count,
			});
		}
	}
	// second check: ai placed no additional ships
	let total_needed_ship_count = config.ship_amounts.values().sum();
	if placements.len() > total_needed_ship_count {
		return Err(PlacementViolation::TooManyShipsPlaced {
			expected_total_ship_amount: total_needed_ship_count,
			total_placed_ship_amount: placements.len(),
		});
	}

	// check that all ships are inside the board_field
	for ship in placements.iter() {
		let out_of_bounds_cells = ship
			.occupied_cells()
			.filter(|&cell| !board_state.in_bounds(cell))
			.collect::<Vec<_>>();

		if !out_of_bounds_cells.is_empty() {
			return Err(PlacementViolation::OutOfBoardFieldBounds {
				violating_ship: ship.clone(),
				out_of_bounds_cells,
				board_size: board_state.board_size(),
			});
		}
	}

	// check for any overlap between ships
	for ship in placements {
		let overlapping_cells = board_state
			.get_cell_overlap(ship.occupied_cells(), None)
			.collect::<Vec<_>>();

		if !overlapping_cells.is_empty() {
			return Err(PlacementViolation::Overlap {
				violating_ship: ship,
				overlapping_cells,
			});
		}

		board_state.ships_mut().push(ship);
	}

	Ok(board_state)
}

/// tries to place all given ships on the board (in addition to ships already on it)
pub fn does_there_exists_any_possible_valid_placement(
	board_size: BoardSize,
	mut ship_types: Vec<ShipType>,
) -> bool {
	// place larges ships first as they are the hardest to find a place for because they have the
	// fewest possible placements
	ship_types.sort_by_key(|t| std::cmp::Reverse(t.cell_count()));

	let mut board = BoardState::new(board_size);

	try_ship_placements_with_backtrack(&mut board, &ship_types, None)
}

/// a ShipSlot is a position + orientation combination a ship can be in.
/// Ord first compares cell_index, then orientation
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct ShipSlot {
	cell_index: usize,
	orientation: Orientation,
}
impl ShipSlot {
	fn start(self, size: BoardSize) -> Position {
		Position::new(
			(self.cell_index / size.y) as i32,
			(self.cell_index % size.y) as i32,
		)
	}
	fn all_slots(size: BoardSize) -> impl Iterator<Item = ShipSlot> {
		(0..size.x * size.y).flat_map(|cell_index| {
			// CW180/CW270 cover the same cells as Normal/CW90 assuming all ships are symmetric
			// TODO(once we have asymmetric ships): add checks if remaining ships have any
			// asymmetric ones
			[Orientation::Normal, Orientation::CW90].map(|orientation| ShipSlot {
				cell_index,
				orientation,
			})
		})
	}
}

/// `ships` should be sorted descending by cell count, can and very likely will contain
/// duplicates. returns whether there exists a valid ship placement on `board` including the ships
/// already on `board`.
fn try_ship_placements_with_backtrack(
	board: &mut BoardState,
	ships: &[ShipType],
	after_slot: Option<ShipSlot>,
) -> bool {
	let Some((&ship_type, rest)) = ships.split_first() else {
		return true; // nothing left to place -> found a valid placement with all ships placed!
	};

	let size = board.board_size();

	let candidates =
		ShipSlot::all_slots(size).skip_while(|&slot| after_slot.is_some_and(|after| slot <= after));

	for slot in candidates {
		let orientation = slot.orientation;

		// orientation does not matter on a 1x1 ship
		if ship_type.cell_count() == 1 && orientation != Orientation::Normal {
			continue;
		}

		let start_cell = slot.start(size);
		if !board.can_place(ship_type, start_cell, orientation, None) {
			continue;
		}

		board
			.ships_mut()
			.push(Ship::new(ship_type, start_cell, orientation));

		// identical ships are interchangeable: the next one must use a later slot
		let next_after = (rest.first() == Some(&ship_type)).then_some(slot);
		if try_ship_placements_with_backtrack(board, rest, next_after) {
			return true;
		}

		board.ships_mut().pop(); // undo and try the next slot
	}

	false
}
