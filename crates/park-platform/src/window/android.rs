//! Android entry point: attaches winit's event loop to an `AndroidApp` from `android_main`.

use winit::event_loop::EventLoop;
use winit::platform::android::EventLoopBuilderExtAndroid;
use winit::platform::android::activity::AndroidApp;

use crate::Error;
use crate::game::{Config, Game};

/// Runs `game` inside an Android native activity started from `android_main`.
pub fn run_android<G: Game>(app: AndroidApp, config: Config, game: G) -> Result<(), Error> {
    let event_loop =
        EventLoop::builder().with_android_app(app).build().map_err(Error::EventLoop)?;
    super::run_event_loop(event_loop, config, game)
}
