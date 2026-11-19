//! The desktop simulator (feature `windowed`): duo-wc in a window on a Linux
//! desktop, the two panels side by side with the hinge between them, the
//! mouse as a finger. Not part of the phone build; not tested on a phone.

pub mod layout;
pub mod window;

use smithay::backend::renderer::gles::GlesRenderer;
use smithay::backend::winit::WinitGraphicsBackend;

/// The simulator's state, in [`crate::state::DuoWc::sim`].
pub struct Sim {
    /// The window and its renderer.
    pub backend: WinitGraphicsBackend<GlesRenderer>,
    /// Where the panels are in the window.
    pub layout: layout::WindowLayout,
}

impl Sim {
    /// A simulator with both panels lit.
    pub fn new(backend: WinitGraphicsBackend<GlesRenderer>, layout: layout::WindowLayout) -> Self {
        Self { backend, layout }
    }
}
