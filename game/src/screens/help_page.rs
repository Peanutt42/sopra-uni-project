use egui::{Color32, RichText, include_image};
use serde::{Deserialize, Serialize};

#[derive(Debug, Default, Clone, Copy, Serialize, Deserialize)]
pub struct HelpPage {
	open: bool,
}
impl HelpPage {
	pub fn open(&mut self) {
		self.open = true;
	}

	pub fn egui_render(&mut self, ctx: &egui::Context) {
		if !self.open {
			return;
		}

		let screen = ctx.content_rect();
		let modal_size = screen.size() * 0.75;

		let response = egui::Modal::new(egui::Id::unique("help_page_modal")).show(ctx, |ui| {
			ui.set_min_size(modal_size);
			ui.set_max_size(modal_size);

			egui::ScrollArea::vertical()
				.auto_shrink([false, false])
				.show(ui, |ui| {
					let column_width = ui.available_width().min(700.0);

					ui.vertical_centered(|ui| {
						ui.allocate_ui_with_layout(
							egui::vec2(column_width, 0.0),
							egui::Layout::top_down(egui::Align::Min),
							Self::tutorial_ui,
						);
					});
				});
		});

		if response.should_close() {
			self.open = false;
		}
	}

	fn tutorial_ui(ui: &mut egui::Ui) {
		let heading = |ui: &mut egui::Ui, heading: &str| {
			ui.heading(RichText::new(heading).color(Color32::WHITE).size(22.0))
		};

		let label = |ui: &mut egui::Ui, label: &str| {
			ui.label(
				RichText::new(label)
					.color(Color32::from_gray(180))
					.size(16.0),
			)
		};

		let image = |ui: &mut egui::Ui, src: egui::ImageSource<'_>| {
			ui.vertical_centered(|ui| {
				ui.add(
					egui::Image::new(src)
						.fit_to_original_size(1.0) // start from the real pixel size
						.max_width(ui.available_width().min(500.0)),
				);
			})
		};

		let spacing = 24.0;

		ui.heading(
			RichText::new("Sopra Ship Happens - Peter Hennig")
				.color(Color32::WHITE)
				.size(32.0),
		);

		ui.separator();

		ui.add_space(spacing);

		heading(ui, "1. Game Objective");
		label(ui, "Sink all enemy ships before the AI sinks yours.");

		ui.add_space(spacing);

		heading(ui, "2. Game Board");
		label(
			ui,
			"Your board shows your ships and incoming attacks. \nThe enemy board hides enemy ships and displays your previous attacks.",
		);
		image(
			ui,
			include_image!("../../../assets/help_page_screenshots/Board.webp"),
		);

		ui.add_space(spacing);

		heading(ui, "3. Ship Placement");
		image(
			ui,
			include_image!("../../../assets/help_page_screenshots/InvalidPlacement.webp"),
		);
		label(ui, "Place all your ships before the battle begins.");
		label(ui, " - Ships can be placed horizontally or vertically.");
		label(ui, " - Ships must stay inside the board.");
		label(ui, " - Ships must not overlap.");
		label(
			ui,
			" - You can rotate and reposition ships by pressing R or Shift+R.",
		);
		label(ui, " - The AI places its ships automatically.");

		ui.add_space(spacing);

		heading(ui, "4. Attacking");
		image(
			ui,
			include_image!("../../../assets/help_page_screenshots/Attack.webp"),
		);
		label(ui, "Select a tile on the enemy board to attack.");
		label(ui, " - Hit: You hit a ship and get another attack.");
		label(ui, " - Miss: You hit water and your turn ends.");
		label(ui, " - You cannot attack the same tile twice.");

		ui.add_space(spacing);

		heading(ui, "5. Lightning Events");
		image(
			ui,
			include_image!("../../../assets/help_page_screenshots/Thunder.webp"),
		);
		label(
			ui,
			"Starting from a configured round, lightning events may occur.",
		);
		label(
			ui,
			" - Lightning attacks a target tile and its direct neighbors.",
		);
		label(ui, " - Previously attacked tiles can be hit again.");
		label(ui, " - Lightning does not grant an extra turn.");
		label(
			ui,
			" - If no lightning occurs or the server returns an error, \
                    the game continues normally.",
		);

		ui.add_space(spacing);

		heading(ui, "6. Winning and Losing");
		label(
			ui,
			"You win when all enemy ships are sunk. \
                    You lose when all your ships are sunk.",
		);

		ui.add_space(spacing);

		heading(ui, "7. Saving and Loading");
		image(
			ui,
			include_image!("../../../assets/help_page_screenshots/Save_and_Quit.webp"),
		);
		label(ui, " - You can save your progress at any time.");
		label(ui, " - Loading restores your previous game.");
		label(
			ui,
			" - You can load and delete game saves in the main menu.",
		);
		image(
			ui,
			include_image!("../../../assets/help_page_screenshots/Load_or_Delete.webp"),
		);

		ui.separator();

		label(ui, "Good luck, Captain!");

		ui.add_space(spacing);
	}
}
