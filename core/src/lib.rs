//! Conway's Game of Life for the Precursor app: a universe without edges, its
//! engines, its past, the camera and every screen. No Xous dependencies;
//! everything runs under `cargo test`, and draws into a one-bit picture.
//!
//! The rule is B3/S23: a dead cell with exactly 3 live neighbors is born, a live
//! cell with 2 or 3 stays, all others die.

pub mod away;
pub mod best;
pub mod calm;
pub mod census;
pub mod computer;
pub mod desk;
pub mod field;
pub mod files;
pub mod font;
pub mod glass;
pub mod grid;
pub mod hash;
pub mod hunt;
pub mod known;
pub mod library;
pub mod machines;
pub mod pack;
pub mod patterns;
pub mod picture;
pub mod program;
pub mod pulse;
pub mod puzzles;
pub mod rle;
pub mod say;
pub mod rule;
pub mod screens;
pub mod slide;
pub mod small;
pub mod sound;
pub mod starts;
pub mod universe;
pub mod view;
pub mod watch;
pub mod wire;
pub mod worlds;
