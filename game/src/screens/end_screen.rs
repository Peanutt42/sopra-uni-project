use crate::{Config, Screen, screens::StartScreen, ui::UICommand};
use cgmath::{Deg, Point3};
use serde::{Deserialize, Serialize};
use sphynx_input::Input;
use sphynx_logging::info;
use sphynx_rendering::{Camera, Renderer};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum GameResult {
	PlayerWon,
	AIWon,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EndScreen {
	config: Config,
	result: GameResult,
	go_to_start_screen: bool,
}
impl EndScreen {
	pub fn new(config: Config, result: GameResult) -> Self {
		Self {
			config,
			result,
			go_to_start_screen: false,
		}
	}

	pub fn update(&mut self, _input: &Input, _dt: f32, _frame: u64) -> Option<Screen> {
		if self.go_to_start_screen {
			info!(Game, "Switching to StartScreen");
			let start_screen = Screen::Start(Box::new(StartScreen::new(self.config.clone())));
			return Some(start_screen);
		}

		None
	}

	pub fn render(&self, renderer: &mut Renderer, game: &crate::Game) {
		renderer.set_instances(game.assets.ship_instances, Vec::new());
	}

	pub fn get_camera(&self) -> Camera {
		Camera::new(
			Point3::new(0.0, 5.0, 20.0),
			Deg(-90.0).into(),
			Deg(0.0).into(),
			90.0,
			0.1,
			1000.0,
		)
	}

	pub fn egui_render(&mut self, ctx: &egui::Context) -> UICommand {
		let mut command = UICommand::None;

		egui::Area::new(egui::Id::unique("end_screen_help_button"))
			.anchor(egui::Align2::RIGHT_TOP, egui::vec2(-20.0, 20.0))
			.show(ctx, |ui| {
				if ui
					.add_sized(
						egui::vec2(40.0, 40.0),
						egui::Button::new(egui::RichText::new("?").size(24.0).strong()),
					)
					.clicked()
				{
					command = UICommand::OpenHelpPage;
				}
			});

		egui::Area::new(egui::Id::unique("end_screen"))
			.anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
			.show(ctx, |ui| {
				ui.vertical_centered(|ui| {
					let (text, color) = match self.result {
						GameResult::PlayerWon => {
							("You won!", egui::Color32::from_rgb(130, 235, 160))
						}
						GameResult::AIWon => ("You lost!", egui::Color32::from_rgb(235, 100, 100)),
					};

					ui.label(egui::RichText::new(text).size(80.0).strong().color(color));

					ui.add_space(40.0);

					if crate::ui::slanted_menu_button(ui, "Back to StartScreen").clicked() {
						self.go_to_start_screen = true;
					}
				});
			});

		command
	}
}
