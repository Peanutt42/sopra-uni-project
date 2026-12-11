use egui::{Align2, Context, RichText, Ui, Window};

/// draws a simple debug window to show fps counter and have button to open entity inspector
pub fn debug_window(
	ctx: &Context,
	dt: f32,
	game_version: u64,
	show_inspector: &mut bool,
	extra_ui_callback: impl FnOnce(&mut Ui),
) {
	Window::new(RichText::new("[DEBUG]").strong().monospace())
		.anchor(Align2::LEFT_BOTTOM, [20.0, -20.0])
		.resizable(false)
		.default_open(true)
		.show(ctx, |ui| {
			ui.label(
				RichText::new(format!(
					"FPS: {} ({:.2} ms) Game Version: {game_version}",
					(1.0 / dt).round(),
					dt * 1000.0
				))
				.monospace(),
			);

			ui.separator();

			if ui
				.button(
					RichText::new(if *show_inspector {
						"Hide inspector"
					} else {
						"Show inspector"
					})
					.monospace(),
				)
				.clicked()
			{
				*show_inspector = !*show_inspector;
			}

			extra_ui_callback(ui);
		});
}
