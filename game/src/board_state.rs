use crate::{BoardSize, Orientation, Position, Ship, ShipType};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use thiserror::Error;

/// `CellState::ShipHitByPlayer` and `CellState::ShipHitByThunder` means that a ship on that cell was hit,
/// but its unknown to the enemy what type of ship that is since it has not yet been sunken -> see
/// `CellState::SunkenShip`
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum CellState {
	Water,
	ShipHitByPlayer,
	ShipHitByThunder,
	SunkenShip,
}
impl CellState {
	/// returns true for any hit cell, also when a ship is sunken there
	pub fn is_hit(self) -> bool {
		self != Self::Water
	}

	/// for checking if a cell was a hit, but has not fully sunk the hit ship yet
	pub fn hit_but_not_yet_sunken(self) -> bool {
		matches!(self, Self::ShipHitByPlayer | Self::ShipHitByThunder)
	}
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum AttackError {
	#[error("attack cell {attack_cell:?} out of bounds of board size {board_size:?}")]
	OutOfBounds {
		attack_cell: Position,
		board_size: BoardSize,
	},
	#[error("the attacked cell was already attacked once")]
	CellWasAlreadyAttacked,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BoardState {
	board_size: BoardSize,
	cells_attacked_by_player: HashSet<Position>,
	cells_attacked_by_thunder: HashSet<Position>,
	ships: Vec<Ship>,
}
impl BoardState {
	pub fn new(board_size: BoardSize) -> Self {
		Self {
			board_size,
			cells_attacked_by_player: HashSet::new(),
			cells_attacked_by_thunder: HashSet::new(),
			ships: Vec::new(),
		}
	}

	pub fn board_size(&self) -> BoardSize {
		self.board_size
	}

	pub fn ships(&self) -> &Vec<Ship> {
		&self.ships
	}

	pub fn ships_mut(&mut self) -> &mut Vec<Ship> {
		&mut self.ships
	}

	pub fn set_ships(&mut self, ships: Vec<Ship>) {
		self.ships = ships;
	}

	pub fn get_attacked_cells(&self) -> impl Iterator<Item = Position> {
		self.cells_attacked_by_player
			.iter()
			.chain(self.cells_attacked_by_thunder.iter())
			.copied()
	}

	/// returns only the cells that were attacked by a player (not by thunder strikes)
	pub fn get_attacked_cells_by_player(&self) -> impl Iterator<Item = Position> {
		self.cells_attacked_by_player.iter().copied()
	}

	/// returns only the cells that were attacked by thunder strikes
	pub fn get_attacked_cells_by_thunder(&self) -> impl Iterator<Item = Position> {
		self.cells_attacked_by_thunder.iter().copied()
	}

	/// returns HashMap of position to index of ship. no entry if no occupancy
	fn get_ship_map(&self) -> HashMap<Position, usize> {
		self.ships
			.iter()
			.enumerate()
			.flat_map(|(ship_index, ship)| {
				ship.occupied_cells().map(move |cell| (cell, ship_index))
			})
			.collect()
	}

	/// returns Option of (ship_index, grab_index)
	pub fn get_ship_index_and_grab_index_at(&self, cell: Position) -> Option<(usize, usize)> {
		for (ship_index, ship) in self.ships.iter().enumerate() {
			let occupied_cells = ship.occupied_cells();
			for (grab_index, c) in occupied_cells.enumerate() {
				if c == cell {
					return Some((ship_index, grab_index));
				}
			}
		}
		None
	}

	pub fn get_attacked_ship_at(&self, cell: Position) -> Option<&Ship> {
		if !self.was_cell_attacked(cell) {
			return None;
		}

		self.ships
			.iter()
			.find(|s| s.occupied_cells().any(|c| c == cell))
	}

	pub fn in_bounds(&self, cell: Position) -> bool {
		self.board_size.in_bounds(cell)
	}

	/// marks the cell as attacked and returns the resulting state. returns None on invalid cell
	/// position
	pub fn attack(&mut self, cell: Position, was_thunder: bool) -> Result<CellState, AttackError> {
		if self.in_bounds(cell) {
			if self.was_cell_attacked(cell) {
				return Err(AttackError::CellWasAlreadyAttacked);
			}
			if was_thunder {
				self.cells_attacked_by_thunder.insert(cell);
			} else {
				self.cells_attacked_by_player.insert(cell);
			}
		}

		self.get_cell_state(cell).ok_or(AttackError::OutOfBounds {
			attack_cell: cell,
			board_size: self.board_size,
		})
	}

	pub fn is_ship_sunken(&self, ship: &Ship) -> bool {
		ship.occupied_cells()
			.all(|cell| self.was_cell_attacked(cell))
	}

	pub fn all_ships_sunk(&self) -> bool {
		self.ships.iter().all(|ship| self.is_ship_sunken(ship))
	}

	pub fn get_all_sunken_ships(&self) -> impl Iterator<Item = &Ship> {
		self.ships.iter().filter(|ship| self.is_ship_sunken(ship))
	}

	/// returns the cells that would overlap with the placed ships (excluding the ignored ship)
	pub fn get_cell_overlap(
		&self,
		cells: impl Iterator<Item = Position>,
		ignore_ship_index: Option<usize>,
	) -> impl Iterator<Item = Position> {
		let ship_map = self.get_ship_map();

		cells.filter(move |cell| {
			ship_map
				.get(cell)
				.is_some_and(|&ship_index| Some(ship_index) != ignore_ship_index)
		})
	}

	/// returns whether the theoretical ship could be placed. use ignore_ship_index for when you
	/// want to know, if a move/rotate of a placed ship would be valid
	pub fn can_place(
		&self,
		ship_type: ShipType,
		start: Position,
		orientation: Orientation,
		ignore_ship_index: Option<usize>,
	) -> bool {
		let to_be_occupied_cells = ship_type
			.occupied_cells(start, orientation)
			.collect::<Vec<_>>();

		to_be_occupied_cells
			.iter()
			.all(|&cell| self.in_bounds(cell))
			&& self
				.get_cell_overlap(to_be_occupied_cells.into_iter(), ignore_ship_index)
				.count()
				== 0
	}

	pub fn was_cell_attacked(&self, cell: Position) -> bool {
		self.cells_attacked_by_player.contains(&cell)
			|| self.cells_attacked_by_thunder.contains(&cell)
	}

	/// returns None on invalid cell position
	pub fn get_cell_state(&self, cell: Position) -> Option<CellState> {
		if !self.in_bounds(cell) {
			return None;
		}

		Some(match self.get_attacked_ship_at(cell) {
			Some(ship) => {
				if self.is_ship_sunken(ship) {
					CellState::SunkenShip
				} else if self.cells_attacked_by_thunder.contains(&cell) {
					CellState::ShipHitByThunder
				} else if self.cells_attacked_by_player.contains(&cell) {
					CellState::ShipHitByPlayer
				} else {
					CellState::Water
				}
			}
			None => CellState::Water,
		})
	}
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum AttackOutcome {
	Water,
	Hit { sunken_ship: Option<Ship> },
}
impl AttackOutcome {
	pub fn is_hit(&self) -> bool {
		matches!(self, Self::Hit { .. })
	}
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum EnemyCellView {
	Unknown,
	Water,
	Hit,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EnemyBoardView {
	board_size: BoardSize,
	known_cells: Vec<Vec<EnemyCellView>>,
	sunken_ships: Vec<Ship>,
}
impl EnemyBoardView {
	pub fn new(board_size: BoardSize) -> Self {
		Self {
			board_size,
			known_cells: vec![vec![EnemyCellView::Unknown; board_size.y]; board_size.x],
			sunken_ships: Vec::new(),
		}
	}

	pub fn sunken_ships(&self) -> &Vec<Ship> {
		&self.sunken_ships
	}

	pub fn add_attack_result(&mut self, attacked_cell: Position, attack_outcome: AttackOutcome) {
		self.known_cells[attacked_cell.x as usize][attacked_cell.y as usize] = match &attack_outcome
		{
			AttackOutcome::Water => EnemyCellView::Water,
			AttackOutcome::Hit { .. } => EnemyCellView::Hit,
		};

		if let AttackOutcome::Hit {
			sunken_ship: Some(sunken_ship),
		} = attack_outcome
		{
			self.sunken_ships.push(sunken_ship);
		}
	}

	/// returns None if no information is known yet, Some(true) when cell was hit and Some(false)
	/// when cell was water
	pub fn get_cell_info(&self, cell: Position) -> EnemyCellView {
		let Some(row) = self.known_cells.get(cell.x as usize) else {
			return EnemyCellView::Unknown;
		};

		let Some(&info) = row.get(cell.y as usize) else {
			return EnemyCellView::Unknown;
		};
		info
	}

	/// returns iterator over all known cell states, bool for whether the cell was a hit or not
	pub fn get_all_known_cell_states(&self) -> impl Iterator<Item = (Position, bool)> {
		self.known_cells.iter().enumerate().flat_map(|(x, row)| {
			row.iter().enumerate().filter_map(move |(y, &info)| {
				let hit = match info {
					EnemyCellView::Unknown => return None,
					EnemyCellView::Hit => true,
					EnemyCellView::Water => false,
				};
				Some((Position::new(x as i32, y as i32), hit))
			})
		})
	}

	/// returns a score of how well a ship might fit into the board state. if the ship placement is
	/// impossible, return 0. per unknown cell that could work add 1 and per known hit but not yet
	/// sunk cell add `known_weight`
	pub fn score_potential_undiscovered_ship(
		&self,
		ship_type: ShipType,
		start: Position,
		orientation: Orientation,
		known_weight: usize,
		sunken_ship_occupied_cells: &HashSet<Position>,
	) -> usize {
		let occupied_cells = ship_type
			.occupied_cells(start, orientation)
			.collect::<Vec<_>>();

		if occupied_cells
			.iter()
			.any(|&c| !self.board_size.in_bounds(c))
		{
			return 0;
		}

		let mut score = 0;

		for cell in occupied_cells {
			match self.get_cell_info(cell) {
				EnemyCellView::Unknown => {
					score += 1;
				}
				EnemyCellView::Water => {
					return 0;
				}
				EnemyCellView::Hit => {
					if sunken_ship_occupied_cells.contains(&cell) {
						return 0;
					}
					score += known_weight;
				}
			}
		}

		score
	}

	pub fn get_ship_at(&self, cell: Position) -> Option<&Ship> {
		if self.get_cell_info(cell) != EnemyCellView::Hit {
			return None;
		}

		self.sunken_ships
			.iter()
			.find(|s| s.occupied_cells().any(|c| c == cell))
	}
}
