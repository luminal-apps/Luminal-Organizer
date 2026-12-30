//! Tasks, their storage and the translations. No UI and no platform code.
pub mod i18n;
pub mod model;
pub mod store;

pub use i18n::{Lang, Msg};
pub use model::{Deleted, Document, Group, Item, Moved, Removed, Restored, Settings, Status, Task, ThemeId};
