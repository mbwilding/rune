//! An embedded `LayerHost` drawing into a native window it doesn't own, by its raw handle, the
//! way an audio plugin's editor draws inside its host's window: here winit plays the host,
//! owning the window and the event loop, passing input on and asking for frames.
//!
//! cargo run -p rune --example embed_window

#![allow(unsafe_code)]

use rune::embed::LayerHost;
use rune::{AppSpec, Cx, El, TextStyle, col, oklch, text};
use std::sync::Arc;
use winit::application::ApplicationHandler;
use winit::event::{ElementState, MouseButton, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::raw_window_handle::{HasDisplayHandle, HasWindowHandle};
use winit::window::{Window, WindowId};

struct State {
    presses: u32,
}

fn view(s: &State, _: &mut Cx<State>) -> El {
    col().key("root").w_full().h_full().padding(24.0).gap(12.0).fill(oklch(0.18, 0.02, 265.0))
        .child(text("Embedded by raw window handle").font(TextStyle::new(20.0, 600.0)))
        .child(col().key("button").w(240.0).h(56.0).radius(12.0).center().fill(oklch(0.55, 0.15, 220.0))
            .child(text(format!("Pressed {} times", s.presses)).font(TextStyle::new(15.0, 500.0)))
            .on_press(|s: &mut State| s.presses += 1))
}

fn spec() -> AppSpec<State> {
    AppSpec::new("embed_window", (480.0, 320.0), || State { presses: 0 }, view)
}

#[derive(Default)]
struct Host {
    window: Option<Arc<Window>>,
    ui: Option<LayerHost<State>>,
    cursor: (f32, f32),
}

impl ApplicationHandler for Host {
    fn resumed(&mut self, el: &ActiveEventLoop) {
        let Ok(window) = el.create_window(Window::default_attributes().with_title("embed_window").with_inner_size(winit::dpi::LogicalSize::new(480.0, 320.0))) else { return el.exit() };
        let window = Arc::new(window);
        let scale = window.scale_factor() as f32;
        let size = window.inner_size().to_logical::<f32>(scale as f64);
        let (Ok(display), Ok(handle)) = (window.display_handle(), window.window_handle()) else { return el.exit() };
        let spec = spec();
        let state = (spec.init)();
        // SAFETY: the window outlives the host, which is dropped first, on this thread.
        match unsafe { LayerHost::from_window_handle(display.as_raw(), handle.as_raw(), &spec, state, (size.width, size.height), scale, true, Arc::new(|| {})) } {
            Ok(ui) => self.ui = Some(ui),
            Err(e) => {
                eprintln!("embed_window: {e}");
                return el.exit();
            }
        }
        self.window = Some(window);
        el.set_control_flow(ControlFlow::Poll);
    }

    fn window_event(&mut self, el: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        let (Some(ui), Some(window)) = (self.ui.as_mut(), self.window.as_ref()) else { return };
        let scale = window.scale_factor() as f32;
        match event {
            WindowEvent::CloseRequested => {
                self.ui = None;
                el.exit();
            }
            WindowEvent::Resized(px) => ui.resize((px.width as f32 / scale, px.height as f32 / scale), scale),
            WindowEvent::CursorMoved { position, .. } => {
                self.cursor = (position.x as f32 / scale, position.y as f32 / scale);
                ui.runtime_mut().pointer_move(self.cursor.0, self.cursor.1);
            }
            WindowEvent::MouseInput { state, button: MouseButton::Left, .. } => match state {
                ElementState::Pressed => ui.runtime_mut().pointer_down(self.cursor.0, self.cursor.1),
                ElementState::Released => ui.runtime_mut().pointer_up(self.cursor.0, self.cursor.1),
            },
            _ => {}
        }
    }

    fn about_to_wait(&mut self, _: &ActiveEventLoop) {
        if let Some(ui) = self.ui.as_mut() {
            ui.frame();
        }
        std::thread::sleep(std::time::Duration::from_millis(16));
    }
}

fn main() -> Result<(), winit::error::EventLoopError> {
    EventLoop::new()?.run_app(&mut Host::default())
}
