use crate::{BoardState, Config, ShipType};
use egui::{RichText, Ui};

// TODO: make the remaining ship ui pretty with thumbnails of the ship etc.
// this is just a placeholder for now to demonstrate the functionality

/// very simple placeholder that lists the given amounts per ship type
pub fn ship_counts_ui(ui: &mut Ui, title: &str, ships: impl Iterator<Item = (ShipType, usize)>) {
	egui::Frame::new()
		.fill(egui::Color32::from_black_alpha(150))
		.inner_margin(egui::Margin::symmetric(12, 8))
		.corner_radius(8.0)
		.show(ui, |ui| {
			ui.label(RichText::new(title).strong().size(22.0));

			ui.add_space(5.0);

			for (ship_type, remaining) in ships {
				ui.label(
					RichText::new(format!("{ship_type}: {remaining}"))
						.strong()
						.size(18.0),
				);

				ui.add_space(2.0);
			}
		});
}

/// lists all ship types in the config with the amount of ships that still remain (are not sunken yet)
pub fn remaining_ships_ui(ui: &mut Ui, title: &str, config: &Config, board: &BoardState) {
	let remaining = config
		.ship_amounts
		.iter()
		.filter_map(|(&ship_type, &total_amount)| {
			if total_amount == 0 {
				return None;
			}

			let sunken = board
				.get_all_sunken_ships()
				.filter(|ship| ship.ship_type() == ship_type)
				.count();

			Some((ship_type, total_amount.saturating_sub(sunken)))
		});

	ship_counts_ui(ui, title, remaining);
}
