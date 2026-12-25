//! Esger-2.5: a small model that turns a request and a list of on-screen controls into actions.
//! Everything is here, in plain Rust with no dependencies: the data, the training, and the running.

pub mod actions;
pub mod brain;
pub mod commands;
pub mod data;
pub mod evaluate;
pub mod eyes;
pub mod eyes_train;
pub mod font;
pub mod icon_templates;
pub mod icons;
pub mod implied;
pub mod json;
pub mod kernel;
pub mod meaning;
pub mod meaning_train;
pub mod net;
pub mod screen;
pub mod skills;
pub mod text;
pub mod train;
