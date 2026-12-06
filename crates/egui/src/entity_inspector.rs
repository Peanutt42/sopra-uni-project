use crate::egui;
use egui::{
	Align2, AtomExt, Atoms, Button, CentralPanel, ComboBox, Context, DragValue, FontFamily, Layout,
	Panel, Popup, PopupCloseBehavior, RichText, ScrollArea, Sides, TextEdit, TextStyle, Ui, Vec2,
	Window, vec2,
};
use hecs::{Entity, World};
use sphynx_hecs_component::ComponentType;
use sphynx_hecs_component::reflection::{ValueMut, VisitorMut};
use std::collections::HashSet;

/// persistent UI state for [`entity_inspector`]
#[derive(Default)]
pub struct InspectorState {
	pub selected: Option<Entity>,
	pub filter: String,
	pub collapsed: HashSet<String>,
	pub add_component_filter: String,
}

/// draws the ECS inspector window for the given world
pub fn entity_inspector(
	ctx: &Context,
	world: &mut World,
	component_types: &[&'static ComponentType],
	state: &mut InspectorState,
) {
	Window::new(RichText::new("ECS Inspector").family(FontFamily::Monospace))
		.resizable(true)
		.default_size(vec2(600.0, 500.0))
		.show(ctx, |ui| {
			ui.horizontal(|ui| {
				ui.heading(RichText::new("Entities").family(FontFamily::Monospace));
				ui.label(
					RichText::new(format!("({})", world.len()))
						.weak()
						.family(FontFamily::Monospace),
				);
			});
			ui.add_space(4.0);

			ui.horizontal(|ui| {
				ui.label(RichText::new("Filter:").family(FontFamily::Monospace));
				ui.add(
					TextEdit::singleline(&mut state.filter)
						.hint_text(
							RichText::new("Search entities...").family(FontFamily::Monospace),
						)
						.desired_width(ui.available_width())
						.font(TextStyle::Monospace),
				);
			});
			if !state.filter.is_empty() {
				if ui
					.small_button(RichText::new("Clear").family(FontFamily::Monospace))
					.clicked()
				{
					state.filter.clear();
				}
				ui.add_space(4.0);
			}

			ui.separator();
			ui.add_space(4.0);

			let rows = filtered_entities(world, &state.filter.to_lowercase());

			Panel::left("ecs_entity_list")
				.resizable(true)
				.size_range(egui::Rangef::new(200.0, 400.0))
				.show(ui, |ui| {
					entity_list(ui, &rows, state);
				});

			CentralPanel::default().show(ui, |ui| {
				component_panel(ui, world, component_types, state);
			});
		});
}

fn filtered_entities(world: &World, filter: &str) -> Vec<Entity> {
	let mut rows = world
		.iter()
		.filter_map(|entity_ref| {
			let entity = entity_ref.entity();
			(filter.is_empty() || format!("{entity:?}").to_lowercase().contains(filter))
				.then_some(entity)
		})
		.collect::<Vec<_>>();

	rows.sort_by_key(|entity| entity.id());
	rows
}

fn entity_list(ui: &mut Ui, rows: &[Entity], state: &mut InspectorState) {
	let row_height = ui.spacing().interact_size.y + 2.0;

	ScrollArea::vertical()
		.id_salt("ecs_inspector_entity_list")
		//.auto_shrink([false, false])
		.show_rows(ui, row_height, rows.len(), |ui, visible_rows| {
			for &entity in &rows[visible_rows] {
				let selected = state.selected == Some(entity);
				let label = format!("{entity:?}");

				if ui
					.add_sized(
						Vec2::new(ui.available_width(), row_height),
						Button::selectable(selected, Atoms::default()).left_text(
							RichText::new(label)
								.family(FontFamily::Monospace)
								.atom_align(Align2::LEFT_CENTER),
						),
					)
					.clicked()
				{
					state.selected = Some(entity);
					state.add_component_filter.clear();
				}
				ui.add_space(1.0);
			}
		});
}

fn component_panel(
	ui: &mut Ui,
	world: &mut World,
	component_types: &[&'static ComponentType],
	state: &mut InspectorState,
) {
	let Some(entity) = state.selected else {
		ui.vertical_centered(|ui| {
			ui.add_space(60.0);
			ui.label(
				RichText::new("Select an entity to inspect")
					.weak()
					.family(FontFamily::Monospace),
			);
		});
		return;
	};

	if !world.contains(entity) {
		state.selected = None;
		state.add_component_filter.clear();
		ui.vertical_centered(|ui| {
			ui.add_space(60.0);
			ui.label(
				RichText::new("Entity no longer exists")
					.weak()
					.family(FontFamily::Monospace),
			);
		});
		return;
	}

	let mut remove_entity = false;
	ui.horizontal(|ui| {
		ui.heading(
			RichText::new(format!("{entity:?}"))
				.strong()
				.family(FontFamily::Monospace),
		);
		ui.with_layout(Layout::right_to_left(egui::Align::Center), |ui| {
			if ui
				.button(
					RichText::new("Remove Entity")
						.strong()
						.family(FontFamily::Monospace),
				)
				.clicked()
			{
				remove_entity = true;
			}

			add_component_dropdown(ui, world, entity, component_types, state);
		});
	});
	if remove_entity {
		let _ = world.despawn(entity);
		state.selected = None;
		state.add_component_filter.clear();
		return;
	}
	ui.add_space(2.0);
	ui.separator();
	ui.add_space(6.0);

	ScrollArea::vertical()
		.id_salt("ecs_inspector_component_list")
		.max_height(ui.available_height().max(0.0))
		.min_scrolled_height(0.0)
		.auto_shrink([false, false])
		.show(ui, |ui| {
			for component_type in component_types {
				if !(component_type.has_entity)(world, entity) {
					continue;
				}
				let mut visitor = ComponentUi::new(ui, &mut state.collapsed);
				(component_type.visit_mut)(world, entity, &mut visitor);
				if visitor.removed {
					(component_type.remove)(world, entity);
					break;
				}
				ui.add_space(10.0);
			}
			if world.entity(entity).map_or(true, |e| e.is_empty()) {
				ui.vertical_centered(|ui| {
					ui.add_space(40.0);
					ui.label(
						RichText::new("No components")
							.weak()
							.family(FontFamily::Monospace),
					);
				});
			}
		});
}

fn add_component_dropdown(
	ui: &mut Ui,
	world: &mut World,
	entity: Entity,
	component_types: &[&'static ComponentType],
	state: &mut InspectorState,
) {
	let button = Button::new(
		RichText::new("+ Add Component")
			.strong()
			.family(FontFamily::Monospace),
	);
	let resp = ui.add(button);
	let popup_id = Popup::default_response_id(&resp);
	if resp.clicked() {
		state.add_component_filter.clear();
	}

	Popup::menu(&resp)
		.close_behavior(PopupCloseBehavior::CloseOnClickOutside)
		.show(|ui| {
			ui.set_width(300.0);
			let filter_resp = ui.add(
				TextEdit::singleline(&mut state.add_component_filter)
					.hint_text("Search...")
					.desired_width(ui.available_width())
					.font(TextStyle::Monospace),
			);
			filter_resp.request_focus();
			ui.add_space(4.0);
			ui.separator();
			ui.add_space(4.0);

			let filter = state.add_component_filter.to_lowercase();
			let mut available = 0;

			ScrollArea::vertical().max_height(240.0).show(ui, |ui| {
				for component_type in component_types {
					let name = (component_type.type_name)();
					if !filter.is_empty() && !name.to_lowercase().contains(&filter) {
						continue;
					}
					if (component_type.has_entity)(world, entity) {
						continue;
					}
					available += 1;
					if ui
						.selectable_label(false, RichText::new(name).family(FontFamily::Monospace))
						.clicked()
					{
						(component_type.insert_default)(world, entity);
						Popup::close_id(ui.ctx(), popup_id);
						state.add_component_filter.clear();
					}
				}
				if available == 0 {
					ui.label(
						RichText::new("No components available")
							.weak()
							.family(FontFamily::Monospace),
					);
				}
			});
		});
}

struct ComponentUi<'a> {
	ui: &'a mut Ui,
	frame: Option<egui::containers::frame::Prepared>,
	collapsed: &'a mut HashSet<String>,
	depth: usize,
	visible: bool,
	pending_field: Option<&'static str>,
	removed: bool,
}

impl<'a> ComponentUi<'a> {
	fn new(ui: &'a mut Ui, collapsed: &'a mut HashSet<String>) -> Self {
		Self {
			ui,
			frame: None,
			collapsed,
			depth: 0,
			visible: true,
			pending_field: None,
			removed: false,
		}
	}

	/// the ui fields should be drawn into: the inside of the component frame when
	/// one is open, otherwise the parent ui
	fn content_ui(&mut self) -> &mut Ui {
		if let Some(frame) = &mut self.frame {
			&mut frame.content_ui
		} else {
			&mut *self.ui
		}
	}

	fn indent(&self) -> f32 {
		self.depth as f32 * 16.0
	}

	/// starts a nested group (struct, tuple or sequence)
	fn begin_group(&mut self, type_name: &str) {
		if !self.visible || self.removed {
			return;
		}
		let pending_field = self.pending_field.take();
		let field_name = match &pending_field {
			Some(field) => field,
			None => type_name,
		};
		let indent = self.indent();
		let ui = self.content_ui();
		ui.horizontal(|ui| {
			ui.add_space(indent);
			ui.label(
				RichText::new(field_name)
					.strong()
					.family(FontFamily::Monospace),
			);
			if pending_field.is_some() {
				ui.label(
					RichText::new(type_name)
						.weak()
						.family(FontFamily::Monospace),
				);
			}
		});
		self.depth += 1;
	}

	fn end_group(&mut self) {
		if self.visible {
			self.depth = self.depth.saturating_sub(1);
		}
	}
}

impl VisitorMut for ComponentUi<'_> {
	fn begin_component(&mut self, name: &'static str, _field_count: usize) {
		let key = format!("comp::{name}");
		let mut open = !self.collapsed.contains(&key);

		// the outline wraps the header *and* the fields so components are easy to
		// tell apart at a glance
		let frame = egui::Frame::new()
			.fill(self.ui.style().visuals.extreme_bg_color)
			.stroke(self.ui.style().visuals.widgets.noninteractive.bg_stroke)
			.corner_radius(6.0)
			.inner_margin(egui::Margin::symmetric(8, 6));
		self.frame = Some(frame.begin(self.ui));

		let (clicked_header, clicked_remove) = {
			let ui = self.content_ui();
			Sides::new().shrink_left().show(
				ui,
				|ui| {
					let marker = if open { "v" } else { ">" };
					ui.add_sized(
						[ui.available_width(), ui.spacing().interact_size.y],
						Button::new((
							RichText::new(format!("{marker} {name}"))
								.strong()
								.family(FontFamily::Monospace),
							egui::Atom::grow(),
						))
						.frame(false),
					)
					.clicked()
				},
				|ui| {
					ui.small_button(RichText::new("x").family(FontFamily::Monospace))
						.on_hover_text(
							RichText::new("Remove component").family(FontFamily::Monospace),
						)
						.clicked()
				},
			)
		};

		if clicked_remove {
			self.removed = true;
			self.visible = false;
			return;
		}
		if clicked_header {
			open = !open;
			if open {
				self.collapsed.remove(&key);
			} else {
				self.collapsed.insert(key);
			}
		}

		self.visible = open;
		self.pending_field = None;
		if open {
			self.content_ui().add_space(4.0);
			self.depth = 1;
		} else {
			self.depth = 0;
		}
	}

	fn end_component(&mut self, _name: &'static str) {
		if let Some(frame) = self.frame.take() {
			frame.end(self.ui);
		}
		self.visible = false;
		self.depth = 0;
		self.pending_field = None;
	}

	fn begin_struct(&mut self, name: &'static str, _field_count: usize) {
		self.begin_group(name);
	}

	fn end_struct(&mut self, _name: &'static str) {
		self.end_group();
	}

	fn begin_tuple(&mut self, type_name: &'static str, _len: usize) {
		self.begin_group(type_name);
	}

	fn end_tuple(&mut self, _type_name: &'static str) {
		self.end_group();
	}

	fn begin_field(&mut self, name: &'static str) {
		self.pending_field = Some(name);
	}

	fn end_field(&mut self, _name: &'static str) {}

	fn begin_seq(&mut self, type_name: &'static str, _len: usize) {
		self.begin_group(type_name);
	}

	fn end_seq(&mut self, _type_name: &'static str) {
		self.end_group();
	}

	fn visit_value(&mut self, value: ValueMut<'_>) {
		if !self.visible || self.removed {
			return;
		}

		let field = self.pending_field.take();
		let indent = self.indent();

		let ui = self.content_ui();
		ui.horizontal(|ui| {
			ui.add_space(indent);
			if let Some(field) = field {
				ui.label(
					RichText::new(format!("{field}:"))
						.strong()
						.family(FontFamily::Monospace),
				);
			}

			match value {
				ValueMut::Bool(value) => {
					let _ = ui.checkbox(value, "");
				}
				ValueMut::I16(value) => {
					let _ = ui.add(DragValue::new(value).speed(1));
				}
				ValueMut::U16(value) => {
					let _ = ui.add(DragValue::new(value).speed(1));
				}
				ValueMut::I32(value) => {
					let _ = ui.add(DragValue::new(value).speed(1));
				}
				ValueMut::U32(value) => {
					let _ = ui.add(DragValue::new(value).speed(1));
				}
				ValueMut::I64(value) => {
					let _ = ui.add(DragValue::new(value).speed(1));
				}
				ValueMut::U64(value) => {
					let _ = ui.add(DragValue::new(value).speed(1));
				}
				ValueMut::I128(value) => {
					ui.add_enabled(
						false,
						TextEdit::singleline(&mut value.to_string())
							.desired_width(140.0)
							.font(TextStyle::Monospace),
					);
				}
				ValueMut::U128(value) => {
					ui.add_enabled(
						false,
						TextEdit::singleline(&mut value.to_string())
							.desired_width(140.0)
							.font(TextStyle::Monospace),
					);
				}
				ValueMut::F32(value) => {
					let _ = ui.add(DragValue::new(value).speed(0.01));
				}
				ValueMut::F64(value) => {
					let _ = ui.add(DragValue::new(value).speed(0.001));
				}
				ValueMut::Str(value) => {
					let _ = ui.label(
						RichText::new(value.to_string())
							.strong()
							.family(FontFamily::Monospace),
					);
				}
				ValueMut::String(value) => {
					let _ = ui.add(
						TextEdit::singleline(value)
							.desired_width(180.0)
							.font(TextStyle::Monospace),
					);
				}
				ValueMut::Enum(mut value) => {
					let variants = value.variants;
					ComboBox::from_id_salt(ui.next_auto_id())
						.selected_text(
							RichText::new(variants[value.selected]).family(FontFamily::Monospace),
						)
						.show_ui(ui, |ui| {
							for (index, variant) in variants.iter().enumerate() {
								if ui
									.selectable_label(
										index == value.selected,
										RichText::new(*variant).family(FontFamily::Monospace),
									)
									.clicked()
								{
									value.set(index);
								}
							}
						});
				}
			}
		});
	}
}
