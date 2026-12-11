pub(crate) fn draw_measure_badge(frame: &mut Frame<'_>, anchor: (f32, f32), label: String, clip: Rect) {
    let font = Font::ui(TEXT_SIZE_BODY_SMALL);
    let text_width = frame.measure(font, &label);
    let text_height = font.size();
    let text_rect = Rect::new(anchor.0 - text_width / 2.0, anchor.1 - text_height / 2.0, text_width, text_height);
    frame.rect_clipped(
        text_rect.expand(4.0),
        4.0,
        Color::from_black_alpha(180),
        clip,
    );
    frame.text(font, anchor, &label, Color::WHITE, clip);
}

fn draw_selection(frame: &mut Frame<'_>, origin: (f32, f32), pan: (f32, f32), zoom: f32, m: &Markup, show_measurements: bool, page_width: f32, page_height: f32) {
    let stroke = Stroke::new(1.0, match markup.kind {
        MarkupKind::Highlight => Color::from_rgb(255, 215, 0),
        _ => Color::from_rgb(32, 34, 48),
    });
    match markup.geometry {
	MarkupGeometry::Bounds(r) => {
		let rect = Rect::new(
			o_screen_rotated((r.top_left().0, r.top_left().1), pan, zoom, origin),
			o_screen_rotated((r.bottom_right().0, r.bottom_right().1), pan, zoom, origin)
		);
		frame.rect(rect, stroke.color(), 0.5);
	}
	MarkupGeometry::TextAnchor { at, .. } => {
		let point = to_screen_rotated((at.0, at.1), pan, zoom, origin);
		frame.rect(point, stroke.color(), 1.0);
	}
	_ => {},
    }
}