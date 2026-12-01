use crate::{
	AIStrategy, BoardState, CellState, Config, FieldSize, Orientation, Player, Position, Ship,
};
use rand::{Rng, RngExt};
use serde::{Deserialize, Serialize};

#[derive(Debug, Default, Clone, Copy, Serialize, Deserialize)]
pub struct DummyAIStrategy {}

impl AIStrategy for DummyAIStrategy {
	// very stupid implementation, just for development purposes
	fn place_ships(&self, config: &Config) -> Vec<Ship> {
		let mut rng = rand::rng();

		let mut board_state = BoardState::new(config.board.clone());

		for ship in config.ships.iter() {
			for _ in 0..(ship.amount.get()) {
				loop {
					let start_cell = random_position(&mut rng, config.board.clone());
					let orientation = rng.random::<Orientation>();

					if board_state.can_place(ship.ship_type, start_cell, orientation, None) {
						board_state.ships.push(Ship::new(
							Player::AI,
							ship.ship_type,
							start_cell,
							orientation,
						));
						break;
					}
				}
			}
		}

		board_state.ships
	}

	// just random
	fn choose_cell_to_attack(
		&mut self,
		config: &Config,
		get_cell_state: impl Fn(Position) -> CellState,
	) -> Position {
		let mut rng = rand::rng();
		loop {
			let position = random_position(&mut rng, config.board.clone());
			if matches!(get_cell_state(position), CellState::Hidden) {
				return position;
			}
		}
	}
}

fn random_position(rng: &mut impl Rng, field_size: FieldSize) -> Position {
	let x = rng.random_range(0..field_size.x) as i32;
	let y = rng.random_range(0..field_size.y) as i32;
	Position::new(x, y)
}
