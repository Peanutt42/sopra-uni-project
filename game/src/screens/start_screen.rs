use std::collections::HashSet;

use crate::{
	CameraController, Config, GameSaveName, Screen, collect_game_saves, delete_game_save,
	read_game_save, screens::GameScreen, ui::UICommand,
};
use cgmath::{Deg, Point3};
use egui::{Color32, Frame, Stroke, TextEdit};
use ordermap::OrderSet;
use serde::{Deserialize, Serialize};
use sphynx_input::Input;
use sphynx_logging::info;
use sphynx_rendering::{Camera, Renderer};

#[derive(Serialize, Deserialize)]
pub struct StartScreen {
	config: Config,
	camera_controller: CameraController,
	camera: Camera,
	area_id: egui::Id,
	#[serde(skip)]
	go_to_game_screen: Option<(GameScreen, hecs::World)>,
	quit_game: bool,
	game_save_slots: OrderSet<GameSaveName>,
	show_game_save_name_modal: bool,
	game_save_name_input_autofocus: bool,
	new_game_save_name: String,
	load_game_error: Option<String>,
}
impl StartScreen {
	pub fn new(config: Config) -> Self {
		Self {
			config,
			camera_controller: CameraController::new(4.0, 0.005),
			camera: Camera::new(
				Point3::new(0.0, 5.0, 20.0),
				Deg(-90.0).into(),
				Deg(0.0).into(),
				90.0,
				0.1,
				1000.0,
			),
			area_id: egui::Id::unique("start_screen_menu"),
			go_to_game_screen: None,
			quit_game: false,
			game_save_slots: collect_game_saves(),
			show_game_save_name_modal: false,
			game_save_name_input_autofocus: true,
			new_game_save_name: "Untitled".to_string(),
			load_game_error: None,
		}
	}

	pub fn update(
		&mut self,
		continue_running: &mut bool,
		input: &Input,
		hecs_world: &mut hecs::World,
		dt: f32,
		_frame: u64,
	) -> Option<Screen> {
		if self.quit_game {
			*continue_running = false;
			return None;
		}

		if let Some((game_screen, new_hecs_world)) = self.go_to_game_screen.take() {
			*hecs_world = new_hecs_world;
			info!(Game, "Switching to GameScreen");
			return Some(Screen::Game(Box::new(game_screen)));
		}

		self.camera_controller
			.update_camera(input, &mut self.camera, dt);

		None
	}

	pub fn render(&self, renderer: &mut Renderer, game: &crate::Game) {
		renderer.set_instances(game.assets.explorer_ship_instances, Vec::new());
		renderer.set_instances(game.assets.cruiser_ship_instances, Vec::new());
		renderer.set_instances(game.assets.mothership_instances, Vec::new());
	}

	pub fn get_camera(&self) -> Camera {
		self.camera
	}

	pub fn egui_render(&mut self, ctx: &egui::Context) -> UICommand {
		if self.show_game_save_name_modal {
			self.render_game_save_name_modal(ctx);
		}

		let command = self.render_start_menu(ctx);

		if let Some(error_msg) = &self.load_game_error {
			let mut close = false;
			egui::Modal::new(egui::Id::unique("load_game_error_modal")).show(ctx, |ui| {
				ui.heading(
					egui::RichText::new("Error loading save game:")
						.size(22.0)
						.strong(),
				);

				ui.label(egui::RichText::new(error_msg).color(egui::Color32::RED));

				if ui.button("Close").clicked() {
					close = true;
				}
			});

			if close {
				self.load_game_error = None;
			}
		}

		command
	}

	fn render_game_save_name_modal(&mut self, ctx: &egui::Context) {
		egui::Modal::new(egui::Id::unique("enter_new_game_save_name")).show(ctx, |ui| {
			ui.heading(
				egui::RichText::new("Please input a name for the game save")
					.size(22.0)
					.strong(),
			);
			ui.add_space(14.0);

			let name_valid = GameSaveName::is_valid(&self.new_game_save_name)
				&& !self
					.game_save_slots
					.iter()
					.any(|n| n.get_str() == self.new_game_save_name);

			let text_edit = ui.add(TextEdit::singleline(&mut self.new_game_save_name).frame(
				Frame::new().corner_radius(4.0).stroke(Stroke::new(
					1.0,
					if name_valid {
						Color32::GREEN
					} else {
						Color32::RED
					},
				)),
			));
			self.new_game_save_name.make_ascii_uppercase();

			if self.game_save_name_input_autofocus {
				text_edit.request_focus();
				self.game_save_name_input_autofocus = false;
			}

			let mut entered =
				text_edit.lost_focus() && ctx.input(|i| i.key_pressed(egui::Key::Enter));

			ui.add_space(14.0);
			ui.horizontal(|ui| {
				if ui.button("Cancel").clicked() {
					self.show_game_save_name_modal = false;
					self.game_save_name_input_autofocus = true;
				}
				let button = egui::Button::new(egui::RichText::new("Create").strong())
					/*.fill(egui::Color32::GREEN)*/
					.stroke(egui::Stroke::new(1.0, egui::Color32::WHITE));
				if ui.add_enabled(name_valid, button).clicked() {
					entered = true;
				}
			});

			if entered
				&& let Some(game_save_name) =
					GameSaveName::from_str(self.new_game_save_name.clone())
				&& !self.game_save_slots.contains(&game_save_name)
			{
				self.go_to_game_screen = Some((
					GameScreen::new(self.config.clone(), game_save_name),
					hecs::World::new(),
				));
			}
		});
	}

	#[must_use]
	fn render_start_menu(&mut self, ctx: &egui::Context) -> UICommand {
		let mut command = UICommand::None;

		egui::Area::new(self.area_id)
			.anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
			.show(ctx, |ui| {
				ui.vertical_centered(|ui| {
					//ui.set_width(ui.available_width());

					ui.label(
						egui::RichText::new("Sopra Versenken")
							.strong()
							.size(80.0)
							.heading(),
					);

					ui.add_space(100.0);

					if crate::ui::slanted_menu_button(ui, "Create new Game").clicked() {
						self.show_game_save_name_modal = true;
						self.game_save_name_input_autofocus = true;
					}

					if !self.game_save_slots.is_empty() {
						ui.add_space(25.0);

						self.render_game_save_list(ui);
					}

					ui.add_space(25.0);

					if crate::ui::slanted_menu_button(ui, "Help").clicked() {
						command = UICommand::OpenHelpPage;
					}

					ui.add_space(25.0);

					if crate::ui::slanted_menu_button(ui, "Quit Game").clicked() {
						self.quit_game = true;
					}
				})
			});

		command
	}

	fn render_game_save_list(&mut self, ui: &mut egui::Ui) {
		egui::Frame::new()
			.fill(Color32::from_rgb(80, 80, 80))
			.stroke(egui::Stroke::new(7.5, egui::Color32::WHITE))
			.corner_radius(25.0)
			.show(ui, |ui| {
				ui.spacing_mut().scroll.fade.strength = 0.0;

				let mut game_saves_to_remove = HashSet::<GameSaveName>::new();

				egui::ScrollArea::vertical()
					.id_salt("game_save_menu")
					.max_height(400.0)
					.scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
					.content_margin(egui::vec2(10.0, 10.0))
					.show_rows(ui, 50.0, self.game_save_slots.len(), |ui, row_range| {
						ui.style_mut().spacing.item_spacing.y = 15.0;

						for game_save_index in row_range {
							let game_save_name = &self.game_save_slots[game_save_index];

							ui.horizontal(|ui| {
								if crate::ui::slanted_menu_button(ui, game_save_name.get_str())
									.clicked()
								{
									match read_game_save(game_save_name) {
										Ok((game_screen, hecs_world)) => {
											self.go_to_game_screen =
												Some((game_screen, hecs_world));
										}
										Err(e) => self.load_game_error = Some(e),
									}
								}

								if crate::ui::slanted_menu_button_custom(
									ui,
									"X",
									egui::vec2(60.0, 40.0),
									Color32::from_rgb(255, 0, 0),
									Color32::from_rgb(120, 0, 0),
									Color32::from_rgb(180, 0, 0),
								)
								.clicked()
								{
									delete_game_save(game_save_name);
									game_saves_to_remove.insert(game_save_name.clone());
								}
							});
						}
					});

				self.game_save_slots
					.retain(|save| !game_saves_to_remove.contains(save));
			});
	}
}
