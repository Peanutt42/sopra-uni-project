use game::{AttackError, BoardSize, BoardState, CellState, Orientation, Position, Ship, ShipType};

#[test]
fn test_attacking_invalid_cells() {
	let board_size = BoardSize::new(3, 3);
	// no ships
	let mut board_state = BoardState::new(board_size);

	for x in [-2, -1, 3, 4] {
		for y in [-2, -1, 3, 4] {
			let attack_cell = Position::new(x, y);
			assert_eq!(
				board_state.attack(attack_cell, false),
				Err(AttackError::OutOfBounds {
					attack_cell,
					board_size
				})
			);
		}
	}
}

#[test]
fn test_cant_attack_already_attacked_cell() {
	// no ships
	let mut board_state = BoardState::new(BoardSize::new(3, 3));

	for x in 0..3 {
		for y in 0..3 {
			assert_eq!(
				board_state.attack(Position::new(x, y), false),
				Ok(CellState::Water)
			);
		}
	}

	for x in 0..3 {
		for y in 0..3 {
			assert_eq!(
				board_state.attack(Position::new(x, y), false),
				Err(AttackError::CellWasAlreadyAttacked)
			);
		}
	}
}

#[test]
fn test_fully_hit_ships_are_considered_sunken() {
	let mut board_state = BoardState::new(BoardSize::new(3, 3));

	board_state.set_ships(vec![
		Ship::new(
			ShipType::Mothership,
			Position::new(0, 0),
			Orientation::Normal,
		),
		Ship::new(
			ShipType::Mothership,
			Position::new(0, 1),
			Orientation::Normal,
		),
		Ship::new(
			ShipType::Mothership,
			Position::new(0, 2),
			Orientation::Normal,
		),
	]);

	for x in 0..2 {
		for y in 0..3 {
			assert_eq!(
				board_state.attack(Position::new(x, y), false),
				Ok(CellState::ShipHitByPlayer)
			);
			assert_eq!(board_state.get_all_sunken_ships().count(), 0);
		}
	}

	for i in 0..3 {
		assert_eq!(
			board_state.attack(Position::new(2, i), false),
			Ok(CellState::SunkenShip)
		);
		assert_eq!(board_state.get_all_sunken_ships().count(), i as usize + 1);
	}
}
