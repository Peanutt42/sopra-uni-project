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

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShotStats {
	pub shots: usize,
	pub hits: usize,
}
impl ShotStats {
	pub fn misses(&self) -> usize {
		self.shots.saturating_sub(self.hits)
	}

	pub fn hit_rate(&self) -> f32 {
		if self.shots == 0 {
			0.0
		} else {
			self.hits as f32 / self.shots as f32
		}
	}

	pub fn hit_rate_text(&self) -> String {
		if self.shots == 0 {
			"n/a".to_string()
		} else {
			format!("{:.1}%", self.hit_rate() * 100.0)
		}
	}
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct GameStats {
	pub rounds: usize,
	pub thunder_strikes_on_player: usize,
	pub thunder_strikes_on_enemy: usize,
	pub thunder_cells_on_player: usize,
	pub thunder_cells_on_enemy: usize,
	/// shots the player fired at the enemy board
	pub player: ShotStats,
	/// shots the enemy ai fired at the player board
	pub enemy: ShotStats,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EndScreen {
	config: Config,
	result: GameResult,
	#[serde(default)]
	stats: GameStats,
	go_to_start_screen: bool,
}
impl EndScreen {
	pub fn new(config: Config, result: GameResult, stats: GameStats) -> Self {
		Self {
			config,
			result,
			stats,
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
		renderer.set_instances(game.assets.explorer_ship_instances, Vec::new());
		renderer.set_instances(game.assets.cruiser_ship_instances, Vec::new());
		renderer.set_instances(game.assets.mothership_instances, Vec::new());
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

					ui.add_space(30.0);

					Self::render_stats(ui, &self.stats);

					ui.add_space(30.0);

					if crate::ui::slanted_menu_button(ui, "Back to StartScreen").clicked() {
						self.go_to_start_screen = true;
					}
				});
			});

		command
	}

	fn render_stats(ui: &mut egui::Ui, stats: &GameStats) {
		egui::Frame::new()
			.fill(egui::Color32::from_gray(30))
			.inner_margin(egui::Margin::symmetric(28, 20))
			.corner_radius(12.0)
			.show(ui, |ui| {
				let heading = |ui: &mut egui::Ui, text: &str| {
					ui.label(egui::RichText::new(text).size(22.0).strong())
				};

				let label =
					|ui: &mut egui::Ui, text: &str| ui.label(egui::RichText::new(text).size(20.0));

				ui.set_min_width(540.0);

				ui.vertical_centered(|ui| {
					ui.label(egui::RichText::new("Game statistics").size(32.0).strong());
				});

				ui.add_space(16.0);

				heading(ui, &format!("Rounds played: {}", stats.rounds));

				ui.add_space(10.0);

				heading(ui, "Thunder strikes:");
				label(
					ui,
					&format!(
						"Your fleet: {} strikes, {} cells hit",
						stats.thunder_strikes_on_player, stats.thunder_cells_on_player
					),
				);
				label(
					ui,
					&format!(
						"Enemy fleet: {} strikes, {} cells hit",
						stats.thunder_strikes_on_enemy, stats.thunder_cells_on_enemy
					),
				);

				ui.add_space(16.0);

				egui::Grid::new("end_screen_stats_grid")
					.num_columns(3)
					.spacing([48.0, 8.0])
					.show(ui, |ui| {
						label(ui, "");
						heading(ui, "You");
						heading(ui, "Enemy");
						ui.end_row();

						label(ui, "Shots");
						label(ui, &stats.player.shots.to_string());
						label(ui, &stats.enemy.shots.to_string());
						ui.end_row();

						label(ui, "Hits");
						label(ui, &stats.player.hits.to_string());
						label(ui, &stats.enemy.hits.to_string());
						ui.end_row();

						label(ui, "Misses");
						label(ui, &stats.player.misses().to_string());
						label(ui, &stats.enemy.misses().to_string());
						ui.end_row();

						label(ui, "Hit rate");
						label(ui, &stats.player.hit_rate_text());
						label(ui, &stats.enemy.hit_rate_text());
						ui.end_row();
					});
			});
	}
}
