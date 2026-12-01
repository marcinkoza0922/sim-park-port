//! The windowed runtime: winit's event loop and app lifecycle, presenting through a wgpu
//! surface.
//!
//! Lifecycle (the Android model, which desktops are a simple case of): the GPU device is
//! created on the first `resumed`, the surface on every `resumed`, and the surface is dropped
//! on `suspended`. The window, device, framebuffer and game state survive suspension.

mod android;
mod cursor;
mod keys;
mod surface;
mod wait;

use std::sync::Arc;
use std::time::{Duration, Instant};

use winit::application::ApplicationHandler;
use winit::dpi::PhysicalSize;
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::window::{Fullscreen, Window, WindowId};

#[cfg(target_os = "android")]
pub use self::android::run_android;
use self::cursor::CursorCache;
use self::surface::{Acquired, WindowSurface};
use self::wait::{WaitAction, next_wait_action};
use crate::Error;
use crate::framebuffer::{Framebuffer, Palette, Size};
use crate::game::{Config, Context, Game};
use crate::gpu::{Gpu, Renderer};
use crate::input::{Event, Modifiers};
#[cfg(feature = "egui")]
use crate::overlay::Overlay;
use crate::pacing::{FramePacer, Pacing};
use crate::scaling::Viewport;

/// Opens a window and runs `game` until it quits or the window is closed.
pub fn run<G: Game>(config: Config, game: G) -> Result<(), Error> {
    let event_loop = EventLoop::new().map_err(Error::EventLoop)?;
    run_event_loop(event_loop, config, game, android::PlatformBridge::default())
}

fn run_event_loop<G: Game>(
    event_loop: EventLoop<()>,
    config: Config,
    game: G,
    bridge: android::PlatformBridge,
) -> Result<(), Error> {
    event_loop.set_control_flow(ControlFlow::Wait);
    let instance = Gpu::instance(Some(Box::new(event_loop.owned_display_handle())));
    let mut app = App::new(config, game, instance, bridge);
    event_loop.run_app(&mut app).map_err(Error::EventLoop)?;
    app.error.map_or(Ok(()), Err)
}

struct App<G> {
    config: Config,
    game: G,
    ctx: Context,
    instance: wgpu::Instance,
    gpu: Option<Gpu>,
    renderer: Option<(Renderer, wgpu::TextureFormat)>,
    #[cfg(feature = "egui")]
    overlay: Option<Overlay>,
    window: Option<Arc<Window>>,
    surface: Option<WindowSurface>,
    fb: Framebuffer,
    palette: Palette,
    pacer: FramePacer,
    last_frame: Option<Instant>,
    cursor: Option<(f64, f64)>,
    cursors: CursorCache,
    applied_fullscreen: bool,
    redraw_pending: bool,
    modifiers: Modifiers,
    suspended: bool,
    bridge: android::PlatformBridge,
    error: Option<Error>,
}

impl<G: Game> App<G> {
    fn new(
        config: Config,
        game: G,
        instance: wgpu::Instance,
        bridge: android::PlatformBridge,
    ) -> Self {
        Self {
            ctx: Context::from_config(&config),
            fb: Framebuffer::new(config.framebuffer),
            pacer: FramePacer::new(config.pacing, config.max_ticks_per_frame),
            applied_fullscreen: config.fullscreen,
            config,
            game,
            instance,
            gpu: None,
            renderer: None,
            #[cfg(feature = "egui")]
            overlay: None,
            window: None,
            surface: None,
            palette: Palette::default(),
            last_frame: None,
            cursor: None,
            cursors: CursorCache::new(),
            redraw_pending: false,
            modifiers: Modifiers::default(),
            suspended: false,
            bridge,
            error: None,
        }
    }

    fn fail(&mut self, event_loop: &ActiveEventLoop, error: Error) {
        log::error!("{error}");
        self.error.get_or_insert(error);
        event_loop.exit();
    }

    fn send(&mut self, event_loop: &ActiveEventLoop, event: &Event) {
        self.game.event(event, &mut self.ctx);
        self.sync_window_actions(event_loop);
        if self.ctx.quit_requested() {
            event_loop.exit();
        }
    }

    /// Applies any cursor, fullscreen, scaling or minimize changes queued on `self.ctx`.
    fn sync_window_actions(&mut self, event_loop: &ActiveEventLoop) {
        if self.ctx.take_minimize()
            && let Some(window) = &self.window
        {
            window.set_minimized(true);
        }
        self.sync_cursor(event_loop);
        self.sync_fullscreen();
        if self.ctx.take_scaling_mode_changed() {
            self.redraw_pending = true;
        }
        if let Some(show) = self.ctx.take_soft_keyboard() {
            self.bridge.set_game_ime(show);
        }
    }

    fn sync_display_metrics(&mut self, window: &Window, size: Size) {
        #[expect(clippy::cast_possible_truncation, reason = "winit scale factor fits in f32")]
        self.ctx.set_scale_factor(window.scale_factor() as f32);
        self.ctx.set_safe_insets(self.bridge.safe_insets(size));
    }

    fn sync_fullscreen(&mut self) {
        let Some(window) = &self.window else { return };
        let desired = self.ctx.fullscreen();
        if self.applied_fullscreen == desired {
            return;
        }
        window.set_fullscreen(desired.then_some(Fullscreen::Borderless(None)));
        self.applied_fullscreen = desired;
        self.redraw_pending = true;
    }

    fn sync_pacing(&mut self) {
        let was_paused = matches!(self.pacer.pacing(), Pacing::Fixed { .. })
            && self.pacer.pacing().tick_length().is_none();
        let new_pacing = self.ctx.pacing();
        self.pacer.set_pacing(new_pacing);
        if was_paused && new_pacing.tick_length().is_some() {
            self.pacer.reset();
            self.last_frame = None;
        }
    }

    fn send_input(&mut self, event_loop: &ActiveEventLoop, event: &Event) {
        if self.is_paused() {
            self.redraw_pending = true;
        }
        self.send(event_loop, event);
    }

    fn is_paused(&self) -> bool {
        matches!(self.ctx.pacing(), Pacing::Fixed { .. })
            && self.ctx.pacing().tick_length().is_none()
    }

    fn sync_cursor(&mut self, event_loop: &ActiveEventLoop) {
        if let Some(window) = &self.window {
            self.cursors.sync(window, event_loop, self.ctx.cursor());
        }
    }

    fn create_window(&mut self, event_loop: &ActiveEventLoop) -> Result<Arc<Window>, Error> {
        let scale = self.config.window_scale.max(1);
        let fb = self.config.framebuffer;
        let fullscreen = self.ctx.fullscreen();
        let mut attributes = Window::default_attributes()
            .with_title(self.config.title.clone())
            .with_inner_size(PhysicalSize::new(fb.width * scale, fb.height * scale))
            .with_resizable(self.config.resizable);
        if fullscreen {
            attributes = attributes.with_fullscreen(Some(Fullscreen::Borderless(None)));
        }
        let window = Arc::new(event_loop.create_window(attributes).map_err(Error::Window)?);
        self.applied_fullscreen = fullscreen;
        Ok(window)
    }

    /// Creates the surface (and on first use the device and pipeline) for the window.
    fn create_surface(&mut self, window: &Arc<Window>) -> Result<(), Error> {
        let surface =
            self.instance.create_surface(Arc::clone(window)).map_err(Error::CreateSurface)?;
        if self.gpu.is_none() {
            let gpu = Gpu::new(&self.instance, Some(&surface))?;
            log::info!("GPU adapter: {}", gpu.describe());
            self.gpu = Some(gpu);
        }
        let Some(gpu) = &self.gpu else { return Ok(()) };
        let surface = WindowSurface::new(surface, window, gpu, self.config.vsync)?;
        let format = surface.view_format();
        if self.renderer.as_ref().is_none_or(|(_, f)| *f != format) {
            self.renderer = Some((Renderer::new(&gpu.device, format), format));
        }
        #[cfg(feature = "egui")]
        match &mut self.overlay {
            Some(overlay) => overlay.sync_format(&gpu.device, format, gpu.max_texture_side()),
            None => {
                self.overlay =
                    Some(Overlay::new(window, &gpu.device, format, gpu.max_texture_side()));
            }
        }
        let surface_size = surface.size();
        self.ctx.set_window_size(Some(surface_size));
        self.sync_display_metrics(window, surface_size);
        self.surface = Some(surface);
        Ok(())
    }

    fn viewport(&self) -> Option<Viewport> {
        self.surface
            .as_ref()
            .map(|s| Viewport::fit_with(self.fb.size(), s.size(), self.ctx.scaling_mode()))
    }

    fn pointer_event(&self, (x, y): (f64, f64)) -> Option<Event> {
        let viewport = self.viewport()?;
        let pos = viewport.to_logical(x, y);
        Some(Event::PointerMoved { pos, inside: viewport.contains(pos) })
    }

    fn frame(&mut self, event_loop: &ActiveEventLoop) {
        self.redraw_pending = false;
        self.sync_pacing();
        let now = Instant::now();
        let elapsed = self.last_frame.map_or(Duration::ZERO, |t| now - t);
        self.last_frame = Some(now);
        for _ in 0..self.pacer.advance(elapsed) {
            self.game.update(&mut self.ctx);
        }
        self.sync_window_actions(event_loop);
        self.game.draw(&mut self.fb, &mut self.palette);
        if self.ctx.quit_requested() {
            event_loop.exit();
            return;
        }
        let (acquired, target_size, view_format) = {
            let (Some(gpu), Some(surface)) = (&self.gpu, &mut self.surface) else { return };
            let max = gpu.max_texture_side();
            if self.fb.width() > max || self.fb.height() > max {
                let error = Error::TooLarge { size: self.fb.size(), max };
                self.fail(event_loop, error);
                return;
            }
            (surface.acquire(gpu), surface.size(), surface.view_format())
        };
        match acquired {
            Acquired::Frame(frame) => {
                #[cfg(feature = "egui")]
                let mut prepared =
                    if let (Some(overlay), Some(window)) = (&mut self.overlay, &self.window) {
                        let prep = overlay.run(window, |ui| self.game.overlay(ui, &mut self.ctx));
                        self.sync_window_actions(event_loop);
                        if self.ctx.quit_requested() {
                            prep.discard();
                            event_loop.exit();
                            return;
                        }
                        Some(prep)
                    } else {
                        None
                    };
                let (Some(gpu), Some((renderer, _))) = (&self.gpu, &mut self.renderer) else {
                    #[cfg(feature = "egui")]
                    if let Some(prep) = prepared {
                        prep.discard();
                    }
                    return;
                };
                let viewport =
                    Viewport::fit_with(self.fb.size(), target_size, self.ctx.scaling_mode());
                renderer.upload(
                    &gpu.device,
                    &gpu.queue,
                    &self.fb,
                    &self.palette,
                    &viewport,
                    self.config.border,
                );
                let view = frame.texture.create_view(&wgpu::TextureViewDescriptor {
                    format: Some(view_format),
                    ..Default::default()
                });
                let mut encoder =
                    gpu.device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
                renderer.draw(&mut encoder, &view);
                #[cfg(feature = "egui")]
                let extra = match (&mut self.overlay, &mut prepared) {
                    (Some(ov), Some(p)) => ov.render(gpu, target_size, &mut encoder, &view, p),
                    _ => Vec::new(),
                };
                #[cfg(feature = "egui")]
                gpu.queue.submit(extra.into_iter().chain(std::iter::once(encoder.finish())));
                #[cfg(not(feature = "egui"))]
                gpu.queue.submit([encoder.finish()]);
                if let Some(window) = &self.window {
                    window.pre_present_notify();
                }
                gpu.queue.present(frame);
                #[cfg(feature = "egui")]
                if let (Some(ov), Some(w), Some(p)) = (&mut self.overlay, &self.window, prepared) {
                    let done = ov.finish(w, event_loop, p);
                    self.redraw_pending |= done.needs_repaint;
                    self.bridge.sync_overlay_ime(done.wants_ime);
                    if done.restore_game_cursor {
                        self.cursors.invalidate();
                        self.sync_cursor(event_loop);
                    }
                }
            }
            Acquired::Skip => {}
            Acquired::Lost => {
                log::warn!("surface lost; recreating it");
                self.surface = None;
                if let Some(window) = self.window.clone()
                    && let Err(e) = self.create_surface(&window)
                {
                    self.fail(event_loop, e);
                }
            }
        }
    }
}

impl<G: Game> ApplicationHandler for App<G> {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        let window = match self.window.clone() {
            Some(window) => window,
            None => match self.create_window(event_loop) {
                Ok(window) => {
                    self.window = Some(Arc::clone(&window));
                    window
                }
                Err(e) => return self.fail(event_loop, e),
            },
        };
        if let Err(e) = self.create_surface(&window) {
            return self.fail(event_loop, e);
        }
        self.last_frame = None;
        self.pacer.reset();
        if self.suspended {
            self.suspended = false;
            self.send(event_loop, &Event::Resumed);
        }
        self.sync_window_actions(event_loop);
        window.request_redraw();
    }

    fn suspended(&mut self, event_loop: &ActiveEventLoop) {
        self.suspended = true;
        self.surface = None;
        self.ctx.set_window_size(None);
        self.send(event_loop, &Event::Suspended);
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        #[cfg(feature = "egui")]
        let block_game = if let (Some(overlay), Some(window)) = (&mut self.overlay, &self.window) {
            let res = overlay.on_window_event(window, &event);
            self.redraw_pending |= res.repaint;
            res.block_game
        } else {
            false
        };
        #[cfg(not(feature = "egui"))]
        let block_game = false;

        match event {
            WindowEvent::CloseRequested => {
                self.send(event_loop, &Event::CloseRequested);
                if self.config.exit_on_close {
                    event_loop.exit();
                }
            }
            WindowEvent::Resized(size) => {
                let size = Size::new(size.width, size.height);
                if let (Some(gpu), Some(surface)) = (&self.gpu, &mut self.surface) {
                    surface.resize(gpu, size);
                    self.ctx.set_window_size(Some(surface.size()));
                }
                if let Some(window) = self.window.clone() {
                    self.sync_display_metrics(&window, size);
                }
                self.redraw_pending = true;
                self.send(event_loop, &Event::Resized(size));
            }
            WindowEvent::ScaleFactorChanged { scale_factor, .. } => {
                #[expect(clippy::cast_possible_truncation, reason = "scale factor fits in f32")]
                self.ctx.set_scale_factor(scale_factor as f32);
                self.redraw_pending = true;
            }
            WindowEvent::RedrawRequested => self.frame(event_loop),
            WindowEvent::CursorMoved { position, .. } => {
                self.cursor = Some((position.x, position.y));
                if !block_game && let Some(event) = self.pointer_event((position.x, position.y)) {
                    self.send_input(event_loop, &event);
                }
            }
            WindowEvent::CursorLeft { .. } => {
                self.cursor = None;
                self.send_input(event_loop, &Event::PointerLeft);
            }
            WindowEvent::MouseInput { state, button, .. } if !block_game => {
                let pos = self.cursor.and_then(|c| self.pointer_event(c));
                if let Some(Event::PointerMoved { pos, .. }) = pos {
                    let button = keys::mouse_button(button);
                    let pressed = state.is_pressed();
                    self.send_input(event_loop, &Event::PointerButton { pos, button, pressed });
                }
            }
            WindowEvent::MouseWheel { delta, .. } if !block_game => {
                let (x, y) = keys::wheel(delta);
                self.send_input(event_loop, &Event::Wheel { x, y });
            }
            WindowEvent::Touch(touch) if !block_game => {
                if let Some(viewport) = self.viewport() {
                    let pos = viewport.to_logical(touch.location.x, touch.location.y);
                    let phase = keys::touch_phase(touch.phase);
                    self.send_input(event_loop, &Event::Touch { id: touch.id, phase, pos });
                }
            }
            WindowEvent::ModifiersChanged(m) => self.modifiers = keys::modifiers(m.state()),
            WindowEvent::KeyboardInput { event, is_synthetic: false, .. } if !block_game => {
                let event = keys::key_event(&event, self.modifiers);
                self.send_input(event_loop, &Event::Key(event));
            }
            WindowEvent::Ime(winit::event::Ime::Commit(text)) if !block_game => {
                if !text.is_empty() {
                    self.send_input(event_loop, &Event::ImeCommit(text));
                }
            }
            WindowEvent::Focused(focused) => self.send_input(event_loop, &Event::Focus(focused)),
            _ => {}
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        self.sync_pacing();
        match next_wait_action(
            self.config.vsync,
            self.surface.is_some(),
            self.redraw_pending,
            &self.pacer,
            self.last_frame,
            Instant::now(),
        ) {
            WaitAction::Idle => {
                event_loop.set_control_flow(ControlFlow::Wait);
            }
            WaitAction::RedrawNow => {
                self.redraw_pending = false;
                event_loop.set_control_flow(ControlFlow::Wait);
                if let Some(window) = &self.window {
                    window.request_redraw();
                }
            }
            WaitAction::WaitUntil(deadline) => {
                event_loop.set_control_flow(ControlFlow::WaitUntil(deadline));
            }
        }
    }
}
