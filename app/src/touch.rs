//! Repairs what egui is told about touches, so that a swipe never counts as a tap, and finds double taps.
//!
//! Android cancels a touch when a system gesture, such as Back from the screen's edge, takes it over.
//! egui-winit then sends `PointerGone` but no release, so egui goes on believing the finger is down.
use eframe::egui::{Event, PointerButton, Pos2, TouchPhase, vec2};
use organizer_core::Item;

/// Finds double taps on rows. egui counts quick taps as 1, 2, 3, 3, 3…, so with its `double_clicked`
/// a second double tap right after the first does nothing. Here each pair counts.
#[derive(Default)]
pub struct DoubleTap {
    /// The tap that the next one can make a double tap with.
    first: Option<(Item, f64)>,
}

impl DoubleTap {
    /// Takes a tap on a row; returns whether it completes a double tap.
    pub fn tap(&mut self, item: Item, time: f64, max_delay: f64) -> bool {
        let double = self.first.is_some_and(|(i, t)| i == item && time - t < max_delay);
        self.first = (!double).then_some((item, time));
        double
    }

    /// Forgets the last tap, so that the next one starts anew.
    pub fn reset(&mut self) {
        self.first = None;
    }
}

/// Ends each cancelled touch with a release that egui does not count as a tap, and tells egui where
/// each lifted finger ended up. `last` is where the pointer was before these events.
pub fn repair(events: &mut Vec<Event>, mut last: Option<Pos2>) {
    let mut out = Vec::with_capacity(events.len());
    let mut cancelled = false;
    let mut lifted = None;
    for mut event in events.drain(..) {
        // Only the finger that acts as the pointer is followed by a release.
        if let (Some(at), Event::PointerButton { pressed: false, pos, .. }) = (lifted, &mut event) {
            out.push(Event::PointerMoved(at));
            // egui-winit puts the place of the last move here, and egui would end a drag there.
            *pos = at;
        }
        match &event {
            Event::PointerMoved(pos) | Event::PointerButton { pos, .. } => last = Some(*pos),
            // Only the finger that acts as the pointer is followed by `PointerGone`.
            Event::PointerGone if cancelled => {
                if let Some(pos) = last {
                    // Away and back: too far for a tap, while a drag ends where it was.
                    out.push(Event::PointerMoved(pos + vec2(1000.0, 0.0)));
                    out.push(Event::PointerMoved(pos));
                    out.push(Event::PointerButton {
                        pos,
                        button: PointerButton::Primary,
                        pressed: false,
                        modifiers: Default::default(),
                    });
                }
            }
            _ => {}
        }
        cancelled = matches!(event, Event::Touch { phase: TouchPhase::Cancel, .. });
        // egui judges by the moves alone whether a finger stayed in place, and a stalled swipe can have none.
        lifted = match &event {
            Event::Touch { phase: TouchPhase::End, pos, .. } => Some(*pos),
            _ => None,
        };
        out.push(event);
    }
    *events = out;
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::{Context, Id, RawInput, Rect, Sense, TouchDeviceId, TouchId, pos2};

    fn touch(phase: TouchPhase, pos: Pos2) -> Event {
        Event::Touch { device_id: TouchDeviceId(1), id: TouchId(0), phase, pos, force: None }
    }

    fn button(pos: Pos2, pressed: bool) -> Event {
        Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Default::default() }
    }

    /// Runs one frame with a tappable area over the whole screen; returns whether it was tapped.
    fn frame(ctx: &Context, time: f64, mut events: Vec<Event>) -> bool {
        repair(&mut events, ctx.pointer_latest_pos());
        let screen = Rect::from_min_size(Pos2::ZERO, vec2(400.0, 800.0));
        let mut tapped = false;
        let input = RawInput { screen_rect: Some(screen), time: Some(time), events, ..Default::default() };
        let mut output = ctx.run_ui(input, |ui| tapped = ui.interact(screen, Id::unique("area"), Sense::click()).clicked());
        output.textures_delta.clear();
        tapped
    }

    #[test]
    fn a_cancelled_touch_ends_without_a_tap_and_the_next_tap_works() {
        let ctx = Context::default();
        let at = pos2(0.7, 436.4);
        frame(&ctx, 0.0, vec![]);
        let press = |at| vec![touch(TouchPhase::Start, at), Event::PointerMoved(at), button(at, true)];
        assert!(!frame(&ctx, 0.1, press(at)));
        assert!(ctx.input(|i| i.pointer.any_down()));
        // Cancelled before it moved: the case closest to a tap.
        assert!(!frame(&ctx, 0.2, vec![touch(TouchPhase::Cancel, at), Event::PointerGone]));
        assert!(!ctx.input(|i| i.pointer.any_down()));
        assert!(!frame(&ctx, 0.3, vec![]));

        let at = pos2(200.0, 300.0);
        assert!(!frame(&ctx, 1.0, press(at)));
        assert!(frame(&ctx, 1.1, vec![touch(TouchPhase::End, at), button(at, false), Event::PointerGone]));
    }

    #[test]
    fn double_taps_right_after_each_other_all_count() {
        let mut taps = DoubleTap::default();
        let mut tap = |item, time| taps.tap(item, time, 0.3);
        let (a, b) = (Item::Group(1), Item::Group(2));
        let quick: Vec<bool> = (0..6).map(|i| tap(a, f64::from(i) * 0.15)).collect();
        assert_eq!(quick, [false, true, false, true, false, true]);
        // Too slow, or on two rows.
        assert!(!tap(a, 2.0));
        assert!(!tap(a, 2.5));
        assert!(!tap(b, 2.6));
        assert!(tap(b, 2.7));
    }

    #[test]
    fn a_swipe_without_moves_is_not_a_tap() {
        let ctx = Context::default();
        let (from, to) = (pos2(0.7, 436.4), pos2(180.0, 436.4));
        frame(&ctx, 0.0, vec![]);
        frame(&ctx, 0.1, vec![touch(TouchPhase::Start, from), Event::PointerMoved(from), button(from, true)]);
        assert!(!frame(&ctx, 0.2, vec![touch(TouchPhase::End, to), button(from, false), Event::PointerGone]));
        // A drag ends where the finger was lifted.
        assert_eq!(ctx.input(|i| i.pointer.interact_pos()), Some(to));
    }
}
