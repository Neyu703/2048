//! Boards written as rows of values, 0 for an empty cell.
#![allow(dead_code)]

use std::collections::BTreeMap;

use rust_2048::app::App;
use rust_2048::game::{Game, SIDE, Tile};

pub const CELLS: usize = SIDE * SIDE;
use rust_2048::save;
use rust_2048::session::Session;

pub const STUCK: [u32; CELLS] = [2, 4, 2, 4, 4, 2, 4, 2, 2, 4, 2, 4, 4, 2, 4, 2];

pub fn board(values: [u32; CELLS]) -> Game {
  let mut game = Game::new(SIDE, 1, 1);
  game.next_id = 1;
  for (cell, value) in game.cells.iter_mut().zip(values) {
    *cell = (value > 0).then_some(Tile {
      id: game.next_id,
      value,
    });
    game.next_id += 1;
  }
  game
}

pub fn values(game: &Game) -> Vec<u32> {
  let value = |cell: &Option<Tile>| cell.map_or(0, |tile| tile.value);
  game.cells.iter().map(value).collect()
}

pub fn session(values: [u32; CELLS]) -> Session {
  Session {
    game: board(values),
    previous: None,
    best: BTreeMap::new(),
    figures: false,
  }
}

/// An iPhone 14 Plus from the home screen, without its safe areas.
pub fn app(session: &Session) -> App {
  let mut app = App::new(Some(&save::encode(session)), 1);
  app.resize(428.0, 845.0);
  app
}
