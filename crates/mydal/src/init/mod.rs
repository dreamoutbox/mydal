//! Interactive `mydal init` configuration wizard and pure answer application.

mod dropbox_auth_choice;
mod init_answers;
mod save_location;
mod wizard;

#[cfg(test)]
mod init_answers_test;

pub use dropbox_auth_choice::DropboxAuthChoice;
pub use init_answers::{InitAnswers, apply_init_answers, is_secret_config_file};
pub use save_location::SaveLocation;
pub use wizard::run_init_wizard;
