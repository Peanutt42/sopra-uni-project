use crate::{BoardSize, Position};
use cgmath::Vector3;
use rand::{
	Rng, RngExt,
	distr::{Distribution, StandardUniform},
};
use serde::{Deserialize, Serialize};
use sphynx_hecs_component::Reflect;

pub const CELL_SIZE: f32 = 2.0;
pub const BOARD_Y: f32 = -1.0;
pub const BOARD_GAP: f32 = 8.0;
pub const BOARD_LABEL_SPACE: f32 = 2.0;
pub const LABEL_OFFSET: f32 = 1.5;
pub const TRAY_SLOT_WIDTH: f32 = CELL_SIZE * 3.5;
pub const TRAY_ROW_DEPTH: f32 = CELL_SIZE;
pub const TRAY_GAP: f32 = 2.5;

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Reflect)]
pub enum BoardSide {
	#[default]
	Player,
	Enemy,
}
impl Distribution<BoardSide> for StandardUniform {
	fn sample<R: Rng + ?Sized>(&self, rng: &mut R) -> BoardSide {
		if rng.random::<bool>() {
			BoardSide::Player
		} else {
			BoardSide::Enemy
		}
	}
}

/// World-space rectangle (on the board plane) that has to be visible on screen.
#[derive(Debug, Clone, Copy)]
pub struct ContentBounds {
	pub center_z: f32,
	pub half_width: f32,
	pub half_depth: f32,
}

#[derive(Debug, Clone)]
pub struct BoardLayout {
	board_size: BoardSize,
	// false means attack phase
	is_placement_phase: bool,
}
impl BoardLayout {
	pub fn new(board_size: BoardSize, is_placement_phase: bool) -> Self {
		Self {
			board_size,
			is_placement_phase,
		}
	}

	pub fn board_size(&self) -> &BoardSize {
		&self.board_size
	}

	pub fn half_extents(&self) -> (f32, f32) {
		(
			self.board_size.x as f32 * CELL_SIZE / 2.0,
			self.board_size.y as f32 * CELL_SIZE / 2.0,
		)
	}

	pub fn center_z(&self, side: BoardSide) -> f32 {
		let depth = self.board_size.y as f32 * CELL_SIZE;

		match (self.is_placement_phase, side) {
			(true, BoardSide::Player) => 0.0,
			(true, BoardSide::Enemy) => -(depth + BOARD_GAP) / 2.0,
			(false, BoardSide::Player) => (depth + BOARD_GAP) / 2.0,
			(false, BoardSide::Enemy) => -(depth + BOARD_GAP) / 2.0,
		}
	}

	/// Bounds of everything drawn on the board plane (boards, labels and the ship tray).
	pub fn content_bounds(&self, tray_slot_count: usize) -> ContentBounds {
		let (half_width, half_depth) = self.half_extents();
		let sides: &[BoardSide] = if self.is_placement_phase {
			&[BoardSide::Player]
		} else {
			&[BoardSide::Player, BoardSide::Enemy]
		};

		let mut min_z = f32::INFINITY;
		let mut max_z = f32::NEG_INFINITY;
		let mut max_x = half_width;
		for &side in sides {
			let center_z = self.center_z(side);
			min_z = min_z.min(center_z - half_depth - BOARD_LABEL_SPACE);
			max_z = max_z.max(center_z + half_depth + BOARD_LABEL_SPACE);
		}

		if self.is_placement_phase {
			let (columns, rows) = self.tray_grid(tray_slot_count);
			if rows > 0 {
				let tray_width = columns as f32 * TRAY_SLOT_WIDTH;
				let tray_top = self.center_z(BoardSide::Player) + half_depth + TRAY_GAP;

				max_x = max_x.max(tray_width * 0.5);
				min_z = min_z.min(self.tray_label_position().1 - BOARD_LABEL_SPACE);
				max_z = max_z.max(tray_top + rows as f32 * TRAY_ROW_DEPTH + BOARD_LABEL_SPACE);
			}
		}

		ContentBounds {
			center_z: (min_z + max_z) * 0.5,
			half_width: max_x + BOARD_LABEL_SPACE,
			half_depth: (max_z - min_z) * 0.5,
		}
	}

	pub fn tray_grid(&self, slot_count: usize) -> (usize, usize) {
		if slot_count == 0 {
			return (0, 0);
		}

		let (half_width, _) = self.half_extents();
		let max_columns = (half_width * 2.0 / TRAY_SLOT_WIDTH).floor().max(1.0) as usize;
		let columns = slot_count.min(max_columns);
		(columns, slot_count.div_ceil(columns))
	}

	pub fn tray_slot(&self, slot_count: usize, index: usize) -> Vector3<f32> {
		let (_, half_depth) = self.half_extents();
		let (columns, _) = self.tray_grid(slot_count);
		let width = columns as f32 * TRAY_SLOT_WIDTH;
		let tray_top = self.center_z(BoardSide::Player) + half_depth + TRAY_GAP;

		Vector3::new(
			-width * 0.5 + (index % columns) as f32 * TRAY_SLOT_WIDTH + TRAY_SLOT_WIDTH * 0.5,
			BOARD_Y,
			tray_top + (index / columns) as f32 * TRAY_ROW_DEPTH + TRAY_ROW_DEPTH * 0.5,
		)
	}

	pub fn tray_label_position(&self) -> (f32, f32) {
		let (_, half_depth) = self.half_extents();
		(
			0.0,
			self.center_z(BoardSide::Player) + half_depth + TRAY_GAP * 0.5,
		)
	}

	pub fn cell_center(&self, side: BoardSide, cell: Position) -> Vector3<f32> {
		let (half_width, half_depth) = self.half_extents();
		Vector3::new(
			-half_width + (cell.x as f32 + 0.5) * CELL_SIZE,
			BOARD_Y,
			self.center_z(side) - half_depth + (cell.y as f32 + 0.5) * CELL_SIZE,
		)
	}

	pub fn cell_at(&self, hit: Vector3<f32>, side: BoardSide) -> Option<Position> {
		let center_z = self.center_z(side);
		let (half_width, half_depth) = self.half_extents();
		let x = ((hit.x + half_width) / CELL_SIZE).floor();
		let y = ((hit.z - center_z + half_depth) / CELL_SIZE).floor();

		if self.board_size.in_bounds(Position::new(x as i32, y as i32)) {
			Some(Position::new(x as i32, y as i32))
		} else {
			None
		}
	}

	pub fn label_position(&self, side: BoardSide) -> (f32, f32) {
		let (_, half_depth) = self.half_extents();
		(0.0, self.center_z(side) - half_depth - LABEL_OFFSET)
	}
}
