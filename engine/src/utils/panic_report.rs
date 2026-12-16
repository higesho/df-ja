//! 割り込み（hook）の中で慌てて止まった（panic した）ときの記録。
//!
//! 割り込みはゲーム（C++）から呼ばれる。そこで panic がそのまま外へ出ると、
//! ゲームごと異常終了する（クラッシュログに SIGABRT と dfhooks_dfint_ja が並ぶ形）。
//! hook マクロが捕まえて元の関数に任せるので、画面は英語のまま出て、遊び続けられる。
//! ここでは、どの割り込みで起きたかをログに残す。毎フレーム出ると邪魔なので最初の1回だけ。

use std::collections::HashSet;
use std::sync::Mutex;

#[static_init::dynamic]
static REPORTED: Mutex<HashSet<&'static str>> = Mutex::new(HashSet::new());

/// 割り込みの中で panic したことを記録する（同じ割り込みにつき1回だけ）
pub fn report_hook_panic(name: &'static str) {
  let first = REPORTED.lock().map(|mut set| set.insert(name)).unwrap_or(false);
  if first {
    log::error!(
      "割り込み {name} の中で処理が止まりました。ここは元の関数に任せて先へ進みます（英語のまま出ます）。\n\
       直前の panic の内容がこの上に出ています。報告してもらえると直せます"
    );
  }
}

/// panic の内容と場所をログに残す。ゲームの標準エラーには出ないので、これが無いと何も分からない
pub fn install_panic_logger() {
  let previous = std::panic::take_hook();
  std::panic::set_hook(Box::new(move |info| {
    let place = info.location().map(|l| format!("{}:{}:{}", l.file(), l.line(), l.column()));
    log::error!("panic: {} @ {}", info, place.unwrap_or_else(|| "場所不明".into()));
    previous(info);
  }));
}
