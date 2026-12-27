//! The macOS integration (ADR 0001): one module per native feature, each with the face the app
//! calls. Windows' Win32 modules and the X11 dialog hints went with the platform support, so
//! there is no `cfg` left to choose between here.

pub mod admin;
pub mod application_picker;
pub mod clipboard_files;
pub mod clipboard_image;
pub mod colour_picker;
pub mod dialog_window;
pub mod drag_out;
pub mod dropfiles;
pub mod file_dialog;
pub mod file_icons;
pub mod gpu_loss;
pub mod key_label;
pub mod locale_format;
pub mod menu_bar;
pub mod native_window;
pub mod popup_menus;
pub mod shell_menu;
pub mod sound;
pub mod theme_picker;
