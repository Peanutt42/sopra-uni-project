use crate::{Config, EnemyBoardView, Position, Ship};

pub trait AIStrategy {
	fn place_ships(&self, config: &Config, ai_starts: bool) -> Vec<Ship>;

	/// has to choose a valid cell to attack. the given board_state is INCOMPLETE and only includes
	/// things the ai has discovered yet!
	fn choose_cell_to_attack(&mut self, config: &Config, board_view: &EnemyBoardView) -> Position;
}
