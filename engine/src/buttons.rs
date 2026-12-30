//! 絵の中に英字が描かれているボタン。
//!
//! ワークオーダーの条件の行にある Type / Mat / Adj のボタン（interface_bits_work_orders.png）と、採掘の道具の
//! ALL / AUTO のボタン（interface_bits.png）は、文字列ではなく画像なので、文字を描く関数には出てこない。ゲームの画像は書き換えず、組み立て終わった画面のタイルの表から
//! ボタンを探し、枠の内側を地の色で塗って日本語を重ねる。
//!
//! 画像のタイル番号は gps の中の表から読む。表の並びが見込みと違うとき（ゲームの更新で場所が動いた、
//! 文字だけの表示にしている など）は何もしない（英語の絵のまま）。

use crate::{df, offsets, screen};

/// ボタン1つの大きさ（タイル）
const COLS: i32 = 4;
const ROWS: i32 = 3;

/// 番号の表が続けて置いてあるボタンのひと組
struct Sheet {
  /// gps の中の、タイル番号の表の場所
  field: &'static str,
  /// 表の並び順に、重ねる訳と文字の明るさ
  labels: &'static [(&'static str, u8)],
}

const SHEETS: [Sheet; 2] = [
  // WORK_ORDERS_CHANGE_TYPE / _MAT / _ADJ
  Sheet {
    field: "gps.texpos_work_order_buttons",
    labels: &[("種類", 255), ("素材", 255), ("特性", 255)],
  },
  // BUTTON_DIG_MODE_ALL_ACTIVE / _ALL_INACTIVE / _AUTO_ACTIVE / _AUTO_INACTIVE（画像の中の並びとは順が違う）。
  // 選んでいるほうの緑の枠は画像のものがそのまま残る。選んでいないほうは、元の絵と同じく文字を暗くする
  Sheet {
    field: "gps.texpos_dig_mode_buttons",
    labels: &[("全部", 255), ("全部", DIM), ("自動", 255), ("自動", DIM)],
  },
];
const DIM: u8 = 128;

#[static_init::dynamic]
pub static mut BUTTONS: Buttons = Buttons::default();

#[derive(Default)]
pub struct Buttons {
  found: [Option<Found>; SHEETS.len()],
}

struct Found {
  /// ボタンごとの、左上のタイル番号
  first: Vec<u32>,
  /// 1段下のタイルまでの番号の差
  stride: u32,
  /// 枠の内側の地の色
  back: df::common::Color,
}

impl Buttons {
  /// 画面の作り直しでタイル番号が変わるので、読み直させる
  pub fn reset(&mut self) {
    self.found = Default::default();
  }

  /// 画面が組み立て直された回に、文字の層を出す前に呼ぶ。見えているボタンに訳を重ねる
  pub fn overlay(&mut self, gps: usize) {
    for (sheet, found) in SHEETS.iter().zip(&mut self.found) {
      if found.is_none() {
        *found = Found::read(gps, sheet);
      }
    }
    if self.found.iter().all(Option::is_none) {
      return;
    }
    let Some(offset) = offsets::FIELDS.get("gps.screentexpos_interface").filter(|offset| **offset != 0) else {
      return;
    };
    let dim = df::gps::borrow_dim(gps);
    let tiles = unsafe { ((gps + offset) as *const *const u32).read() };
    if tiles.is_null() || dim.x < COLS || dim.y < ROWS {
      return;
    }
    // 画面の表は縦の列ごとに並んでいる
    let tiles = unsafe { std::slice::from_raw_parts(tiles, (dim.x * dim.y) as usize) };
    for (i, tile) in tiles.iter().enumerate() {
      let hit = SHEETS.iter().zip(&self.found).find_map(|(sheet, found)| {
        let found = found.as_ref()?;
        let button = found.first.iter().position(|first| first == tile)?;
        Some((&sheet.labels[button], found))
      });
      let Some((label, found)) = hit else {
        continue;
      };
      let (x, y) = (i as i32 / dim.y, i as i32 % dim.y);
      if x + COLS > dim.x || y + ROWS > dim.y {
        continue;
      }
      // ほかの窓に一部を隠されているときは重ねない
      let whole = (0..COLS).all(|col| {
        (0..ROWS).all(|row| tiles[((x + col) * dim.y + y + row) as usize] == tile + col as u32 + row as u32 * found.stride)
      });
      if whole {
        draw(label, x, y, &found.back);
      }
    }
  }
}

fn draw((label, light): &(&'static str, u8), x: i32, y: i32, back: &df::common::Color) {
  let (w, h) = (screen::CANVAS_FONT_WIDTH, screen::CANVAS_FONT_HEIGHT);
  let (px, py) = (x * w, y * h);
  let mut text = screen::Text::new((label, 0));
  text.data.fg = df::common::Color::rgb(*light, *light, *light);
  text.coord = df::common::Coord {
    x: px + (COLS * w - crate::encodings::string_width_in_pixels(label) as i32) / 2,
    y: py + h,
  };
  let mut screen = screen::SCREEN.write();
  // 左右の端の枠線（1タイルの 1/8 の幅）は残し、文字のある段の内側だけを塗る。
  // ALL / AUTO の文字は1画素だけ上の段にはみ出しているので、拡大したときのにじみも含めて2画素ぶん上から塗る
  screen.add_box(px + w / 8, py + h - h / 6, (COLS * w - w / 4) as u32, (h + h / 6) as u32, back);
  screen.add_text(text);
}

impl Found {
  fn read(gps: usize, sheet: &Sheet) -> Option<Self> {
    let offset = *offsets::FIELDS.get(sheet.field)?;
    if offset == 0 {
      return None;
    }
    // ボタンの表が続けて置いてある。1つの表は [列][行]
    let table = (gps + offset) as *const u32;
    let at = |button: usize, col: i32, row: i32| -> u32 {
      unsafe { table.add(button * (COLS * ROWS) as usize + (col * ROWS + row) as usize).read() }
    };
    let first: Vec<u32> = (0..sheet.labels.len()).map(|button| at(button, 0, 0)).collect();
    if first.contains(&0) {
      return None; // 画像がまだ読み込まれていない
    }
    // 1枚の画像を切り分けた続き番号になっていることを確かめる
    let stride = at(0, 0, 1).wrapping_sub(first[0]);
    if !(COLS as u32 * sheet.labels.len() as u32..=256).contains(&stride) {
      return None;
    }
    for (button, first) in first.iter().enumerate() {
      for col in 0..COLS {
        for row in 0..ROWS {
          if at(button, col, row) != first + col as u32 + row as u32 * stride {
            return None;
          }
        }
      }
    }
    // 枠の内側（2列目の下の段のいちばん上）の色を、画像そのものから読む
    let back = df::enabler::texture_pixel(*df::globals::ENABLER, at(0, 1, 2)).unwrap_or(df::common::Color::rgb(28, 28, 28));
    log::debug!("絵のボタンのタイル: {} {first:?} 地の色 {back:?}", sheet.field);
    Some(Self { first, stride, back })
  }
}
