use std::{
	cmp::Ordering,
	collections::{HashMap, HashSet},
};

use crate::{
	AIStrategy, Config, EnemyBoardView, EnemyCellView, Orientation, Position, Ship, ShipType,
	ai::{dummy::choose_random_cell_to_attack, place_ships_randomly},
};
use rand::RngExt;
use serde::{Deserialize, Serialize};
use sphynx_logging::{debug, error};

#[derive(Debug, Default, Clone, Serialize, Deserialize)]
pub struct ComplexAIStrategy {}

impl AIStrategy for ComplexAIStrategy {
	/// simply place ships randomly
	fn place_ships(&self, config: &Config, _ai_starts: bool) -> Vec<Ship> {
		let mut board_state = place_ships_randomly(config);
		std::mem::take(board_state.ships_mut())
	}

	fn choose_cell_to_attack(&mut self, config: &Config, board_view: &EnemyBoardView) -> Position {
		let heatmap = Self::build_heatmap(config, board_view);

		let best_cells_to_attack = heatmap.into_iter().enumerate().flat_map(|(x, row)| {
			row.into_iter()
				.enumerate()
				.map(move |(y, count)| (Position::new(x as i32, y as i32), count))
		});

		// search all possible cells to attack and choose the cell with highest score.
		// when there are multiple cells with same score, choose randomly between them.
		// this is so that the algorithm does not pick in predictable spots if the board is very sparse.
		let mut rng = rand::rng();
		let mut best_cell_to_attack = None;
		let mut same_score_count = 0;
		for (cell, score) in best_cells_to_attack {
			// can only attack not yet attacked cells
			if board_view.get_cell_info(cell) != EnemyCellView::Unknown {
				continue;
			}

			let (set_cell, reset_count) = match best_cell_to_attack {
				Some((_, best_score)) => match score.cmp(&best_score) {
					Ordering::Greater => (true, true),
					Ordering::Equal => {
						same_score_count += 1;
						(rng.random_ratio(1, same_score_count), false)
					}
					Ordering::Less => (false, false),
				},
				None => (true, true),
			};
			if set_cell {
				best_cell_to_attack = Some((cell, score));
			}
			if reset_count {
				same_score_count = 1;
			}
		}

		match best_cell_to_attack {
			Some((cell, _)) => cell,
			None => {
				error!(
					Game,
					"THIS SHOULD NOT HAPPEN, EVEN THOUGH AT LEAST ONE CELL IS HIT BUT NOT YET SUNKEN, THERE IS NO POSSIBLE CELL THE AI COULD ATTACK TO SINK THAT SHIP"
				);
				choose_random_cell_to_attack(config, board_view)
			}
		}
	}
}

impl ComplexAIStrategy {
	/// how much more does one cell being known to have a ship on it count towards the score
	/// compared to a cell being unknown
	const KNOWN_TO_UNKNOWN_WEIGHT: usize = 4;

	/// returns all possible start_cells of the ship_type with that orientation that occupy the
	/// cell_to_include
	fn get_all_possible_ship_start_cells(
		ship_type: ShipType,
		orientation: Orientation,
		cell_to_include: Position,
	) -> impl ExactSizeIterator<Item = Position> {
		ship_type.occupied_cells(cell_to_include, orientation.inverted())
	}

	pub fn build_heatmap(config: &Config, board_view: &EnemyBoardView) -> Vec<Vec<usize>> {
		let mut cells_to_include = board_view
			.get_all_known_cell_states()
			.filter_map(|(cell, hit)| {
				if hit && board_view.get_ship_at(cell).is_none() {
					Some(cell)
				} else {
					None
				}
			})
			.collect::<Vec<_>>();

		if cells_to_include.is_empty() {
			// if there are no hit cells with not yet sunken ships to go from, scan all cells that
			// have not yet been attacked
			cells_to_include = (0..config.board.x)
				.flat_map(|x| {
					(0..config.board.y).filter_map(move |y| {
						let cell = Position::new(x as i32, y as i32);
						if board_view.get_cell_info(cell) == EnemyCellView::Water {
							None
						} else {
							Some(cell)
						}
					})
				})
				.collect();
		};

		let start = web_time::Instant::now();
		let mut heatmap = vec![vec![0; config.board.y]; config.board.x];

		let ships_remaining_per_type = Self::count_remaining_ships_per_type(config, board_view);

		// so we dont recompute it every score_potential_undiscovered_ship call
		let sunken_ship_occupied_cells = board_view
			.sunken_ships()
			.iter()
			.flat_map(|s| s.occupied_cells())
			.collect::<HashSet<Position>>();

		for cell_to_include in cells_to_include {
			for &ship_type in config.ship_amounts.keys() {
				// technically we could filter out ship types that would fit the shape of hit but
				// not yet sunken cells, since if the underlying ship would be of that type then
				// that ship would have already been sunken. this is however not so easy to compute
				// and also does not really matter, since they only increase the score of cells with
				// a already high score.

				let Some(&ships_remaining) = ships_remaining_per_type.get(&ship_type) else {
					continue;
				};

				for orientation in Orientation::ALL {
					for start_cell in Self::get_all_possible_ship_start_cells(
						ship_type,
						orientation,
						cell_to_include,
					) {
						let score = board_view.score_potential_undiscovered_ship(
							ship_type,
							start_cell,
							orientation,
							Self::KNOWN_TO_UNKNOWN_WEIGHT,
							&sunken_ship_occupied_cells,
						);

						if score > 0 {
							for cell in ship_type.occupied_cells(start_cell, orientation) {
								heatmap[cell.x as usize][cell.y as usize] +=
									ships_remaining * score;
							}
						}
					}
				}
			}
		}

		debug!(
			Game,
			"build_heatmap took {:?}",
			web_time::Instant::now() - start
		);

		heatmap
	}

	fn count_remaining_ships_per_type(
		config: &Config,
		board_view: &EnemyBoardView,
	) -> HashMap<ShipType, usize> {
		let mut ships_remaining_per_type = config.ship_amounts.clone();

		for ship in board_view.sunken_ships() {
			let remaining = ships_remaining_per_type
				.get_mut(&ship.ship_type())
				.expect("invalid sunken ship type");
			*remaining = remaining.saturating_sub(1);
		}

		ships_remaining_per_type
	}
}
