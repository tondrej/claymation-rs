//! The films that come with the kit.

use crate::stage::Film;

mod ball;
mod balloon_hill;
mod breakfast;
mod bunny;
mod clay_letters;
pub mod lily_pond;
mod snail_log;
mod starter;

pub const FILMS: [Film; 8] = [starter::FILM, ball::FILM, bunny::FILM, clay_letters::FILM, breakfast::FILM, balloon_hill::FILM, snail_log::FILM, lily_pond::FILM];

pub fn find(name: &str) -> Option<&'static Film> {
    // By its file, too, as the scenes used to be named.
    let name = name.rsplit(['/', '\\']).next().unwrap_or(name);
    let name = name.split('.').next().unwrap_or(name).replace('_', "-");
    FILMS.iter().find(|f| f.name == name)
}
