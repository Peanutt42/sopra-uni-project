use crate::{Config, Position, Ship, board_state::GetCellStateResult};

pub trait AIStrategy {
	fn place_ships(&self, config: &Config) -> Vec<Ship>;

	/// uses callback `get_cell_state` to get information from the opposite board,
	/// just only the information it could have observed until now
	fn choose_cell_to_attack(
		&mut self,
		config: &Config,
		get_cell_state: impl Fn(Position) -> GetCellStateResult,
	) -> Position;
}
