use crate::{
	ComplexAIStrategy, Config, GameSaveName, Screen,
	board_layout::{BOARD_Y, BoardLayout, ContentBounds},
	screens::{
		EndScreen, StartScreen,
		end_screen::{GameResult, GameStats},
	},
	ui::UICommand,
	write_game_save,
};
use cgmath::{Deg, Point3};
use egui::Context;
use game_phase::GamePhase;
use serde::{Deserialize, Serialize};
use sphynx_input::Input;
use sphynx_logging::info;
use sphynx_rendering::{Camera, Renderer};

mod board_view;
pub mod game_phase;

const CAMERA_FOV: f32 = 50.0;
const CAMERA_YAW: f32 = -90.0;
const CAMERA_PITCH: f32 = -60.0;
const CAMERA_NEAR: f32 = 0.1;
const CAMERA_FAR: f32 = 1000.0;

/// Fraction of the viewport the board content is allowed to occupy.
const SCREEN_FILL: f32 = 0.95;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GameScreen {
	config: Config,
	game_save_name: GameSaveName,
	camera: Camera,
	ai_strategy: ComplexAIStrategy,
	area_id: egui::Id,
	#[serde(skip)]
	go_to_start_screen: bool,
	elapsed_seconds: f32,
	phase: GamePhase,
	#[serde(default)]
	game_result: Option<GameResult>,
}

impl GameScreen {
	pub fn new(config: Config, game_save_name: GameSaveName) -> Self {
		let phase = GamePhase::create_placement(config.board);

		Self {
			config,
			game_save_name,
			camera: Camera::new(
				Point3::new(0.0, 20.0, 0.0),
				Deg(CAMERA_YAW).into(),
				Deg(CAMERA_PITCH).into(),
				CAMERA_FOV,
				CAMERA_NEAR,
				CAMERA_FAR,
			),
			ai_strategy: ComplexAIStrategy::default(),
			area_id: egui::Id::unique("game_screen_menu"),
			go_to_start_screen: false,
			elapsed_seconds: 0.0,
			phase,
			game_result: None,
		}
	}

	pub fn update(
		&mut self,
		_input: &Input,
		hecs_world: &mut hecs::World,
		dt: f32,
		_frame: u64,
	) -> Option<Screen> {
		self.elapsed_seconds += dt;

		if let Some(result) = self.game_result {
			info!(Game, "Switching to EndScreen");
			let stats = match &self.phase {
				GamePhase::Attack(attack_phase) => attack_phase.stats(),
				GamePhase::Placement(_) => GameStats::default(),
			};
			let end_screen =
				Screen::End(Box::new(EndScreen::new(self.config.clone(), result, stats)));
			return Some(end_screen);
		}

		if self.go_to_start_screen {
			write_game_save(self, hecs_world, &self.game_save_name);
			info!(Game, "Switching to StartScreen");
			let start_screen = Screen::Start(Box::new(StartScreen::new(self.config.clone())));
			return Some(start_screen);
		}

		if let GamePhase::Attack(attack_phase) = &mut self.phase
			&& let Some(result) = attack_phase.update(
				#[cfg(any(feature = "debug", debug_assertions))]
				&self.config,
			) {
			self.game_result = Some(result);
		}

		None
	}

	pub fn get_camera(&self, aspect_ratio: f32) -> Camera {
		let bounds = self.content_bounds();
		let distance = self.camera_distance(&bounds, aspect_ratio);
		let template = Camera::new(
			Point3::new(0.0, 0.0, 0.0),
			Deg(CAMERA_YAW).into(),
			Deg(CAMERA_PITCH).into(),
			CAMERA_FOV,
			CAMERA_NEAR,
			CAMERA_FAR,
		);
		let focus = Point3::new(0.0, BOARD_Y, bounds.center_z);

		Camera::new(
			focus - template.get_forward_direction() * distance,
			template.yaw,
			template.pitch,
			CAMERA_FOV,
			CAMERA_NEAR,
			CAMERA_FAR,
		)
	}

	pub fn render(&self, renderer: &mut Renderer, game: &crate::Game) {
		self.phase.render(self, renderer, game);
	}

	pub fn egui_render(&mut self, ctx: &Context, camera: &Camera) -> UICommand {
		let mut go_to_start = false;
		let mut command = UICommand::None;
		let phase_text = self.phase.get_title(self);
		let phase_color = self.phase.get_color();

		egui::Area::new(egui::Id::unique("game_screen_help_button"))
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

		egui::Area::new(self.area_id)
			.anchor(egui::Align2::LEFT_TOP, egui::vec2(50.0, 50.0))
			// enemy board can extend underneath the HUD on small screens, so dont capture clicks on
			// area itself, only HUD controls should do that. this caused the enemy board to not be
			// able to accept attacks where this area was over the left part of the board
			.sense(egui::Sense::hover())
			.show(ctx, |ui| {
				ui.style_mut().interaction.selectable_labels = false;

				if crate::ui::slanted_menu_button(ui, "Save & Quit").clicked() {
					go_to_start = true;
				}

				ui.add_space(10.0);

				egui::Frame::new()
					.fill(egui::Color32::from_black_alpha(150))
					.inner_margin(egui::Margin::symmetric(12, 8))
					.corner_radius(8.0)
					.show(ui, |ui| {
						ui.label(
							egui::RichText::new(phase_text.as_str())
								.size(22.0)
								.strong()
								.color(phase_color),
						);
					});

				GamePhase::anchored_egui_render(self, ui);
			});

		GamePhase::egui_render(self, ctx, camera);

		if go_to_start {
			self.go_to_start_screen = true;
		}

		command
	}

	#[cfg(any(feature = "debug", debug_assertions))]
	pub fn debug_egui_render(&mut self, ui: &mut egui::Ui) {
		GamePhase::debug_egui_render(self, ui);
	}

	fn content_bounds(&self) -> ContentBounds {
		let tray_slots = if self.phase.is_placement() {
			self.config.ship_amounts.values().sum()
		} else {
			0
		};

		BoardLayout::new(self.config.board, self.phase.is_placement()).content_bounds(tray_slots)
	}

	/// distance from the board center needed to fit all content in a tilted
	/// perspective frustum. the closest board edge is the limiting factor for
	/// the vertical fit, since it is both the lowest and the largest on screen.
	fn camera_distance(&self, bounds: &ContentBounds, aspect: f32) -> f32 {
		let aspect = Camera::get_aspect(aspect, 1.0);
		let tilt = CAMERA_PITCH.abs().to_radians();
		let (sin_tilt, cos_tilt) = tilt.sin_cos();
		let half_fov_tan = (CAMERA_FOV * 0.5).to_radians().tan() * SCREEN_FILL;

		let vertical_fit = bounds.half_depth * (sin_tilt / half_fov_tan + cos_tilt);
		let horizontal_fit =
			bounds.half_width / (half_fov_tan * aspect) + bounds.half_depth * cos_tilt;

		vertical_fit.max(horizontal_fit).max(CAMERA_NEAR * 2.0)
	}
}
