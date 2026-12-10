use game::{BoardSize, BoardState, Orientation, Position, Ship, ShipType};

#[test]
fn test_valid_placement_allowed() {
	let mut board = BoardState::new(BoardSize::new(3, 3));

	board.set_ships(vec![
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
	]);

	assert!(board.can_place(
		ShipType::Mothership,
		Position::new(0, 2),
		Orientation::Normal,
		None
	));
}

#[test]
fn test_invalid_placement_not_allowed() {
	let mut board = BoardState::new(BoardSize::new(3, 3));

	board.set_ships(vec![
		Ship::new(ShipType::Cruiser, Position::new(0, 0), Orientation::Normal),
		Ship::new(ShipType::Cruiser, Position::new(0, 1), Orientation::Normal),
		Ship::new(ShipType::Explorer, Position::new(2, 2), Orientation::Normal),
	]);

	// because of the additional explorer at (2, 2), the Mothership cannot be placed, even though
	// there is technically enough amount of cell free
	assert!(!board.can_place(
		ShipType::Mothership,
		Position::new(0, 2),
		Orientation::Normal,
		None
	));
}

// larger + different orientations
#[test]
fn test_placement_for_larger_board() {
	// board only has 1x1 holes
	let mut board = BoardState::new(BoardSize::new(5, 4));
	board.set_ships(vec![
		Ship::new(ShipType::Mothership, Position::new(0, 0), Orientation::CW90),
		Ship::new(
			ShipType::Mothership,
			Position::new(1, 3),
			Orientation::Normal,
		),
		Ship::new(ShipType::Mothership, Position::new(4, 0), Orientation::CW90),
		Ship::new(ShipType::Explorer, Position::new(2, 0), Orientation::Normal),
		Ship::new(ShipType::Explorer, Position::new(1, 1), Orientation::Normal),
		Ship::new(ShipType::Explorer, Position::new(3, 1), Orientation::Normal),
		Ship::new(ShipType::Explorer, Position::new(2, 2), Orientation::Normal),
	]);

	for x in 0..5 {
		for y in 0..4 {
			let cell = Position::new(x, y);

			if board.get_ship_index_and_grab_index_at(cell).is_some() {
				continue;
			}

			assert!(board.can_place(ShipType::Explorer, cell, Orientation::Normal, None));
			assert!(!board.can_place(ShipType::Cruiser, cell, Orientation::Normal, None));
			assert!(!board.can_place(ShipType::Mothership, cell, Orientation::Normal, None));
		}
	}
}
