//! Shared Topcoat SSR UI components and flash-message helpers.

mod flash_message;
mod layout;

pub use flash_message::{FlashMessage, redirect_with_error, redirect_with_notice};
pub use layout::app_shell;
