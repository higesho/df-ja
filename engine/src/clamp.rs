//! 右隣の列に重なる長い訳を縮める。
//!
//! 交易画面の品物の名前は、右に「値: …」が並ぶ。列の位置は窓の幅で変わり、英語でも長い名前は
//! 「Value:」に上書きされて切れている。こちらの文字は重ねて描くだけなので、そのままだと両方が読めなくなる。
//! no-translate-callers.txt に "clamp" と書いた呼び出し元の訳を覚えておき、同じ行の右に次の文字が
//! 描かれたとき、その手前に収まるところまで縮めて「…」を付け直す。
//! 小さい窓では数文字分しか空かない（最小の窓で英語3文字）。そのときは、品物の行の空いている上の段へ移す。

use crate::{
  df::common::{Coord, Dimension},
  encodings,
  screen::{self, Cover, Text},
};

/// 手前の空きがこれより狭いときは上の段へ移す（全角8文字）
const MIN_ROOM: i32 = 8 * 24;
/// 上の段で使える幅（22マス。その右にはチェック欄がある）
const UPPER_ROOM: i32 = 22 * screen::CANVAS_FONT_WIDTH;

#[static_init::dynamic]
static mut LAST: Option<Last> = None;

struct Last {
  coord: Coord<i32>,
  data: screen::data::Data,
  width: i32,
}

/// caller が縮める対象なら、いま描いた訳を覚える
pub fn remember(caller: &str, coord: Coord<i32>, data: &screen::data::Data) {
  if crate::config::CONFIG.settings.clamp_callers.contains(caller) {
    let width = encodings::string_width_in_pixels(&data.str) as i32;
    *LAST.write() = Some(Last { coord, data: data.clone(), width });
  }
}

/// next の位置に文字を描く前に呼ぶ。覚えた訳がそこまで届いていれば、手前で縮める
pub fn fit(next: &Coord<i32>) {
  let hit = LAST.read().as_ref().is_some_and(|l| l.coord.y == next.y && l.coord.x < next.x && l.coord.x + l.width > next.x);
  if !hit {
    return;
  }
  let Some(Last { coord, mut data, width }) = LAST.write().take() else {
    return;
  };
  let room = next.x - coord.x;
  let up = room < MIN_ROOM && coord.y >= screen::CANVAS_FONT_HEIGHT;
  let limit = if up { UPPER_ROOM } else { room };
  if width > limit {
    data.str = shorten(&data.str, limit);
  }
  let mut screen = screen::SCREEN.write();
  screen.add_cover(Cover {
    coord: Coord { x: coord.x, y: coord.y },
    dimension: Dimension { x: width as u32, y: screen::CANVAS_FONT_HEIGHT as u32 },
  });
  let y = if up { coord.y - screen::CANVAS_FONT_HEIGHT } else { coord.y };
  let mut text = Text::new(("", 0)).by_coord(Coord { x: coord.x, y });
  text.data = data;
  screen.add_text(text);
}

/// 組み立て直しの終わりに忘れる
pub fn reset() {
  if LAST.read().is_some() {
    *LAST.write() = None;
  }
}

fn shorten(ja: &str, limit: i32) -> String {
  let ellipsis = encodings::char_width_in_pixels('…') as i32;
  let mut out = String::new();
  let mut width = 0;
  for ch in ja.chars() {
    width += encodings::char_width_in_pixels(ch) as i32;
    if width + ellipsis > limit {
      break;
    }
    out.push(ch);
  }
  out.truncate(out.trim_end_matches('…').len());
  out.push('…');
  out
}
