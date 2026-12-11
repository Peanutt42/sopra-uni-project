use crate::{
	AIStrategy, Config, EnemyBoardView, EnemyCellView, Position, Ship,
	ai::{place_ships_randomly, random_position_on_board},
};
use serde::{Deserialize, Serialize};

#[derive(Debug, Default, Clone, Copy, Serialize, Deserialize)]
pub struct DummyAIStrategy {}

impl AIStrategy for DummyAIStrategy {
	// very stupid implementation, just for development purposes
	fn place_ships(&self, config: &Config, _ai_starts: bool) -> Vec<Ship> {
		let mut board_state = place_ships_randomly(config);
		std::mem::take(board_state.ships_mut())
	}

	// just random
	fn choose_cell_to_attack(&mut self, config: &Config, board_view: &EnemyBoardView) -> Position {
		choose_random_cell_to_attack(config, board_view)
	}
}

pub fn choose_random_cell_to_attack(config: &Config, board_view: &EnemyBoardView) -> Position {
	let mut rng = rand::rng();
	loop {
		let position = random_position_on_board(&mut rng, config.board);

		if board_view.get_cell_info(position) == EnemyCellView::Unknown {
			return position;
		}
	}
}
