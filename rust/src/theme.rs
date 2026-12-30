//! Palette: a warm near-black stage and a tile ramp from bone over rust to patina.

pub type Rgb = u32;

pub const STAGE: Rgb = 0x14110f;
pub const PANEL: Rgb = 0x28211d;
pub const PANEL_HOVER: Rgb = 0x382f29;
pub const PANEL_PRESSED: Rgb = 0x483c35;
pub const EMPTY_CELL: Rgb = 0x392f2a;
pub const TEXT: Rgb = 0xf4ece4;
pub const TEXT_MUTED: Rgb = 0xb9a99c;
/// Label of a button that does nothing at the moment.
pub const DISABLED_INK: Rgb = 0x8a7b70;
pub const DARK_INK: Rgb = 0x1a0f08;
pub const LIGHT_INK: Rgb = 0xfff7f0;
pub const WORDMARK: Rgb = 0xd9622b;
pub const WORDMARK_ACTIVE: Rgb = 0xf08a55;
pub const ACCENT: Rgb = 0xb7410e;
pub const ACCENT_HOVER: Rgb = 0xc24a15;
pub const ACCENT_PRESSED: Rgb = 0x96340a;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TileColours {
  pub fill: Rgb,
  pub ink: Rgb,
  /// Edge of the dark tiles, which would otherwise melt into the board.
  pub rim: Rgb,
}

const fn colours(fill: Rgb, ink: Rgb, rim: Rgb) -> TileColours {
  TileColours { fill, ink, rim }
}

/// By exponent, from 2 upwards. Past 2048 the metal turns to patina, sea, night and at last gold.
const TILES: [TileColours; 20] = [
  colours(0xefe6dc, DARK_INK, 0xefe6dc),
  colours(0xe9d0b4, DARK_INK, 0xe9d0b4),
  colours(0xf0b27a, DARK_INK, 0xf0b27a),
  colours(0xea9350, DARK_INK, 0xea9350),
  colours(0xde7430, DARK_INK, 0xde7430),
  colours(0xb7410e, LIGHT_INK, 0xb7410e),
  colours(0x98350c, LIGHT_INK, 0xc4602f),
  colours(0x7a2b10, LIGHT_INK, 0xbd5c36),
  colours(0x5e2313, LIGHT_INK, 0xb5583c),
  colours(0x451c14, LIGHT_INK, 0xb05646),
  colours(0x5fc2a8, DARK_INK, 0xa5e6d4),
  colours(0x8fd9c4, DARK_INK, 0xc9f2e6),
  colours(0x5cb8d6, DARK_INK, 0xa9def0),
  colours(0x2a7a9c, LIGHT_INK, 0x5cb8d6),
  colours(0x2b5a94, LIGHT_INK, 0x6b9ad6),
  colours(0x43408c, LIGHT_INK, 0x8481d0),
  colours(0x5f3580, LIGHT_INK, 0xa678ca),
  colours(0x86306c, LIGHT_INK, 0xcb72b0),
  colours(0xe8b93c, DARK_INK, 0xffe29a),
  colours(0xffe29a, DARK_INK, 0xe8b93c),
];

pub fn tile_colours(value: u32) -> TileColours {
  let step = value.max(2).trailing_zeros() as usize - 1;
  TILES[step.min(TILES.len() - 1)]
}

pub fn css(colour: Rgb) -> String {
  format!("#{colour:06x}")
}
