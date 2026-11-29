use cgmath::{Deg, Point3};
use serde::{Deserialize, Serialize};
use sphynx_input::Input;
use sphynx_logging::info;
use sphynx_rendering::{Camera, Renderer};

use crate::{CameraController, Config, Screen, screens::GameScreen};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StartScreen {
	config: Config,
	camera_controller: CameraController,
	camera: Camera,
	area_id: egui::Id,
	go_to_game_screen: bool,
	quit_game: bool,
}
impl StartScreen {
	pub fn new(config: Config) -> Self {
		Self {
			config,
			camera_controller: CameraController::new(4.0, 0.005),
			camera: Camera::perspective(
				Point3::new(0.0, 5.0, 20.0),
				Deg(-90.0).into(),
				Deg(0.0).into(),
				90.0,
				0.1,
				1000.0,
			),
			area_id: egui::Id::unique("start_screen_menu"),
			go_to_game_screen: false,
			quit_game: false,
		}
	}

	pub fn update(
		&mut self,
		continue_running: &mut bool,
		input: &Input,
		dt: f32,
		_frame: u64,
	) -> Option<Screen> {
		if self.quit_game {
			*continue_running = false;
			return None;
		}

		if self.go_to_game_screen {
			info!(Game, "Switching to GameScreen");
			return Some(Screen::Game(Box::new(GameScreen::new(self.config.clone()))));
		}

		self.camera_controller
			.update_camera(input, &mut self.camera, dt);

		None
	}

	pub fn render(&self, renderer: &mut Renderer, game: &crate::Game) {
		let ship_instances = game.assets.ship_instances;
		renderer.set_instances(ship_instances, Vec::new());
	}

	pub fn get_camera(&self) -> Camera {
		self.camera
	}

	pub fn egui_render(&mut self, ctx: &egui::Context) {
		egui::Area::new(self.area_id)
			.anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
			.show(ctx, |ui| {
				ui.vertical_centered(|ui| {
					ui.set_width(ui.available_width());

					ui.label(
						egui::RichText::new("Sopra Versenken")
							.strong()
							.size(80.0)
							.heading(),
					);

					ui.add_space(100.0);

					if crate::ui::slanted_menu_button(ui, "Go to Game Screen").clicked() {
						self.go_to_game_screen = true;
					}

					ui.add_space(10.0);

					if crate::ui::slanted_menu_button(ui, "Quit Game").clicked() {
						self.quit_game = true;
					}
				});
			});
	}
}
