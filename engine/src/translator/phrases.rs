//! 部品を組み立てて作られる通知と品物の名前を、形で見分けて訳す。
//!
//! 「〈作業〉 (5) has been completed.」「〈人〉, 〈職業〉 cancels 〈作業〉: Needs 1 〈材料〉.」のような文は、
//! 差し込まれる部品の種類（人・作業・材料）が決まっている。文テンプレートの差し込みは部品の種類を
//! 区別しないので、名前を普通の語として訳したり（神の Ash → 灰）、個数や状態の付いた材料を訳せなかったりする。
//! ここでは部品ごとに専用の訳し方をし、部品が1つでも訳せなければ None を返して、ほかの処理に任せる。

use regex::{Captures, Regex};
use std::sync::OnceLock;

use super::{fully_translated, lookup_term, looks_like_name, singular_forms, translate_person_label, wrapper};

macro_rules! rx {
  ($re:expr) => {{
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new($re).unwrap())
  }};
}

/// 材料の条件に付く語（ゲームが材料名の前に並べる。"unrotten fermentable leaf or fruit"）
const REAGENT_ADJS: &[(&str, &str)] = &[
  ("unrotten", "腐っていない"), ("undisturbed", "手つかずの"), ("collected", "採取済みの"), ("sharpenable", "研げる"),
  ("empty", "空の"), ("cookable", "調理できる"), ("unused", "未使用の"), ("improvable", "装飾できる"),
  ("butcherable", "解体できる"), ("millable", "製粉できる"), ("processable (to vial)", "小瓶に加工できる"),
  ("processable (to barrel)", "樽に加工できる"), ("processable", "加工できる"), ("bag-processable", "袋に加工できる"),
  ("possibly buriable", "埋葬できそうな"), ("tameable", "飼いならせる"), ("paper-slurryable", "紙パルプにできる"),
  ("renderable", "脂を取れる"), ("fatty", "脂の多い"), ("tannable", "なめせる"), ("fermentable", "醸造できる"),
  ("glazable", "釉薬をかけられる"), ("paper-making", "製紙用の"), ("non-artifact", "アーティファクト以外の"),
  ("grown", "栽培した"), ("woven", "織られた"), ("hard", "硬い"), ("edged", "刃のある"), ("on-ground", "地面にある"),
  ("lye/milk-free", "灰汁も乳も入っていない"), ("blunt", "鈍器の"), ("unengraved", "彫刻のない"),
  ("unimproved", "装飾のない"), ("written-on", "書き込みのある"), ("non-absorbent", "液体を吸わない"),
  ("food storage", "食料保存用の"), ("non-pressed", "圧搾していない"), ("dyed", "染色済みの"), ("undyed", "染めていない"),
];

/// 材料の名前（条件に付く語の後ろに来る総称）
const REAGENT_NOUNS: &[(&str, &str)] = &[
  ("item", "品物"), ("items", "品物"), ("plant", "植物"), ("plants", "植物"), ("leaf or fruit", "葉か実"),
  ("body part", "部位"), ("fish", "魚"), ("small creature", "小動物"), ("refined coal", "精製した石炭"),
];

const RACES: &[(&str, &str)] = &[
  ("Human ", "人間の"), ("Goblin ", "ゴブリンの"), ("Elf ", "エルフの"), ("Elven ", "エルフの"),
  ("Dwarf ", "ドワーフの"), ("Dwarven ", "ドワーフの"), ("Kobold ", "コボルドの"),
];

fn ja_term(s: &str) -> Option<String> {
  lookup_term(s).filter(|ja| !ja.is_ascii() && fully_translated(ja))
}

/// 職業・肩書き。辞書に無ければ、頭の種族を外して引く（"Human Poet" → 人間の詩人、"Elf diplomat"）
pub(super) fn profession(s: &str) -> Option<String> {
  ja_term(s).or_else(|| RACES.iter().find_map(|(en, ja)| Some(format!("{ja}{}", ja_term(s.strip_prefix(en)?)?))))
}

fn name(s: &str) -> Option<String> {
  looks_like_name(s).then(|| s.to_owned())
}

/// 人の呼び名。"Kol Shorastkurik, expedition leader" / "The Human Poet Atek" / "the baroness Zuglar of Frillcoal" / 名前だけ
fn person(s: &str) -> Option<String> {
  let s = s.trim();
  if s.is_empty() || s.len() > 90 || s.contains(['.', '!', '?', ':']) {
    return None;
  }
  if let Some((who, job)) = s.rsplit_once(", ") {
    if looks_like_name(who) {
      return Some(format!("{who}、{}", profession(job)?));
    }
  }
  if s.starts_with("The ") || s.starts_with("the ") {
    if let Some((head, place)) = s.rsplit_once(" of ") {
      if looks_like_name(place) {
        if let Some(ja) = translate_person_label(head) {
          return Some(format!("{place}の{ja}"));
        }
      }
    }
    if let Some(ja) = translate_person_label(s) {
      return Some(ja);
    }
    // "the Elf diplomat Tosace …" は、翻訳器が大文字の The で始まる形だけを見るのでそろえて引く
    if let Some(ja) = translate_person_label(&format!("The {}", &s[4..])) {
      return Some(ja);
    }
  }
  name(s).or_else(|| translate_person_label(s))
}

/// 作業の名前（"Make rock cabinet" / "Forge pair of steel gauntlets"）
fn job(s: &str) -> Option<String> {
  // 品物の分類の "Cut gems"（カット宝石）と同じつづりなので、作業のほうはここで受ける
  if s == "Cut gems" {
    return Some("宝石をカットする".to_owned());
  }
  ja_term(s).or_else(|| crate::sentence::SENTENCES.translate_text(s).filter(|ja| ja != s && fully_translated(ja)))
}

/// 品物・材料の名前。辞書で引けない形（個数・条件・印・管理番号の付いたもの、姿をかたどったもの）を分解して訳す
pub(crate) fn term(s: &str) -> Option<String> {
  term_at(s, 0)
}

fn term_at(s: &str, depth: usize) -> Option<String> {
  let s = s.trim();
  if s.is_empty() || depth > 6 {
    return None;
  }
  let next = |t: &str| term_at(t, depth + 1);
  if let Some(ja) = ja_term(s) {
    return Some(ja);
  }
  // 管理番号 "apple wood bin <#25>"、割合 "camel soap (28%)"、個数 "… roast [11]"
  if let Some(c) = rx!(r"^(.+?)( <#\d+>| \(\d+%\)| \[\d+\])$").captures(s) {
    return Some(format!("{}{}", next(&c[1])?, &c[2]));
  }
  // 出来栄え・装飾・持ち出し不可などの印
  let (inner, wrap) = wrapper::unwrap_designation(s);
  if inner.len() < s.len() && !inner.is_empty() {
    return Some(format!("{}{}{}", wrap.prefix, next(inner)?, wrap.suffix));
  }
  if let Some(rest) = ["a ", "an ", "the ", "some ", "A ", "An "].iter().find_map(|a| s.strip_prefix(a)) {
    return next(rest);
  }
  // 魚の雌雄（"salmon, ♂ roast"）
  for sex in ["♂", "♀"] {
    let mark = format!(", {sex}");
    if s.contains(&mark) {
      return Some(format!("{}（{sex}）", next(&s.replacen(&mark, "", 1))?));
    }
  }
  // 植物の一覧（"Abaca tree plant" / "Acacia plant"）
  if s == "Ash plant" {
    return Some("トネリコ".to_owned());
  }
  if let Some(rest) = s.strip_suffix(" plant") {
    if let Some(ja) = ja_term(rest).or_else(|| ja_term(&format!("{rest} tree"))) {
      return Some(ja);
    }
  }
  let lower = s.to_lowercase();
  if let Some(rest) = lower.strip_prefix("raw ").filter(|rest| !rest.ends_with("glass")) {
    return Some(format!("生の{}", next(rest)?));
  }
  if let Some(rest) = lower.strip_prefix("rotten ") {
    return Some(format!("腐った{}", next(rest)?));
  }
  // 「中身 容れ物 (材質)」（"Prepared Food Barrel (maple)"）
  if let Some(c) = rx!(r"^([^()]+) \(([^()]+)\)$").captures(s) {
    return Some(format!("{}（{}）", next(&c[1])?, next(&c[2])?));
  }
  // 何かの姿をかたどった品（"green glass statue of dwarves"）。姿の側は名前のこともある
  if let Some(c) = rx!(r"^(.*(?:[Ff]igurine|[Ss]tatue|[Ii]mage)s?) of (.+)$").captures(s) {
    let subject = next(&c[2]).or_else(|| name(&c[2]))?;
    return Some(format!("{subject}の姿をした{}", next(&c[1])?));
  }
  // 組合の名前（"Farmers guild"）
  if let Some(rest) = s.strip_suffix(" guild") {
    let ja = profession(rest).or_else(|| singular_forms(rest).iter().find_map(|x| profession(x)))?;
    return Some(format!("{ja}ギルド"));
  }
  // 材料の条件に付く語
  for (en, ja) in REAGENT_ADJS {
    if let Some(rest) = lower.strip_prefix(en).and_then(|r| r.strip_prefix(' ')) {
      return Some(format!("{ja}{}", next(rest)?));
    }
  }
  if let Some((_, ja)) = REAGENT_NOUNS.iter().find(|(en, _)| *en == lower) {
    return Some((*ja).to_owned());
  }
  if let Some((cover, book)) = lower.split_once("-bound ") {
    return Some(format!("{}装丁の{}", next(cover)?, next(book)?));
  }
  if let Some(rest) = lower.strip_suffix(" body part") {
    return Some(format!("{}の部位", if rest == "wooden" { "木".to_owned() } else { next(rest)? }));
  }
  if let Some(c) = rx!(r"^([a-z][a-z ]*)-(containing|producing|bearing) (.+)$").captures(&lower) {
    let what = match &c[1] {
      "extract" => "エキス".to_owned(),
      other => next(other)?,
    };
    let how = if &c[2] == "containing" { "入りの" } else { "の取れる" };
    return Some(format!("{what}{how}{}", next(&c[3])?));
  }
  // 複数形（武器の一覧の "Battle forks"、宝石の "sapphires"）
  if depth < 3 {
    return singular_forms(s).iter().find_map(|x| ja_term(x));
  }
  None
}

/// 仕事が取り消された理由
fn reason(s: &str) -> Option<String> {
  if let Some(rest) = s.strip_prefix("Needs ").or_else(|| s.strip_prefix("Need ")) {
    let (n, thing) = match rest.split_once(' ') {
      Some((n, t)) if n.bytes().all(|b| b.is_ascii_digit()) => (Some(n), t),
      _ => (None, rest),
    };
    if let Some(ja) = term(thing) {
      return Some(match n {
        Some(n) => format!("{ja}が{n}個必要"),
        None => format!("{ja}が必要"),
      });
    }
  }
  if s == "No creature" {
    return Some("生き物がいない".to_owned());
  }
  // 文テンプレートにある理由（"No water source" → 水源がない）を、一覧用の短い訳より先に使う
  crate::sentence::SENTENCES.translate_text(s).filter(|ja| ja != s && fully_translated(ja)).or_else(|| ja_term(s))
}

/// 場所までの道のり（"a half day's travel to the east"）
fn distance(s: &str) -> Option<String> {
  let (far, way) = s.rsplit_once(" to the ")?;
  Some(format!("{}へ{}", ja_term(way)?, ja_term(far)?))
}

/// 絵や像の題材。語として訳せなければ名前とみなす
fn subject(s: &str) -> Option<String> {
  term(s).or_else(|| name(s))
}

/// 感情の述語（"embarrassed" → 恥ずかしさを感じた）。感情の語は thoughts.tsv の文テンプレートにある。
/// be は時制を表す動詞（"was" → 感じていた、"is" → 感じている、"felt" → 感じた）
pub(crate) fn feeling(s: &str, be: &str) -> Option<String> {
  let ja = crate::sentence::SENTENCES.translate_text(&format!("She {be} {}.", s.to_lowercase()))?;
  Some(ja.strip_prefix("彼女は")?.strip_suffix('。')?.to_owned()).filter(|ja| fully_translated(ja))
}

/// 感情の語が訳文の中で占める部分（色を付けるため）。
/// "suspicious" と「…、疑いを抱いていた。」→「疑い」。1字だけになる語は述語の幹（"愛を感じ"）を返す
pub(crate) fn feeling_word(word: &str, ja: &str) -> Option<String> {
  let predicate = feeling(word, "felt").or_else(|| {
    // "raged" / "panics" のように、それだけで述語になる語
    let ja = crate::sentence::SENTENCES.translate_text(&format!("She {}.", word.to_lowercase()))?;
    Some(ja.strip_prefix("彼女は")?.strip_suffix('。')?.to_owned())
  })?;
  let ends: Vec<usize> = predicate.char_indices().map(|(i, c)| i + c.len_utf8()).collect();
  let stem = ends.iter().rev().map(|&e| &predicate[..e]).find(|s| s.chars().count() > 1 && ja.contains(s))?;
  let noun = stem.find(['を', 'に', 'が']).map(|p| &stem[..p]).filter(|n| n.chars().count() > 1);
  Some(noun.unwrap_or(stem).to_owned())
}

/// きっかけの句を、感情の述語の前に置ける形にする（"雨に降られた" → "雨に降られたことに"）
fn trigger(s: &str) -> Option<String> {
  let ja = cause(s)?;
  Some(if ja.ends_with(['た', 'だ']) {
    format!("{ja}ことに")
  } else if ja.ends_with("こと") {
    format!("{ja}に")
  } else {
    ja
  })
}

/// 感情のきっかけの句（"after a good meal"）
fn cause(s: &str) -> Option<String> {
  // 辞書の "creating an artifact" は夢（人生の目標）の訳なので、思い出のほうはここで受ける
  if s == "creating an artifact" {
    return Some("アーティファクトを作った際に".to_owned());
  }
  ja_term(s)
    .or_else(|| crate::sentence::SENTENCES.translate_text(s).filter(|ja| ja != s && fully_translated(ja)))
    .map(|ja| ja.trim_end_matches('。').to_owned())
}

/// きっかけの句を「〜を思い出し」につながる名詞の形にする（"…遊んでいる際に" → "…遊んでいる際のこと"）
fn memory(s: &str) -> Option<String> {
  let ja = cause(s)?;
  if let Some(base) = ja.strip_suffix("ことに") {
    return Some(format!("{base}こと"));
  }
  if ja.ends_with("近くで") {
    return Some(format!("{ja}のこと"));
  }
  for end in ["際", "後", "時", "最中", "とき"] {
    if let Some(base) = ja.strip_suffix(&format!("{end}に")).or_else(|| ja.strip_suffix(end)) {
      return Some(format!("{base}{end}のこと"));
    }
  }
  Some(if ja.ends_with(['た', 'だ', 'る', 'い']) { format!("{ja}こと") } else { ja })
}

type Rule = (&'static str, fn(&Captures) -> Option<String>);

const SENTENCE_RULES: &[Rule] = &[
  (r"^(.+) \((\d+)\) has been completed\.$", |c| Some(format!("「{}」（{}）が完了した。", job(&c[1])?, &c[2]))),
  (r"^You have struck (.+)!$", |c| Some(format!("{}を掘り当てた！", term(&c[1])?))),
  (r"^(.+?) cancels (.+?): (.+)\.$", |c| Some(format!("{}が「{}」を取り消し:{}。", person(&c[1])?, job(&c[2])?, reason(&c[3])?))),
  (r"^(.+) has (?:shared|brought back) a few rumors\.$", |c| Some(format!("{}がいくつかの噂を聞かせてくれた。", person(&c[1])?))),
  (r"^(.+) has (?:shared|brought back) a rumor from abroad\.$", |c| Some(format!("{}がよその土地の噂を聞かせてくれた。", person(&c[1])?))),
  (r"^(.+) has (?:shared|brought back) many tales from beyond (.+)\.$", |c| {
    Some(format!("{}が{}の外の話をたくさん聞かせてくれた。", person(&c[1])?, name(&c[2])?))
  }),
  (r"^(.+) is visiting\.$", |c| Some(format!("{}が訪れている。", person(&c[1])?))),
  (r"^(.+) has improved an? (.+) masterfully!$", |c| Some(format!("{}が{}に見事な装飾を施した！", person(&c[1])?, term(&c[2])?))),
  (r"^(.+) has created a masterpiece (.+)!$", |c| Some(format!("{}が傑作の{}を作り上げた！", person(&c[1])?, term(&c[2])?))),
  (r"^(.+) has masterfully dyed an? (.+)!$", |c| Some(format!("{}が{}を見事に染め上げた！", person(&c[1])?, term(&c[2])?))),
  (r"^(.+) has constructed a masterpiece!$", |c| Some(format!("{}が傑作を建造した！", person(&c[1])?))),
  (r"^(.+) has engraved a masterpiece!$", |c| Some(format!("{}が傑作を彫り上げた！", person(&c[1])?))),
  (r"^(.+) has cooked a masterpiece!$", |c| Some(format!("{}が傑作の料理を作った！", person(&c[1])?))),
  (r"^(.+) has dyed a masterpiece!$", |c| Some(format!("{}が傑作の染め物を仕上げた！", person(&c[1])?))),
  (r"^After a polite discussion with (?:local rivals|a local rival), (.+) has claimed the position of (.+?) of (.+)\.$", |c| {
    Some(format!("地元の対抗者との穏やかな話し合いの末、{}が{}の{}の地位に就いた。", person(&c[1])?, &c[3], ja_term(&c[2])?))
  }),
  (r"^(.+) has mandated the construction of certain goods\.$", |c| Some(format!("{}が特定の品物の製作を命じた。", person(&c[1])?))),
  (r"^(.+) has imposed a ban on certain exports\.$", |c| Some(format!("{}が特定の品物の輸出を禁じた。", person(&c[1])?))),
  // 奇妙な気分で作った品。品の名前は訳さない
  (r"^(.+?) has created (.+), an? (.+)!$", |c| Some(format!("{}が{}「{}」を作り上げた！", person(&c[1])?, term(&c[3])?, &c[2]))),
  (r"^(He|She|It|They) offers? it to (?:the )?(.+)\.$", |c| Some(format!("{}はそれを{}に捧げた。", ja_term(&c[1])?, name(&c[2])?))),
  (r"^(He|She|It|They) claims? it as an? (?:family )?heirloom in the name of the (?:family )?ancestor (.+)\.$", |c| {
    Some(format!("{}はそれを、先祖の{}の名において家宝とした。", ja_term(&c[1])?, name(&c[2])?))
  }),
  (r"^The written portion consists of an? (\d+) page (.+?) entitled (.+), authored by (.+)\.$", |c| {
    Some(format!("文章の部分は、{}が著した{}ページの{}「{}」だ。", name(&c[4])?, &c[1], ja_term(&c[2])?, &c[3]))
  }),
  (r"^It concerns the denial of apprenticeship of the (.+?) ([A-Z].+) under the (.+?) ([A-Z].+) in (.+) in the (.+) of (\d+)\.$", |c| {
    Some(format!("{}年の{}、{}で{}の{}が{}の{}への弟子入りを断られたことを扱っている。",
      &c[7], ja_term(&c[6])?, name(&c[5])?, ja_term(&c[1])?, &c[2], ja_term(&c[3])?, &c[4]))
  }),
  (r"^The artwork relates to the foundation of (.+) by (.+) in the (.+) of (\d+)\.$", |c| {
    Some(format!("この作品は、{}年の{}に{}が{}を創設したことにまつわるものだ。", &c[4], ja_term(&c[3])?, name(&c[2])?, name(&c[1])?))
  }),
  (r"^(?:(He|She|It|They|You) (was|is|were|are|felt|feels|feel)(?: in)? )?([A-Za-z][a-z-]+(?: [a-z]+)?) (dwelling upon|remembering|reliving) (.+)\.$", |c| {
    let who = match c.get(1) {
      Some(m) => format!("{}は", ja_term(m.as_str())?),
      None => String::new(),
    };
    let be = match c.get(2).map(|m| m.as_str()) {
      Some("was" | "were") => "was",
      Some("is" | "are" | "feels" | "feel") => "is",
      _ => "felt",
    };
    let how = match &c[4] {
      "dwelling upon" => "思い返し",
      "remembering" => "思い出し",
      _ => "何度も思い返し",
    };
    Some(format!("{who}{}を{how}、{}。", memory(&c[5])?, feeling(&c[3], be)?))
  }),
  // 記憶の欄は主語なしで書かれる（"Grumpy after sleeping without a proper room."）
  (r"^([A-Z][a-z-]+(?: [a-z]+)??) ((?:after|at|by|about|dining|sleeping|being|due|near) .+)\.$", |c| {
    Some(format!("{}、{}。", cause(&c[2])?, feeling(&c[1], "felt")?))
  }),
  // 感情ときっかけ（"He was suspicious near a fine door." / "She felt existential crisis after …"）
  (r"^(He|She|It|They|You) (was|is|were|are|felt|feels|feel)(?: in)? ([a-z][a-z-]+) (.+)\.$", |c| {
    let be = match &c[2] {
      "was" | "were" => "was",
      "felt" => "felt",
      _ => "is",
    };
    let (feels, rest) = match feeling(&c[3], be) {
      Some(ja) => (ja, c[4].to_owned()),
      None => {
        let (second, rest) = c[4].split_once(' ')?;
        (feeling(&format!("{} {second}", &c[3]), be)?, rest.to_owned())
      }
    };
    // 述語の形でないものは感情ではない（"She is currently more rude." の「現在」）
    if !feels.ends_with(['る', 'た', 'だ']) {
      return None;
    }
    Some(format!("{}は{}、{feels}。", ja_term(&c[1])?, trigger(&rest)?))
  }),
  (r"^This building has been claimed by (.+)\.$", |c| Some(format!("この建物は{}が占有している。", person(&c[1])?))),
  (r"^(.+) seems (.+)\.$", |c| {
    let mood = match &c[2] {
      "ecstatic with the trading" => "は取引に大喜びのようだ。",
      "very happy about the trading" => "は取引にとても満足しているようだ。",
      "pleased with the trading" => "は取引に満足しているようだ。",
      "willing to trade" => "は取引に応じるつもりのようだ。",
      "unwilling to trade" => "は取引に応じるつもりがないようだ。",
      "to be rapidly losing patience" => "はみるみる我慢の限界に近づいているようだ。",
      "not going to take much more of this" => "はもう我慢ならないようだ。",
      _ => return None,
    };
    Some(format!("{}{mood}", person(&c[1])?))
  }),
  (r"^(.+) is a great treasure\.$", |c| Some(format!("{}はすばらしい宝です。", name(&c[1])?))),
  (r"^The (.+?) of (.+), (.+ to the [a-z-]+), looks? to your thriving economy for its future prosperity(?: and has been incorporated into (.+))?\.$", |c| {
    let head = format!("{}の距離にある{}{}は、栄えるあなたの要塞の経済に将来の繁栄を", distance(&c[3])?, ja_term(&c[1])?, &c[2]);
    Some(match c.get(4).map(|m| m.as_str()) {
      None => format!("{head}託している。"),
      Some("your holdings") => format!("{head}託し、あなたの領地に組み入れられた。"),
      Some(owner) => format!("{head}託し、{owner}に組み入れられた。"),
    })
  }),
  (r"^(.+) meets with (.+?)\.?$", |c| Some(format!("{}が{}と会談する。", person(&c[1])?, person(&c[2])?))),
  (r"^Engraved on the (wall|floor) is an image of (.+) by (.+)\.$", |c| {
    let at = if &c[1] == "wall" { "壁" } else { "床" };
    Some(format!("{at}には、{}による{}の絵が彫られている。", person(&c[3])?, subject(&c[2])?))
  }),
  (r"^The item is an? (masterfully |superiorly |exceptionally |finely |well)?-?(?:designed|crafted) image of (.+) in (.+) by (.+)\.$", |c| {
    let how = match c.get(1).map(|m| m.as_str().trim()) {
      Some("masterfully") => "見事な出来栄えの",
      Some("superiorly") => "優れた出来栄えの",
      Some("exceptionally") => "並外れた出来栄えの",
      Some(_) => "よくできた",
      None => "",
    };
    Some(format!("この品は、{}が{}で作った、{how}{}の像だ。", person(&c[4])?, term(&c[3])?, subject(&c[2])?))
  }),
  (r"^This is (?:an? |some )?(.+)\.$", |c| {
    // 石や品物の名前だけ。場所の名前（大文字で始まる）は文テンプレートが「ここは〜だ。」と訳す
    if c[1].starts_with(|c: char| c.is_ascii_uppercase()) && !c[1].contains('#') {
      return None;
    }
    Some(format!("これは{}だ。", term(&c[1])?))
  }),
];

const LABEL_RULES: &[Rule] = &[
  (r"^Ore of (.+)$", |c| Some(format!("{}の鉱石", term(&c[1])?))),
  (r"^Creator of (.+)$", |c| Some(format!("{}の作者", name(&c[1])?))),
  (r"^Pray to (.+)$", |c| Some(format!("{}に祈る", name(&c[1])?))),
  (r"^No access to (.+)$", |c| Some(format!("{}に近づけない", term(&c[1])?))),
  (r"^Needs (.+)$", |c| Some(format!("{}が必要", term(&c[1])?))),
  (r"^Amount of (.+?)(?: available is ?)?$", |c| Some(format!("在庫: {}", term(&c[1])?))),
  (r"^([^,]+), ([^,.]+)(\.?)$", |c| {
    // "55 Years Old, ♀" の年齢は人名ではない
    let who = name(&c[1]).filter(|who| !who.contains(|ch: char| ch.is_ascii_digit()))?;
    who.contains(' ').then(|| Some(format!("{who}, {}{}", profession(&c[2])?, if c[3].is_empty() { "" } else { "。" })))?
  }),
  (r"^\[Requires (.+)\]$", |c| Some(format!("[{}が必要]", term(&c[1])?))),
  (r"^In (.+)\.\.\.$", |c| Some(format!("{}…", cut(&c[1])?))),
  (r"^In (.+)$", |c| Some(format!("{}にある", term(&c[1])?))),
  (r#"^Date "(.+)"$"#, |c| Some(format!("日付「{}」", date(&c[1])?))),
  // 途中で切れた品物の名前（"rotten prepared mule spleen ro..."）
  (r"^([a-z].+ .+)\.\.\.$", |c| Some(format!("{}…", cut(&c[1])?))),
  // 見出しと値の間に空白が無い形（"Routine:Staggered training"）
  (r"^([A-Z][A-Za-z ]*:)([A-Z].*)$", |c| Some(format!("{}{}", ja_term(&c[1])?, ja_term(&c[2])?))),
  (r"^([A-Z][a-z]+) -(\d+)$", |c| Some(format!("{} -{}", ja_term(&c[1])?, &c[2]))),
  (r"^(.+) keeps muttering (.+)\.\.\.$", |c| Some(format!("{}は「{}…」と呟き続けている", person(&c[1])?, &c[2]))),
];

/// 語の途中で切れた品物の名前。切れた語を落としながら引き直す
fn cut(s: &str) -> Option<String> {
  let (mut head, _) = s.trim_end().rsplit_once(' ')?;
  loop {
    // 片側だけ残った印（"-Finished Goods Bin (apple ..."）は外して引く
    let bare = head.trim_end_matches([' ', '(']);
    let body = bare.trim_start_matches(['-', '+', '*', '≡', '☼', '«', '(', '{']);
    if let Some(ja) = term(body).filter(|_| body.contains(' ')) {
      return Some(format!("{}{ja}", &bare[..bare.len() - body.len()]));
    }
    head = head.rsplit_once(' ')?.0;
  }
}

/// 表（"ITEM:NOUN" など）に直接書いてある名前と訳。並び順なので前方一致で引ける
fn names(kind: &str) -> Vec<(String, String)> {
  let Some(tree) = super::lookup::TOP.get_lookup(kind) else {
    return Vec::new();
  };
  let literal = tree.main.table.iter().filter(|(en, _)| !en.contains('{'));
  literal.filter_map(|(en, found)| Some((en.clone(), found.matched.clone()?))).collect()
}

/// prefix で始まる名前
fn starting<'a>(list: &'a [(String, String)], prefix: &str) -> Vec<&'a (String, String)> {
  let start = list.partition_point(|(en, _)| en.as_str() < prefix);
  list[start..].iter().take_while(|(en, _)| en.starts_with(prefix)).collect()
}

/// 幅に合わせて切られた製作の作業名（"Assemble bismuth bronze balli" → ビスマス青銅のバリスタの矢を組み立てる）。
///
/// 「動詞 + 素材 + 品物」の並びなので、切れた語を素材・品物の表から補う。1つに決まらない部分は「…」にする
/// （切れた語をそのまま、または語の途中までで訳すと「黒のbを鍛造する」のような別の意味になる）
pub(super) fn cut_job(stem: &str) -> Option<String> {
  static ITEMS: OnceLock<Vec<(String, String)>> = OnceLock::new();
  static MATERIALS: OnceLock<Vec<(String, String)>> = OnceLock::new();
  let c = rx!(r"^((Forge|Make|Assemble) (pair of |two |three |four )?(large, serrated )?)([a-z].*)$").captures(stem)?;
  let rest = &c[5];
  if rest.contains('(') || rest.contains(" from ") {
    return None;
  }
  let items = ITEMS.get_or_init(|| names("ITEM:NOUN"));
  let materials = MATERIALS.get_or_init(|| names("MATERIAL"));
  // 素材として読める、いちばん長い前半
  let material = rest.char_indices().filter(|(_, ch)| *ch == ' ').map(|(i, _)| i).rev().find_map(|i| {
    let ja = super::lookup::TOP.get_lookup("MATERIAL")?.get(&rest[..i])?;
    Some((&rest[..i], &rest[i + 1..], ja))
  });
  // できあがる物の名前で、素材ではないもの
  if material.as_ref().is_some_and(|(en, _, _)| matches!(*en, "quicklime" | "potash" | "pearlash" | "lye" | "charcoal" | "coke" | "ash" | "soap")) {
    return None;
  }
  // "crystal glass block" は品物の名前に付く形なので、素材の候補には数えない
  let longer: Vec<_> = starting(materials, rest).into_iter().filter(|(en, _)| !en.ends_with(" block")).collect();
  let ends: Vec<_> = match &material {
    Some((_, tail, _)) if !tail.is_empty() => {
      starting(items, tail).into_iter().filter(|(en, _)| &c[2] != "Assemble" || en.starts_with("ballista arrow")).collect()
    }
    _ => Vec::new(),
  };
  let same = |list: &[&(String, String)]| list.first().is_some_and(|first| list.iter().all(|x| x.1 == first.1));
  let what = match material {
    // 素材も品物も決まった
    Some((en, _, _)) if longer.is_empty() && same(&ends) => {
      return job(&format!("{}{en} {}", &c[1], ends[0].0));
    }
    Some((_, _, ja)) if longer.is_empty() => format!("{ja}の…"),
    _ if ends.is_empty() && same(&longer) => format!("{}の…", longer[0].1),
    _ => "…".to_owned(),
  };
  let what = if c.get(4).is_some() { format!("大型の鋸状の{what}") } else { what };
  let count = match c.get(3).map(|m| m.as_str()) {
    Some("pair of ") => "一対",
    Some("two ") => "2つ",
    Some("three ") => "3つ",
    Some("four ") => "4つ",
    _ => "",
  };
  let verb = match &c[2] {
    "Forge" => "鍛造する",
    "Make" => "作る",
    _ => "組み立てる",
  };
  Some(format!("{what}を{count}{verb}"))
}

/// "..." で切られた作業名・品物の名前。品物は後ろに品質などの記号が付くことがある（"+iron short sw...+"）
pub(super) fn cut_name(string: &str) -> Option<String> {
  let (stem, end) = string.rsplit_once("...")?;
  if end.is_empty() {
    return cut_job(stem).or_else(|| cut_item(stem));
  }
  let marks = end.chars().all(|ch| !ch.is_alphanumeric() && !ch.is_whitespace());
  cut_item(stem).filter(|_| marks).map(|ja| ja + end)
}

/// 幅に合わせて切られた品物の名前（交易画面の "(black br" → (黒青銅の…）。素材から始まるものだけ。
///
/// 前に付く記号（よそから来た品の "("、品質の "+" "*" など）は残す
pub(super) fn cut_item(stem: &str) -> Option<String> {
  static ITEMS: OnceLock<Vec<(String, String)>> = OnceLock::new();
  static MATERIALS: OnceLock<Vec<(String, String)>> = OnceLock::new();
  let start = stem.find(|ch: char| ch.is_ascii_alphabetic())?;
  let (mark, rest) = (&stem[..start], stem[start..].trim_end().to_lowercase());
  if !mark.starts_with(['(', '-', '+', '*', '≡', '☼', '«']) || rest.len() < 4 {
    return None;
  }
  let materials = MATERIALS.get_or_init(|| names("MATERIAL"));
  let items = ITEMS.get_or_init(|| names("ITEM:NOUN"));
  let material = |en: &str| super::lookup::TOP.get_lookup("MATERIAL")?.get(en);
  let same = |list: &[&(String, String)]| list.first().is_some_and(|first| list.iter().all(|x| x.1 == first.1));
  if let Some(ja) = material(&rest) {
    // "bismuth" の続きは "bismuth bronze" かもしれない
    let more = starting(materials, &format!("{rest} ")).iter().any(|(en, _)| !en.ends_with(" block"));
    return Some(if more { format!("{mark}{ja}…") } else { format!("{mark}{ja}の…") });
  }
  let longer: Vec<_> = starting(materials, &rest).into_iter().filter(|(en, _)| !en.ends_with(" block")).collect();
  if same(&longer) {
    return Some(format!("{mark}{}の…", longer[0].1));
  }
  let (en, tail) = rest.char_indices().filter(|(_, ch)| *ch == ' ').rev().find_map(|(i, _)| {
    material(&rest[..i]).map(|ja| (ja, &rest[i + 1..]))
  })?;
  let ends = starting(items, tail);
  match ends.first() {
    Some(first) if longer.is_empty() && same(&ends) => Some(format!("{mark}{en}の{}…", first.1)),
    Some(_) if longer.is_empty() => Some(format!("{mark}{en}の…")),
    _ => None,
  }
}

/// 切れた作業名のうち、上の並びでないもの（"Weave cloth from pl"）。切れた語を落としながら引く
pub(super) fn cut_job_tail(stem: &str) -> Option<String> {
  let (mut head, _) = stem.trim_end().rsplit_once(' ')?;
  if !rx!(r"^(?:Weave|Encrust|Decorate|Stud|Smelt|Melt|Extract|Process|Mill|Sew|Dye|Spin|Prepare|Construct|Bind|Press|Render|Collect|Cut) ").is_match(stem) {
    return None;
  }
  while head.contains(' ') {
    if let Some(ja) = job(head) {
      return Some(format!("{ja}…"));
    }
    head = head.rsplit_once(' ')?.0;
  }
  None
}

/// 名前の後ろで切れた職業（"Nish Zasitnakas, expe"）。1つに決まるときだけ補う
pub(super) fn cut_profession(tail: &str) -> Option<String> {
  static TITLES: OnceLock<Vec<(String, String)>> = OnceLock::new();
  if tail.len() < 3 {
    return None;
  }
  let titles = TITLES.get_or_init(|| {
    // 役職は人の呼び名の表に無いので足す
    const POSITIONS: [&str; 9] = [
      "expedition leader", "militia commander", "militia captain", "chief medical dwarf", "captain of the guard",
      "manager", "bookkeeper", "broker", "sheriff",
    ];
    let mut titles = names("PERSON:TITLE");
    titles.extend(POSITIONS.iter().filter_map(|en| Some(((*en).to_owned(), ja_term(en)?))));
    titles.sort();
    titles
  });
  let found = starting(titles, &tail.to_lowercase());
  let first = found.first()?;
  found.iter().all(|x| x.1 == first.1).then(|| first.1.clone())
}

/// "12th Limestone, 100" → 100年石灰岩の月12日
fn date(s: &str) -> Option<String> {
  let (day, year) = s.rsplit_once(", ")?;
  if !year.bytes().all(|b| b.is_ascii_digit()) {
    return None;
  }
  Some(format!("{year}年{}", ja_term(day)?))
}

/// 大文字・小文字で意味が分かれる語。辞書は大文字と小文字を区別しないので、ここで先に受ける
pub(super) fn exact(s: &str) -> Option<&'static str> {
  match s {
    "Date" => Some("日付"),        // 小文字の date は植物（デーツ）
    "Feet" => Some("足"),          // 小文字の feet は詩の音歩
    "patient" => Some("辛抱強い"), // 感情。大文字の Patient は性格（辞書にある）
    _ => None,
  }
}

fn apply(rules: &'static [Rule], cache: &'static OnceLock<Vec<Regex>>, s: &str) -> Option<String> {
  let list = cache.get_or_init(|| rules.iter().map(|(re, _)| Regex::new(re).unwrap()).collect());
  list.iter().zip(rules).find_map(|(re, (_, f))| f(&re.captures(s)?))
}

/// 1文の通知。同じ通知がまとめられたときの末尾の " x3" は呼び出し側（split_repeat）で外しておく
pub(crate) fn sentence(s: &str) -> Option<String> {
  static CACHE: OnceLock<Vec<Regex>> = OnceLock::new();
  let s = s.trim();
  // 1文だけを受ける。2文以上の並びを差し込みが飲み込まないようにする
  if s.len() < 12 || s.len() > 400 || s.contains(".  ") || s.contains("!  ") {
    return None;
  }
  apply(SENTENCE_RULES, &CACHE, s)
}

/// 文ではない見出し・品物の名前。ほかのどの処理でも訳せなかったときに使う
pub(super) fn label(s: &str) -> Option<String> {
  static CACHE: OnceLock<Vec<Regex>> = OnceLock::new();
  apply(LABEL_RULES, &CACHE, s).or_else(|| term(s))
}

/// 折り返して描かれた行をつないだものが、通知などの決まった形になっているか。
///
/// 折り返す位置は窓の大きさや文字の拡大率で変わり、行末の空白が削られることもあるので、
/// 「次の行が小文字で始まる」だけでは人名の途中で折り返された文をつなげない。形が決まっている文なら確実に見分けられる
pub(super) fn joined(s: &str) -> Option<String> {
  if let Some((body, count)) = split_repeat(s) {
    return sentence(body).map(|ja| format!("{ja}{count}"));
  }
  if s.ends_with("...") {
    return if s.contains(" keeps muttering ") { label(s) } else { None };
  }
  sentence(s)
}

/// "… has been completed. x24" を本文と " x24" に分ける
pub(crate) fn split_repeat(s: &str) -> Option<(&str, &str)> {
  let m = rx!(r"[.!?]( x\d+)\s*$").captures(s)?.get(1)?;
  Some((&s[..m.start()], m.as_str()))
}
