//! ゲームが1マスずつ消して描く窓の下に、前に描いた文字が残らないようにする。
//!
//! 窓の多くは draw_nineslice で描かれるが、通知の一覧などは「1マスの文字を消す（addchar に 0 を渡す）→
//! 枠の絵を置く」を繰り返して下地を作る。こちらの文字は別の層に描いているので、同じ範囲を消さないと
//! 下の文字が窓の上に重なって見える。
//!
//! 消された範囲が、すき間の無い、窓と呼べる大きさの四角になったときだけ消す。ボタン1つ分の消去まで
//! まねると、英語より長くなった隣の訳文の端が欠けるため。

use crate::screen;

const MIN_WIDTH: i32 = 10;
const MIN_HEIGHT: i32 = 4;

#[static_init::dynamic]
static mut AREA: Area = Area::default();

#[derive(Default)]
struct Area {
  cells: i32,
  first: (i32, i32),
  last: (i32, i32),
  end: (i32, i32),
}

impl Area {
  /// (x, y) が四角の続きか。横に進む描き方と縦に進む描き方の両方がある
  fn continues(&self, x: i32, y: i32) -> bool {
    let (px, py) = self.last;
    (x, y) == (px + 1, py) || (x, y) == (px, py + 1) || (x, y) == (self.first.0, py + 1) || (x, y) == (px + 1, self.first.1)
  }

  fn take(&mut self) -> Option<(i32, i32, i32, i32)> {
    let Area { cells, first, end, .. } = std::mem::take(self);
    let (w, h) = (end.0 - first.0 + 1, end.1 - first.1 + 1);
    (cells == w * h && w >= MIN_WIDTH && h >= MIN_HEIGHT).then_some((first.0, first.1, end.0, end.1))
  }
}

fn cover(area: Option<(i32, i32, i32, i32)>) {
  if let Some((sx, sy, ex, ey)) = area {
    screen::SCREEN.write().add_cover(screen::Cover::new(sx, sy, ex, ey));
    crate::shadow::SHADOW.write().clear_rect(sx, sy, ex, ey);
  }
}

/// 1マスが消された
pub fn on_erase(x: i32, y: i32) {
  let mut area = AREA.write();
  if area.cells > 0 && area.continues(x, y) {
    area.cells += 1;
    area.last = (x, y);
    area.end = (area.end.0.max(x), area.end.1.max(y));
    return;
  }
  let done = area.take();
  *area = Area { cells: 1, first: (x, y), last: (x, y), end: (x, y) };
  drop(area);
  cover(done);
}

/// 次の描画の前に、ここまでに消された範囲を反映する
pub fn flush() {
  if AREA.read().cells == 0 {
    return;
  }
  let done = AREA.write().take();
  cover(done);
}
