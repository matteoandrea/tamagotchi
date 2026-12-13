//! O amuleto sem hardware: gestos, páginas, reações, estado. Roda igual no simulador e no relógio.
//!
//! ```text
//!  firmware / simulador ── Event ──▶ Amulet ──▶ Action ── (vibrar, enviar, gravar, apagar tela)
//!        ▲                              │
//!        └────── draw(display) ◀────────┘      (a lógica `App` + o desenho `Scene`/páginas)
//! ```

mod amulet;
mod app;
mod clock;
pub mod daypart;
mod fx;
mod gesture;
pub mod layout;
pub mod net;
mod pages;
pub mod keyboard;
pub mod settings;
mod settings_draw;
pub mod settings_ui;
pub mod state;
pub mod wifi;

pub use amulet::Amulet;
pub use app::{Action, App, Battery, Event, Haptic, MESSAGE_CARD_TIME, PUBLISH_DEBOUNCE, Page, SCREEN_TIMEOUT, Toast};
pub use clock::Clock;
pub use gesture::{Direction, Gesture, Recognizer};
pub use layout::Slider;
pub use settings::{HapticMode, Settings};
pub use wifi::{AccessPoint, SysInfo, WifiState, WifiStatus};
