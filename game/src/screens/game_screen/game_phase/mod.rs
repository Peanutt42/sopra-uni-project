use crate::{
	BoardSize, Game,
	screens::{
		GameScreen,
		game_phase::{attack::AttackPhase, placement::PlacementPhase},
	},
};
use egui::{Color32, Context, Ui};
use serde::{Deserialize, Serialize};
use sphynx_audio::AudioManager;
use sphynx_rendering::{Camera, Renderer};

pub mod attack;
pub mod placement;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum GamePhase {
	Placement(Box<PlacementPhase>),
	Attack(Box<AttackPhase>),
}
impl GamePhase {
	pub fn create_placement(board_size: BoardSize) -> Self {
		Self::Placement(Box::new(PlacementPhase::new(board_size)))
	}
	pub fn render(&self, game_screen: &GameScreen, renderer: &mut Renderer, game: &Game) {
		match self {
			Self::Placement(placement_phase) => placement_phase.render(game_screen, renderer, game),
			Self::Attack(attack_phase) => attack_phase.render(renderer, game),
		}
	}

	// no &mut self, as two mut borrows are not allowed and game_screen contains `self`
	pub fn egui_render(
		game_screen: &mut GameScreen,
		ctx: &Context,
		camera: &Camera,
		audio: Option<&AudioManager>,
	) {
		match &game_screen.phase {
			Self::Placement(_) => placement::PlacementPhase::egui_render(game_screen, ctx, camera),
			Self::Attack(_) => attack::AttackPhase::egui_render(game_screen, ctx, camera, audio),
		}
	}

	#[cfg(any(feature = "debug", debug_assertions))]
	pub fn debug_egui_render(game_screen: &mut GameScreen, ui: &mut egui::Ui) {
		match &game_screen.phase {
			Self::Placement(_) => placement::PlacementPhase::debug_egui_render(game_screen, ui),
			Self::Attack(_) => attack::AttackPhase::debug_egui_render(game_screen, ui),
		}
	}

	pub fn anchored_egui_render(game_screen: &mut GameScreen, ui: &mut Ui) {
		match &game_screen.phase {
			Self::Placement(_) => PlacementPhase::anchored_egui_render(game_screen, ui),
			Self::Attack(_) => AttackPhase::anchored_egui_render(game_screen, ui),
		}
	}

	pub fn is_placement(&self) -> bool {
		matches!(self, Self::Placement(_))
	}

	pub fn get_title(&self, game_screen: &GameScreen) -> String {
		match self {
			Self::Placement(placement_phase) => placement_phase.get_title(game_screen),
			Self::Attack(attack_phase) => attack_phase.get_title(),
		}
	}

	pub fn get_color(&self) -> Color32 {
		match self {
			Self::Placement(_) => egui::Color32::from_rgb(120, 190, 255),
			Self::Attack(_) => egui::Color32::from_rgb(130, 235, 160),
		}
	}
}
