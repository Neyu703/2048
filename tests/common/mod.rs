//! Boards written as rows of values, 0 for an empty cell.
#![allow(dead_code)]

use rust_2048::app::App;
use rust_2048::game::{CELLS, Game, Tile};
use rust_2048::save;
use rust_2048::session::Session;

pub const STUCK: [u32; CELLS] = [2, 4, 2, 4, 4, 2, 4, 2, 2, 4, 2, 4, 4, 2, 4, 2];

pub fn board(values: [u32; CELLS]) -> Game {
  let mut game = Game::new(1, 1);
  game.next_id = 1;
  game.cells = values.map(|value| {
    (value > 0).then(|| {
      game.next_id += 1;
      Tile {
        id: game.next_id - 1,
        value,
      }
    })
  });
  game
}

pub fn values(game: &Game) -> [u32; CELLS] {
  game.cells.map(|cell| cell.map_or(0, |tile| tile.value))
}

pub fn session(values: [u32; CELLS]) -> Session {
  Session {
    game: board(values),
    previous: None,
    best: 0,
  }
}

/// An iPhone 14 Plus from the home screen, without its safe areas.
pub fn app(session: &Session) -> App {
  let mut app = App::new(Some(&save::encode(session)), 1);
  app.resize(428.0, 845.0);
  app
}
