mod strategy;
pub use strategy::AIStrategy;

mod dummy;
pub use dummy::DummyAIStrategy;

mod complex;
pub use complex::ComplexAIStrategy;

use crate::{BoardSize, BoardState, Config, Orientation, Position, Ship};
use rand::{Rng, RngExt};

pub fn random_position_on_board(rng: &mut impl Rng, board_field: BoardSize) -> Position {
	let x = rng.random_range(0..board_field.x) as i32;
	let y = rng.random_range(0..board_field.y) as i32;
	Position::new(x, y)
}

pub fn place_ships_randomly(config: &Config) -> BoardState {
	let mut rng = rand::rng();

	let mut board_state = BoardState::new(config.board);

	for (&ship_type, &amount) in config.ship_amounts.iter() {
		for _ in 0..amount {
			loop {
				let start_cell = random_position_on_board(&mut rng, config.board);
				let orientation = rng.random::<Orientation>();

				if board_state.can_place(ship_type, start_cell, orientation, None) {
					board_state
						.ships_mut()
						.push(Ship::new(ship_type, start_cell, orientation));
					break;
				}
			}
		}
	}

	board_state
}
