//! Mostly copied from <https://github.com/kaphula/winit-egui-wgpu-template/blob/5b5ffc9eaf561e688f7864a9f79c8c33da7487f5/src/egui_tools.rs>
//! Since this "template" is not really up to date with the newest egui version,
//! the TexturesDelta uploading/painting was copied from
//! <https://github.com/emilk/egui/blob/86099aca1276fe786921992c8d5a68914ee79bec/crates/egui-wgpu/src/winit.rs#L568-L578>

/// reexport
pub use egui;

mod renderer;
pub use renderer::EguiRenderer;

#[cfg(any(debug_assertions, feature = "debug"))]
mod debug_window;
#[cfg(any(debug_assertions, feature = "debug"))]
pub use debug_window::debug_window;

#[cfg(any(debug_assertions, feature = "debug"))]
mod entity_inspector;
#[cfg(any(debug_assertions, feature = "debug"))]
pub use entity_inspector::{InspectorState, entity_inspector};

#[cfg(not(any(debug_assertions, feature = "debug")))]
use sphynx_hecs_component as _;

/// last known position of the pointer
///
/// deliberately uses [`egui::PointerState::interact_pos`] instead of [`egui::PointerState::hover_pos`] because on touch screens egui-winit emits
/// the release event together with a `egui::Event::PointerGone`. if the PointerGone is first, it
/// clears the hover_pos. interact_pos keeps the position even after PointerGone.
/// dont we all love race conditions on a platform with no debug tools? no?
pub fn pointer_position(ctx: &egui::Context) -> Option<egui::Pos2> {
	ctx.input(|input| input.pointer.interact_pos())
}
