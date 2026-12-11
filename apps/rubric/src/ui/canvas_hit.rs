use crate::domain::markup::Markup;
use crate::domain::canvas::Canvas;

pub(crate) fn pick_markup_id(canvas: &Canvas, pp: (f32, f32)) -> Option<Uuid> {
    match canvas.markups.iter().find(|markup| markup.shape.contains(pp)) {
        Some(markup) => Some(markup.id),
        None => None,
    }
}