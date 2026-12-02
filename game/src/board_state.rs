use crate::{FieldSize, Orientation, Position, Ship, ShipType};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use thiserror::Error;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CellState {
	Water,
	ShipHitByPlayer,
	ShipHitByThunder,
	SunkenShip,
}
impl CellState {
	pub fn is_hit(self) -> bool {
		self != Self::Water
	}
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum GetCellStateError {
	#[error("invalid position {requested_position:?} for field size {field_size:?}")]
	InvalidPosition {
		requested_position: Position,
		field_size: FieldSize,
	},
	#[error("this cell has not yet been attacked, so no information can be gathered about it")]
	CellHidden,
}

pub type GetCellStateResult = Result<CellState, GetCellStateError>;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BoardState {
	pub field_size: FieldSize,
	pub attacked_cells: Vec<Position>,
	pub ships: Vec<Ship>,
}
impl BoardState {
	pub fn new(field_size: FieldSize) -> Self {
		Self {
			field_size,
			attacked_cells: Vec::new(),
			ships: Vec::new(),
		}
	}

	fn occupancy(&self) -> HashMap<Position, (usize, usize)> {
		self.ships
			.iter()
			.enumerate()
			.flat_map(|(ship_index, ship)| {
				ship.occupied_cells()
					.into_iter()
					.enumerate()
					.map(move |(grab_index, cell)| (cell, (ship_index, grab_index)))
			})
			.collect()
	}

	pub fn ship_at(&self, cell: Position) -> Option<(usize, usize)> {
		self.occupancy().get(&cell).copied()
	}

	pub fn in_bounds(&self, cell: Position) -> bool {
		cell.x >= 0
			&& (cell.x as usize) < self.field_size.x
			&& cell.y >= 0
			&& (cell.y as usize) < self.field_size.y
	}

	/// returns CellState for `cell`. IMPORTANT: cells that have not yet been attacked are HIDDEN,
	/// so dont use this if you want to know the state of a cell for game logic, only when
	/// displaying cell states for the player
	pub fn enemy_view_of_cell_state(&self, cell: Position) -> GetCellStateResult {
		let cell_state = self
			.get_cell_state(cell)
			.ok_or(GetCellStateError::InvalidPosition {
				requested_position: cell,
				field_size: self.field_size,
			})?;

		if !self.attacked_cells.contains(&cell) {
			return Err(GetCellStateError::CellHidden);
		}

		Ok(cell_state)
	}

	/// marks the cell as attacked and returns the resulting state. returns None on invalid cell
	/// position
	pub fn attack(&mut self, cell: Position) -> Option<CellState> {
		if self.in_bounds(cell) && !self.attacked_cells.contains(&cell) {
			self.attacked_cells.push(cell);
		}
		self.get_cell_state(cell)
	}

	pub fn is_ship_sunken(&self, ship: &Ship) -> bool {
		ship.occupied_cells()
			.iter()
			.all(|cell| self.attacked_cells.contains(cell))
	}

	pub fn all_ships_sunk(&self) -> bool {
		self.ships.iter().all(|ship| self.is_ship_sunken(ship))
	}

	pub fn get_all_sunken_ships(&self) -> impl Iterator<Item = &Ship> {
		self.ships.iter().filter(|ship| self.is_ship_sunken(ship))
	}

	pub fn blocking_cells(&self, cells: &[Position], ignore_ship: Option<usize>) -> Vec<Position> {
		let occupancy = self.occupancy();
		cells
			.iter()
			.copied()
			.filter(|cell| {
				occupancy
					.get(cell)
					.is_some_and(|&(ship_index, _)| Some(ship_index) != ignore_ship)
			})
			.collect()
	}

	pub fn can_place(
		&self,
		ship_type: ShipType,
		start: Position,
		orientation: Orientation,
		ignore_ship: Option<usize>,
	) -> bool {
		let cells = ship_type.occupied_cells(start, orientation);
		cells.iter().all(|&cell| self.in_bounds(cell))
			&& self.blocking_cells(&cells, ignore_ship).is_empty()
	}

	/// returns None on invalid cell position. be carefull not to use this function when displaying
	/// information to the player, for that use `enemy_view_of_cell_state` so that we dont
	/// accidentally share information about hidden cells
	fn get_cell_state(&self, cell: Position) -> Option<CellState> {
		if !self.in_bounds(cell) {
			return None;
		}

		// TODO: add support for cells hit by thunder event
		Some(if self.ship_at(cell).is_some() {
			CellState::ShipHitByPlayer
		} else {
			CellState::Water
		})
	}
}
