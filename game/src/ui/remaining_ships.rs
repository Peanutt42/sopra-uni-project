use crate::{BoardState, Config, ShipType};
use egui::{Color32, ImageSource, RichText, Ui, Vec2};

const THUMBNAIL_SIZE: Vec2 = Vec2::new((16.0 / 9.0) * 100.0, 100.0);

fn thumbnail_for(ship_type: ShipType) -> ImageSource<'static> {
	match ship_type {
		ShipType::Explorer => {
			egui::include_image!("../../../assets/models/submarine/thumbnail.webp")
		}
		ShipType::Cruiser | ShipType::CustomLength(_) => {
			egui::include_image!("../../../assets/models/demo_ship/thumbnail.webp")
		}
		ShipType::Mothership => {
			egui::include_image!("../../../assets/models/mothership/thumbnail.webp")
		}
	}
}

fn ordered_ship_types(config: &Config) -> Vec<ShipType> {
	// stable order for ui
	let mut types: Vec<ShipType> = config
		.ship_amounts
		.iter()
		.filter_map(|(&ship_type, &total)| (total > 0).then_some(ship_type))
		.collect();
	types.sort_by_key(|ship_type| match ship_type {
		ShipType::Explorer => (0, 0),
		ShipType::Cruiser => (1, 0),
		ShipType::Mothership => (2, 0),
		ShipType::CustomLength(len) => (3, len.get()),
	});
	types
}

pub fn ship_overview_ui(ui: &mut Ui, ships: &[(ShipType, usize, usize)]) {
	egui::Frame::new()
		.fill(Color32::from_black_alpha(150))
		.inner_margin(egui::Margin::symmetric(10, 8))
		.corner_radius(8.0)
		.show(ui, |ui| {
			ui.spacing_mut().item_spacing.y = 6.0;
			for &(ship_type, left, total) in ships {
				ui.horizontal(|ui| {
					ui.add(
						egui::Image::new(thumbnail_for(ship_type))
							.fit_to_exact_size(THUMBNAIL_SIZE)
							.corner_radius(4.0),
					);
					ui.label(
						RichText::new(format!("{left}/{total}"))
							.strong()
							.size(18.0)
							.color(Color32::WHITE),
					);
				});
			}
		});
}

/// lists all ship types in the config with the amount of ships that still remain (are not sunken yet)
pub fn remaining_ship_counts(config: &Config, board: &BoardState) -> Vec<(ShipType, usize, usize)> {
	ordered_ship_types(config)
		.into_iter()
		.map(|ship_type| {
			let total = *config.ship_amounts.get(&ship_type).unwrap_or(&0);
			let sunken = board
				.get_all_sunken_ships()
				.filter(|ship| ship.ship_type() == ship_type)
				.count();
			let left = total.saturating_sub(sunken);
			(ship_type, left, total)
		})
		.collect()
}

pub fn placement_ship_counts(config: &Config, board: &BoardState) -> Vec<(ShipType, usize, usize)> {
	ordered_ship_types(config)
		.into_iter()
		.map(|ship_type| {
			let total = *config.ship_amounts.get(&ship_type).unwrap_or(&0);
			let placed = board
				.ships()
				.iter()
				.filter(|ship| ship.ship_type() == ship_type)
				.count();
			let left = total.saturating_sub(placed);
			(ship_type, left, total)
		})
		.collect()
}
