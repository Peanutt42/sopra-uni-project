#[cfg(any(feature = "debug", debug_assertions))]
use crate::ai::place_ships_randomly;
use crate::{
	AIStrategy, BoardSize, BoardState, Config, Game, Orientation, Position, Ship, ShipType,
	board_layout::{BoardLayout, BoardSide, TRAY_ROW_DEPTH, TRAY_SLOT_WIDTH},
	rendering::ship_render::{cells_center, ship_transform, transform_for},
	screens::{
		GameScreen,
		game_phase::{GamePhase, attack::AttackPhase},
		game_screen::board_view::{self, BoardProjection, ViewState, hovered_cell},
	},
	validate_ship_placement,
};
use egui::{Context, Key, PointerButton, Rect, Ui};
use rand::RngExt;
use serde::{Deserialize, Serialize};
use sphynx_logging::debug;
use sphynx_rendering::{Camera, DrawCommand, Renderer, Transform};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum DragState {
	New {
		instance_id: usize,
		orientation: Orientation,
	},
	Placed {
		ship_index: usize,
		grab_index: usize,
		orientation: Orientation,
	},
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShipInstance {
	pub id: usize,
	pub ship_type: ShipType,
	pub placed: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DragPreview {
	pub start: Position,
	pub cells: Vec<Position>,
	pub overlap_cells: Vec<Position>,
	pub valid: bool,
	pub ship_type: ShipType,
	pub orientation: Orientation,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlacementPhase {
	player_board: BoardState,
	drag_state: Option<DragState>,
	#[serde(default)]
	preview: Option<DragPreview>,
	#[serde(default)]
	confirm_attack: bool,
}
impl PlacementPhase {
	pub fn new(board_size: BoardSize) -> Self {
		Self {
			player_board: BoardState::new(board_size),
			drag_state: None,
			preview: None,
			confirm_attack: false,
		}
	}
	pub fn render(&self, game_screen: &GameScreen, renderer: &mut Renderer, game: &Game) {
		let layout = BoardLayout::new(self.player_board.board_size(), true);
		let instances = ship_inventory(&game_screen.config, &self.player_board);
		let hidden_instance = match (&self.drag_state, &self.preview) {
			(Some(DragState::New { instance_id, .. }), Some(_)) => Some(*instance_id),
			_ => None,
		};
		let hidden_ship = if self.preview.is_some() {
			dragged_ship_index(&self.drag_state)
		} else {
			None
		};

		let mut explorer_ship_transforms: Vec<Transform> = Vec::new();
		let mut cruiser_ship_transforms: Vec<Transform> = Vec::new();
		let mut mothership_transforms: Vec<Transform> = Vec::new();

		let mut add_instance_transform_for_ship_type =
			|ship_type: ShipType, transform: Transform| match ship_type {
				ShipType::Explorer => explorer_ship_transforms.push(transform),
				ShipType::Cruiser | ShipType::CustomLength(_) => {
					cruiser_ship_transforms.push(transform)
				}
				ShipType::Mothership => mothership_transforms.push(transform),
			};

		for (index, ship) in self.player_board.ships().iter().enumerate() {
			if Some(index) == hidden_ship {
				continue;
			}
			let ship_type = ship.ship_type();
			add_instance_transform_for_ship_type(
				ship_type,
				ship_transform(
					ship,
					BoardSide::Player,
					&layout,
					game.assets.get_model_bounds_for_ship_type(ship_type),
				),
			);
		}

		let unplaced = instances.iter().filter(|instance| !instance.placed);

		for instance in unplaced {
			if Some(instance.id) == hidden_instance {
				continue;
			}
			add_instance_transform_for_ship_type(
				instance.ship_type,
				transform_for(
					layout.tray_slot(instances.len(), instance.id),
					instance.ship_type.cell_count(),
					Orientation::Normal,
					game.assets
						.get_model_bounds_for_ship_type(instance.ship_type),
				),
			);
		}

		if let Some(preview) = &self.preview {
			let cells = preview
				.ship_type
				.occupied_cells(preview.start, preview.orientation);
			let cells_len = cells.len();

			add_instance_transform_for_ship_type(
				preview.ship_type,
				transform_for(
					cells_center(&layout, BoardSide::Player, cells),
					cells_len,
					preview.orientation,
					game.assets
						.get_model_bounds_for_ship_type(preview.ship_type),
				),
			);
		}

		renderer.set_instances(
			game.assets.explorer_ship_instances,
			explorer_ship_transforms
				.iter()
				.map(Transform::to_model_instance_data)
				.collect(),
		);
		renderer.set_instances(
			game.assets.cruiser_ship_instances,
			cruiser_ship_transforms
				.iter()
				.map(Transform::to_model_instance_data)
				.collect(),
		);
		renderer.set_instances(
			game.assets.mothership_instances,
			mothership_transforms
				.iter()
				.map(Transform::to_model_instance_data)
				.collect(),
		);

		renderer.submit_draw(
			DrawCommand::new(game.assets.default_shader, game.assets.explorer_ship_mesh)
				.with_instances(game.assets.explorer_ship_instances)
				.with_named_bind_group("camera", game.assets.camera_bind_group)
				.with_named_bind_group("light", game.assets.light_bind_group),
		);
		renderer.submit_draw(
			DrawCommand::new(game.assets.default_shader, game.assets.cruiser_ship_mesh)
				.with_instances(game.assets.cruiser_ship_instances)
				.with_named_bind_group("camera", game.assets.camera_bind_group)
				.with_named_bind_group("light", game.assets.light_bind_group),
		);
		renderer.submit_draw(
			DrawCommand::new(game.assets.default_shader, game.assets.mothership_mesh)
				.with_instances(game.assets.mothership_instances)
				.with_named_bind_group("camera", game.assets.camera_bind_group)
				.with_named_bind_group("light", game.assets.light_bind_group),
		);
	}

	pub fn egui_render(game_screen: &mut GameScreen, ctx: &Context, camera: &Camera) {
		let phase = match &mut game_screen.phase {
			GamePhase::Placement(placement_phase) => placement_phase,
			_ => return,
		};

		if phase.confirm_attack {
			let mut cancel = false;
			let mut confirm = false;
			let response =
				egui::Modal::new(egui::Id::unique("confirm_attack_phase")).show(ctx, |ui| {
					ui.heading(
						egui::RichText::new("Are you sure you want to start the attack phase?")
							.size(22.0)
							.strong(),
					);
					ui.add_space(14.0);
					ui.horizontal(|ui| {
						if ui.button("Cancel").clicked() {
							cancel = true;
						}
						let button = egui::Button::new(egui::RichText::new("Attack").strong())
							.fill(egui::Color32::RED)
							.stroke(egui::Stroke::new(1.0, egui::Color32::WHITE));
						if ui.add(button).clicked() {
							confirm = true;
						}
					});
				});

			if response.should_close() {
				cancel = true;
			}
			if cancel {
				phase.confirm_attack = false;
			}
			if confirm {
				let player_board = phase.player_board.clone();
				let player_placements = player_board.ships().clone();

				validate_ship_placement(&game_screen.config, player_placements)
					.expect("the game ui should never allow invalid placements to be made");

				let starting_side = rand::rng().random::<BoardSide>();
				debug!(Game, "{starting_side:?} is starting first");

				let enemy_placements = game_screen
					.ai_strategy
					.place_ships(&game_screen.config, starting_side == BoardSide::Enemy);
				let enemy_board = validate_ship_placement(&game_screen.config, enemy_placements)
					.expect("the ai enemy shall never produce invalid ship placements");

				let thunder_server_url = game_screen.config.server.url.clone();
				let thunder_event_starting_round = if game_screen.config.lightning_event.enabled {
					Some(game_screen.config.lightning_event.start_round)
				} else {
					None
				};

				game_screen.phase = GamePhase::Attack(Box::new(AttackPhase::new(
					player_board,
					enemy_board,
					starting_side,
					thunder_server_url,
					thunder_event_starting_round,
				)));
				return;
			}
		}

		let projection = BoardProjection::new(camera, ctx.viewport_rect());
		let layout = BoardLayout::new(game_screen.config.board, true);
		let hovered = hovered_cell(ctx, &projection, &layout, BoardSide::Player);
		let instances = ship_inventory(&game_screen.config, &phase.player_board);

		if !phase.confirm_attack && phase.drag_state.is_none() {
			let slots = tray_slots(&instances, &layout, &projection);
			if let Some(instance_id) = drag_started(ctx, &slots) {
				phase.drag_state = Some(DragState::New {
					instance_id,
					orientation: Orientation::Normal,
				});
			}
		}

		if !phase.confirm_attack {
			update_input(ctx, &mut phase.drag_state, &mut phase.player_board, hovered);
		}

		let mut drag_preview = if phase.confirm_attack {
			None
		} else {
			preview(&phase.drag_state, hovered, &instances, &phase.player_board)
		};
		if !phase.confirm_attack
			&& finish_drag(
				ctx,
				&mut phase.drag_state,
				&mut phase.player_board,
				drag_preview.as_ref(),
			) {
			drag_preview = None;
		} else if phase.drag_state.is_some()
			&& ctx.input(|input| input.pointer.hover_pos().is_none())
			&& !ctx.input(|input| input.pointer.any_released())
		{
			// the gesture ended without us seeing a release. drop the drag so it cannot get stuck.
			phase.drag_state = None;
			drag_preview = None;
		}

		board_view::draw(
			ctx,
			&projection,
			&layout,
			ViewState {
				hovered_cell: hovered,
				preview: drag_preview.as_ref(),
				is_attack_phase: false,
				can_attack: false,
				show_tray_label: instances.iter().any(|instance| !instance.placed),
			},
		);

		phase.preview = drag_preview;
	}

	#[cfg(any(feature = "debug", debug_assertions))]
	pub fn debug_egui_render(game_screen: &mut GameScreen, ui: &mut egui::Ui) {
		use egui::RichText;

		let phase = match &mut game_screen.phase {
			GamePhase::Placement(placement_phase) => placement_phase,
			_ => return,
		};

		if ui
			.button(RichText::new("Place all ships randomly").monospace())
			.clicked()
		{
			phase.player_board = place_ships_randomly(&game_screen.config);
		}
	}

	pub fn anchored_egui_render(game_screen: &mut GameScreen, ui: &mut Ui) {
		let phase = match &mut game_screen.phase {
			GamePhase::Placement(placement_phase) => placement_phase,
			_ => return,
		};

		let instances = ship_inventory(&game_screen.config, &phase.player_board);
		let total_ship_count = instances.len();

		let placed_count = instances.iter().filter(|instance| instance.placed).count();

		let ships_to_place =
			game_screen
				.config
				.ship_amounts
				.iter()
				.filter_map(|(&ship_type, &total_amount)| {
					if total_amount == 0 {
						return None;
					}

					let remaining = instances
						.iter()
						.filter(|instance| instance.ship_type == ship_type && !instance.placed)
						.count();

					Some((ship_type, remaining))
				});

		crate::ui::ship_counts_ui(
			ui,
			&format!(
				"{}/{total_ship_count} ships still need to be placed:",
				total_ship_count - placed_count
			),
			ships_to_place,
		);

		let ready = all_ships_placed(&instances);
		if ready && !phase.confirm_attack {
			ui.add_space(10.0);
			let button = egui::Button::new(
				egui::RichText::new("Start attack phase!")
					.size(20.0)
					.strong(),
			)
			.min_size(egui::vec2(400.0, 56.0))
			.fill(egui::Color32::RED)
			.stroke(egui::Stroke::new(2.0, egui::Color32::WHITE));
			if ui.add(button).clicked() {
				phase.confirm_attack = true;
			}
		}
	}

	pub fn get_title(&self, _game_screen: &GameScreen) -> String {
		"Placement phase".to_string()
	}
}

pub fn ship_inventory(config: &Config, board: &BoardState) -> Vec<ShipInstance> {
	let mut instances = Vec::new();
	let mut next_id = 0;

	for (&ship_type, &amount) in config.ship_amounts.iter() {
		let placed = board
			.ships()
			.iter()
			.filter(|ship| ship.ship_type() == ship_type)
			.count()
			.min(amount);

		for occurrence in 0..amount {
			instances.push(ShipInstance {
				id: next_id,
				ship_type,
				placed: occurrence < placed,
			});
			next_id += 1;
		}
	}

	instances
}

pub fn all_ships_placed(instances: &[ShipInstance]) -> bool {
	instances.iter().all(|instance| instance.placed)
}

pub fn update_input(
	ctx: &Context,
	state: &mut Option<DragState>,
	board: &mut BoardState,
	hovered_cell: Option<Position>,
) {
	let rotate = !ctx.egui_wants_keyboard_input() && ctx.input(|input| input.key_pressed(Key::R));
	if rotate {
		let drag_counter_clockwise = !ctx.input(|input| input.modifiers.shift);
		rotate_ship(state, board, hovered_cell, drag_counter_clockwise);
	}

	if state.is_some()
		|| ctx.egui_wants_pointer_input()
		|| !ctx.input(|input| input.pointer.button_pressed(PointerButton::Primary))
	{
		return;
	}

	let Some(cell) = hovered_cell else {
		return;
	};
	let Some((ship_index, grab_index)) = board.get_ship_index_and_grab_index_at(cell) else {
		return;
	};

	let orientation = board.ships()[ship_index].orientation();
	*state = Some(DragState::Placed {
		ship_index,
		grab_index,
		orientation,
	});
}

fn rotate_ship(
	state: &mut Option<DragState>,
	board: &mut BoardState,
	hovered_cell: Option<Position>,
	drag_counter_clockwise: bool,
) {
	if let Some(state) = state.as_mut() {
		match state {
			DragState::New { orientation, .. } | DragState::Placed { orientation, .. } => {
				*orientation = if drag_counter_clockwise {
					orientation.turn_ccw()
				} else {
					orientation.turn_cw()
				};
			}
		}
		return;
	}

	let Some(cell) = hovered_cell else {
		return;
	};
	let Some((ship_index, grab_index)) = board.get_ship_index_and_grab_index_at(cell) else {
		return;
	};

	let ship = &board.ships()[ship_index];
	let ship_type = ship.ship_type();
	let new_orientation = ship.orientation().turn_cw();
	let start = start_for_pointer(cell, new_orientation, grab_index);

	if board.can_place(ship_type, start, new_orientation, Some(ship_index)) {
		let ship = &mut board.ships_mut()[ship_index];
		ship.set_start_cell(start);
		ship.set_orientation(new_orientation);
	}
}

pub fn dragged_ship_index(state: &Option<DragState>) -> Option<usize> {
	match state {
		Some(DragState::Placed { ship_index, .. }) => Some(*ship_index),
		_ => None,
	}
}

pub fn preview(
	state: &Option<DragState>,
	hovered_cell: Option<Position>,
	instances: &[ShipInstance],
	board: &BoardState,
) -> Option<DragPreview> {
	let state = state.as_ref()?;
	let pointer = hovered_cell?;

	let (ship_type, orientation, grab_index, ignore_ship_index) = match state {
		DragState::New {
			instance_id,
			orientation,
		} => {
			let ship_type = instances
				.iter()
				.find(|instance| instance.id == *instance_id)?
				.ship_type;
			(ship_type, *orientation, 0, None)
		}
		DragState::Placed {
			ship_index,
			grab_index,
			orientation,
		} => {
			let ship = board.ships().get(*ship_index)?;
			(
				ship.ship_type(),
				*orientation,
				*grab_index,
				Some(*ship_index),
			)
		}
	};

	let start = start_for_pointer(pointer, orientation, grab_index);
	let cells = ship_type
		.occupied_cells(start, orientation)
		.collect::<Vec<_>>();
	let overlap_cells = board
		.get_cell_overlap(cells.iter().copied(), ignore_ship_index)
		.collect::<Vec<_>>();
	let valid = overlap_cells.is_empty() && cells.iter().all(|&cell| board.in_bounds(cell));

	Some(DragPreview {
		start,
		cells,
		overlap_cells,
		valid,
		ship_type,
		orientation,
	})
}

pub fn finish_drag(
	ctx: &Context,
	state: &mut Option<DragState>,
	board: &mut BoardState,
	preview: Option<&DragPreview>,
) -> bool {
	if !ctx.input(|input| input.pointer.button_released(PointerButton::Primary)) || state.is_none()
	{
		return false;
	}

	let released = state.take().expect("drag state was checked");
	if let Some(preview) = preview
		&& preview.valid
	{
		match released {
			DragState::New { orientation, .. } => {
				board
					.ships_mut()
					.push(Ship::new(preview.ship_type, preview.start, orientation));
			}
			DragState::Placed {
				ship_index,
				orientation,
				..
			} => {
				if let Some(ship) = board.ships_mut().get_mut(ship_index) {
					ship.set_start_cell(preview.start);
					ship.set_orientation(orientation);
				}
			}
		}
	}

	true
}

fn start_for_pointer(pointer: Position, orientation: Orientation, grab_index: usize) -> Position {
	let offset = orientation.offset(grab_index);
	Position::new(pointer.x - offset.x, pointer.y - offset.y)
}

pub fn tray_slots(
	instances: &[ShipInstance],
	layout: &BoardLayout,
	projection: &BoardProjection,
) -> Vec<(usize, Rect)> {
	instances
		.iter()
		.filter(|instance| !instance.placed)
		.map(|instance| {
			let center = layout.tray_slot(instances.len(), instance.id);
			let (half_x, half_z) = (TRAY_SLOT_WIDTH * 0.5, TRAY_ROW_DEPTH * 0.5);

			// A perspective projection turns the slot into a trapezoid, so all four
			// corners have to be considered for the pointer hit area.
			let corners = [
				projection.project(center.x - half_x, center.z - half_z),
				projection.project(center.x + half_x, center.z - half_z),
				projection.project(center.x + half_x, center.z + half_z),
				projection.project(center.x - half_x, center.z + half_z),
			];
			(instance.id, Rect::from_points(&corners))
		})
		.collect()
}

pub fn drag_started(ctx: &Context, slots: &[(usize, Rect)]) -> Option<usize> {
	if ctx.egui_wants_pointer_input() {
		return None;
	}
	if !ctx.input(|input| input.pointer.button_pressed(PointerButton::Primary)) {
		return None;
	}

	let pointer = sphynx_egui::pointer_position(ctx)?;
	slots
		.iter()
		.find(|(_, rect)| rect.contains(pointer))
		.map(|(id, _)| *id)
}
