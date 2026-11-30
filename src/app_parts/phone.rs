//! Phone-only message handling: the pinch that sets the text size.

use super::*;

impl App {
    /// Phone: a pinch scales the text size from the size it began at, a whole pixel at a time
    pub(crate) fn reduce20_pinch(
        &mut self,
        event: enzui_widgets::pinch::PinchEvent,
    ) -> Task<Message> {
        use enzui_widgets::pinch::PinchEvent;
        use std::sync::atomic::{AtomicI32, Ordering};
        static BASE: AtomicI32 = AtomicI32::new(-1);
        match event {
            PinchEvent::Start => BASE.store(self.settings.font_size_px, Ordering::Relaxed),
            PinchEvent::Change { scale, .. } => {
                let base = BASE.load(Ordering::Relaxed);
                if base > 0 {
                    let px = ((base as f32 * scale).round() as i32)
                        .clamp(model::FONT_SIZE_MIN_PX, model::FONT_SIZE_MAX_PX);
                    if px != self.settings.font_size_px {
                        return self.reduce20_set_font_size_px_3(px);
                    }
                }
            }
            PinchEvent::End => BASE.store(-1, Ordering::Relaxed),
        }
        Task::none()
    }
}
