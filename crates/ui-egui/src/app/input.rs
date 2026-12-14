use super::{SheetApp, control};

impl SheetApp {
    /// Keeps this frame's events after the first one `boundary` accepts for the next frame. A
    /// barcode scanner, or a slow frame, delivers a whole entry, its Enter and the next entry at
    /// once; input must not run past the start of a cell edit, or its end, in the frame where
    /// that happens.
    pub(crate) fn hold_after(&mut self, ctx: &egui::Context, boundary: impl Fn(&egui::Event) -> bool) {
        let mut rest = ctx.input_mut(|i| match i.events.iter().position(boundary) {
            Some(at) => i.events.split_off(at.saturating_add(1)),
            None => Vec::new(),
        });
        if rest.is_empty() {
            return;
        }
        // Held twice in one frame, the later split took events that come before the earlier one.
        rest.append(&mut self.held_input);
        self.held_input = rest;
        ctx.request_repaint();
    }

    /// Forgets the held keystrokes and pastes, as when the entry before them was refused: replayed
    /// into the warning or the refused entry, they would close the one or change the other. Key
    /// releases and pointer events still arrive, so no key is left looking pressed.
    pub(crate) fn drop_held_typing(&mut self) {
        use egui::Event;
        self.held_input.retain(|e| !matches!(e, Event::Text(_) | Event::Paste(_) | Event::Ime(_) | Event::Key { pressed: true, .. }));
    }

    /// Puts the events held back ahead of this frame's own.
    pub(crate) fn release_held(&mut self, ctx: &egui::Context) {
        // A warning or a dialog came up in between: the keystrokes were not meant for it.
        if self.message.is_some() || self.dialog.is_some() {
            self.drop_held_typing();
        }
        if self.held_input.is_empty() {
            return;
        }
        let mut events = std::mem::take(&mut self.held_input);
        ctx.input_mut(|i| {
            events.append(&mut i.events);
            i.events = events;
        });
    }

    /// Records capture geometry from the fresh raw frame, then offers exactly one pending synthetic batch and tracks whether it was applied.
    pub fn raw_input_hook(&mut self, ctx: &egui::Context, raw: &mut egui::RawInput) {
        // Capture geometry from this frame's real input before any synthetic event is added. This
        // runs on every native frame, including hidden/minimized logic-only ticks, so a resize,
        // DPI/zoom change, Wayland frame without `inner_rect`, or minimize/restore is recorded
        // even though egui's last UI pass still describes the old layout.
        let geometry = control::CaptureGeometry::from_raw_input(raw, ctx);
        control::note_capture_geometry(self, geometry);
        self.capture_geometry_from_raw = true;
        // One unapplied gesture step at a time. eframe retains an unconsumed `RawInput` for the
        // next pass and for a hidden logic-only tick, so the batch is offered once and survives
        // until a `ui` pass applies it (which pops it). Press and release stay distinct batches.
        //
        // A completed egui pass may have consumed the injected events without applying them: the
        // font gate returns before input handling, but `begin_pass` has already taken the events.
        // `cumulative_pass_nr` only advances when a pass ends, so a newer value with the batch
        // still pending means exactly that, and the step is offered again for the next real pass.
        if self.synthetic_pending {
            let consumed_by_an_unapplied_pass = self.synthetic_injected_at_pass.is_some_and(|pass| ctx.cumulative_pass_nr() > pass);
            if !consumed_by_an_unapplied_pass {
                return;
            }
        }
        if let Some(batch) = self.synthetic.front() {
            raw.events.extend(batch.iter().cloned());
            self.synthetic_pending = true;
            self.synthetic_injected_at_pass = Some(ctx.cumulative_pass_nr());
        }
    }
}
