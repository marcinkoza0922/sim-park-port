//! Native-DPI `egui` overlay rendered on top of the 8-bit framebuffer pass (`feature = "egui"`).
//!
//! Keeps all `egui-winit` and `egui-wgpu` wiring out of `window.rs` and away from `park-game`.

use winit::event::WindowEvent;
use winit::event_loop::ActiveEventLoop;
use winit::keyboard::{Key as WKey, NamedKey};
use winit::window::Window;

use crate::framebuffer::Size;
use crate::gpu::Gpu;

/// Result of feeding a `WindowEvent` to the overlay.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct OverlayEvent {
    /// True when the overlay consumed or owns this input and it must not reach `Game::event`.
    pub block_game: bool,
    /// True when `egui` needs a redraw because of this event.
    pub repaint: bool,
}

/// Output produced by [`Overlay::run`] and consumed by [`Overlay::render`] / [`Overlay::finish`].
pub(crate) struct PreparedOverlay {
    paint_jobs: Vec<egui::ClippedPrimitive>,
    textures_delta: egui::TexturesDelta,
    pixels_per_point: f32,
    platform_output: egui::PlatformOutput,
    has_shapes: bool,
    needs_repaint: bool,
}

impl PreparedOverlay {
    /// Discards any unapplied texture deltas cleanly when skipping presentation (e.g. quitting).
    pub(crate) fn discard(mut self) {
        self.textures_delta.clear();
    }
}

/// Summary returned after finishing an overlay frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct OverlayFinish {
    /// True when `egui` did not keep cursor ownership and the platform should re-apply the game's
    /// cursor (e.g. right after the overlay closes or the pointer leaves an overlay panel).
    pub restore_game_cursor: bool,
    /// True when `egui` requested an immediate repaint (e.g. multi-pass layout or animation).
    pub needs_repaint: bool,
    /// True when an `egui` text field currently has IME / soft-keyboard focus.
    pub wants_ime: bool,
}

/// Native-DPI `egui` state and GPU renderer paired with a window and surface format.
pub(crate) struct Overlay {
    egui_ctx: egui::Context,
    state: egui_winit::State,
    renderer: egui_wgpu::Renderer,
    format: wgpu::TextureFormat,
    /// Whether the overlay emitted shapes on the previous frame (so normal play with 0 shapes
    /// skips `handle_platform_output` and never interferes with the game's custom tool cursor).
    was_active: bool,
}

impl Overlay {
    pub(crate) fn new(
        window: &Window,
        device: &wgpu::Device,
        format: wgpu::TextureFormat,
        max_texture_side: u32,
    ) -> Self {
        let egui_ctx = egui::Context::default();
        #[expect(clippy::cast_possible_truncation, reason = "winit scale factor fits in f32")]
        let scale = window.scale_factor() as f32;
        let state = egui_winit::State::new(
            egui_ctx.clone(),
            egui::ViewportId::ROOT,
            window,
            Some(scale),
            window.theme(),
            usize::try_from(max_texture_side).ok(),
        );
        let renderer =
            egui_wgpu::Renderer::new(device, format, egui_wgpu::RendererOptions::default());
        Self { egui_ctx, state, renderer, format, was_active: false }
    }

    /// Keeps the `egui-wgpu` pipeline aligned with the active non-sRGB surface view format across
    /// suspend/resume and format changes without losing `egui::Context` state.
    pub(crate) fn sync_format(
        &mut self,
        device: &wgpu::Device,
        format: wgpu::TextureFormat,
        max_texture_side: u32,
    ) {
        if let Ok(max) = usize::try_from(max_texture_side) {
            self.state.set_max_texture_side(max);
        }
        if self.format != format {
            self.renderer =
                egui_wgpu::Renderer::new(device, format, egui_wgpu::RendererOptions::default());
            self.format = format;
            // Re-emit the font atlas and any cached images for the fresh GPU renderer.
            self.egui_ctx.set_fonts(egui::FontDefinitions::default());
            self.egui_ctx.forget_all_images();
        }
    }

    /// Processes a winit `WindowEvent` before the game sees it.
    pub(crate) fn on_window_event(&mut self, window: &Window, event: &WindowEvent) -> OverlayEvent {
        if matches!(event, WindowEvent::RedrawRequested) {
            return OverlayEvent { block_game: false, repaint: false };
        }
        let response = self.state.on_window_event(window, event);
        let block_game = should_block_game(
            classify_event(event),
            response.consumed,
            self.egui_ctx.egui_wants_pointer_input(),
            self.egui_ctx.egui_wants_keyboard_input(),
        );
        OverlayEvent { block_game, repaint: response.repaint }
    }

    /// Runs `build_ui` for one frame and tessellates any shapes.
    pub(crate) fn run(
        &mut self,
        window: &Window,
        mut build_ui: impl FnMut(&egui::Context),
    ) -> PreparedOverlay {
        let raw_input = self.state.take_egui_input(window);
        let full_output = self.egui_ctx.run_pass(raw_input, |ui| build_ui(ui));
        let has_shapes = !full_output.shapes.is_empty();
        let needs_repaint = full_output
            .viewport_output
            .get(&egui::ViewportId::ROOT)
            .is_some_and(|v| v.repaint_delay.is_zero());
        let paint_jobs = if has_shapes {
            self.egui_ctx.tessellate(full_output.shapes, full_output.pixels_per_point)
        } else {
            Vec::new()
        };
        PreparedOverlay {
            paint_jobs,
            textures_delta: full_output.textures_delta,
            pixels_per_point: full_output.pixels_per_point,
            platform_output: full_output.platform_output,
            has_shapes,
            needs_repaint,
        }
    }

    /// Uploads any texture/buffer deltas and, when shapes were emitted, records a second render
    /// pass over `target` with `LoadOp::Load`. Returns any extra command buffers to submit before
    /// `encoder`.
    pub(crate) fn render(
        &mut self,
        gpu: &Gpu,
        target_size: Size,
        encoder: &mut wgpu::CommandEncoder,
        target: &wgpu::TextureView,
        prepared: &mut PreparedOverlay,
    ) -> Vec<wgpu::CommandBuffer> {
        #[expect(
            clippy::iter_over_hash_type,
            reason = "egui::TexturesDelta stores independent GPU texture uploads in a HashMap"
        )]
        for (id, deltas) in prepared.textures_delta.set.drain() {
            for delta in deltas {
                self.renderer.update_texture(&gpu.device, &gpu.queue, id, &delta);
            }
        }
        if prepared.paint_jobs.is_empty() || target_size.is_empty() {
            return Vec::new();
        }
        let screen = egui_wgpu::ScreenDescriptor {
            size_in_pixels: [target_size.width, target_size.height],
            pixels_per_point: prepared.pixels_per_point,
        };
        let extra = self.renderer.update_buffers(
            &gpu.device,
            &gpu.queue,
            encoder,
            &prepared.paint_jobs,
            &screen,
        );
        let pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("egui"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: target,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        self.renderer.render(&mut pass.forget_lifetime(), &prepared.paint_jobs, &screen);
        extra
    }

    /// Frees retired textures and applies platform output (cursor/IME) after queue submission.
    pub(crate) fn finish(
        &mut self,
        window: &Window,
        event_loop: &ActiveEventLoop,
        mut prepared: PreparedOverlay,
    ) -> OverlayFinish {
        #[expect(
            clippy::iter_over_hash_type,
            reason = "egui::TexturesDelta stores independent retired GPU texture IDs in a HashSet"
        )]
        for id in prepared.textures_delta.free.drain() {
            self.renderer.free_texture(&id);
        }
        prepared.textures_delta.clear();
        let wants_ime = prepared.has_shapes && prepared.platform_output.ime.is_some();
        let mut restore_game_cursor = false;
        if prepared.has_shapes || self.was_active {
            self.state.handle_platform_output_with_event_loop(
                window,
                event_loop,
                prepared.platform_output,
            );
            let egui_owns_cursor = prepared.has_shapes && self.egui_ctx.egui_wants_pointer_input();
            if !egui_owns_cursor {
                restore_game_cursor = true;
            }
        }
        self.was_active = prepared.has_shapes;
        OverlayFinish { restore_game_cursor, needs_repaint: prepared.needs_repaint, wants_ime }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum EventKind {
    Lifecycle,
    Pointer,
    Keyboard,
    Other,
}

fn classify_event(event: &WindowEvent) -> EventKind {
    match event {
        WindowEvent::CloseRequested
        | WindowEvent::Resized(_)
        | WindowEvent::Focused(_)
        | WindowEvent::RedrawRequested
        | WindowEvent::ModifiersChanged(_)
        | WindowEvent::CursorLeft { .. } => EventKind::Lifecycle,
        WindowEvent::CursorMoved { .. }
        | WindowEvent::MouseInput { .. }
        | WindowEvent::MouseWheel { .. }
        | WindowEvent::Touch(_) => EventKind::Pointer,
        WindowEvent::KeyboardInput { event, .. }
            if matches!(
                event.logical_key,
                WKey::Named(NamedKey::GoBack | NamedKey::BrowserBack)
            ) =>
        {
            EventKind::Lifecycle
        }
        WindowEvent::KeyboardInput { .. } | WindowEvent::Ime(_) => EventKind::Keyboard,
        _ => EventKind::Other,
    }
}

fn should_block_game(
    kind: EventKind,
    consumed: bool,
    wants_pointer: bool,
    wants_keyboard: bool,
) -> bool {
    match kind {
        EventKind::Lifecycle | EventKind::Other => false,
        EventKind::Pointer => consumed || wants_pointer,
        EventKind::Keyboard => consumed || wants_keyboard,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lifecycle_events_are_never_blocked_by_overlay() {
        assert!(!should_block_game(EventKind::Lifecycle, true, true, true));
        assert!(!should_block_game(EventKind::Other, true, true, true));
    }

    #[test]
    fn pointer_and_keyboard_events_follow_overlay_ownership() {
        assert!(!should_block_game(EventKind::Pointer, false, false, true));
        assert!(should_block_game(EventKind::Pointer, true, false, false));
        assert!(should_block_game(EventKind::Pointer, false, true, false));

        assert!(!should_block_game(EventKind::Keyboard, false, true, false));
        assert!(should_block_game(EventKind::Keyboard, true, false, false));
        assert!(should_block_game(EventKind::Keyboard, false, false, true));
    }

    #[test]
    fn classify_event_routes_lifecycle_vs_input() {
        assert_eq!(classify_event(&WindowEvent::CloseRequested), EventKind::Lifecycle);
        assert_eq!(classify_event(&WindowEvent::Focused(false)), EventKind::Lifecycle);
        assert_eq!(
            classify_event(&WindowEvent::Resized(winit::dpi::PhysicalSize::new(640, 480))),
            EventKind::Lifecycle
        );
    }
}
