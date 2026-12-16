use regex::Regex;

const C_NOT_OWNER: &str = r"\$";
const C_ON_FIRE: &str = "‼";
// 2文字の "XX" を先に試す（"[xX]|XX" の順だと1文字しか取れず "X(…)X" が残る）
const S_WEAR: &str = "XX|[xX]";
const CL_OFF_SITE: &str = r"\(";
const CR_OFF_SITE: &str = r"\)";
const CL_UNCLAIM: &str = r"\{";
const CR_UNCLAIM: &str = r"\}";
const C_QUALITY: &str = "[-+*≡☼]";
const CL_DECOR: &str = "«";
const CR_DECOR: &str = "»";
const CL_MAGIC: &str = "◄";
const CR_MAGIC: &str = "►";

const TOKEN_COUNT: usize = 10;
#[static_init::dynamic]
static DESIGNATION_PREFIX_REGEX: Regex = Regex::new(&format!("^({C_NOT_OWNER})?({C_ON_FIRE})?({S_WEAR})?({CL_OFF_SITE})?({CL_UNCLAIM})?(?:({C_QUALITY})?({CL_DECOR}))?({CL_MAGIC})?({C_QUALITY})?")).unwrap();
#[static_init::dynamic]
static DESIGNATION_SUFFIX_REGEX: Regex = Regex::new(&format!("({C_QUALITY})?({CR_MAGIC})?(?:({CR_DECOR})({C_QUALITY})?)?({CR_UNCLAIM})?({CR_OFF_SITE})?({S_WEAR})?({C_ON_FIRE})?({C_NOT_OWNER})?$")).unwrap();

pub fn unwrap_designation(remaining: &str) -> super::wrapper::UnwrapResult<'_> {
  let mut prefix_len = 0;
  let mut suffix_len = 0;

  // match designation prefix and suffix only if we have at least 3 characters
  if remaining.len() > 2 {
    if let (Some(prefix_match), Some(suffix_match)) = (
      DESIGNATION_PREFIX_REGEX.find(remaining),
      DESIGNATION_SUFFIX_REGEX.find(remaining),
    ) {
      if !prefix_match.is_empty() && !suffix_match.is_empty() {
        let prefix_caps = DESIGNATION_PREFIX_REGEX.captures(remaining).unwrap();
        let suffix_caps = DESIGNATION_SUFFIX_REGEX.captures(remaining).unwrap();
        // 外側から内側へ順に見て、対で付いている印だけを外す。
        // 片側にしか付いていない印に当たったら、その側はそこで打ち切る。
        // 飛ばして内側の印を足すと、長さが文字の途中を指してしまう
        // （"‼XつるはしX" のように ‼ が片側だけのとき、1バイト目で切って落ちていた）
        let mut prefix_open = true;
        let mut suffix_open = true;
        for i in 1..TOKEN_COUNT {
          let prefix_token = prefix_caps.get(i).map_or("", |m| m.as_str());
          let suffix_token = suffix_caps.get(TOKEN_COUNT - i).map_or("", |m| m.as_str());
          let paired = !prefix_token.is_empty()
            && !suffix_token.is_empty()
            && match i {
              1 | 2 | 4 | 5 | 7 | 8 => true,
              _ => prefix_token == suffix_token,
            };
          if paired {
            if prefix_open {
              prefix_len += prefix_token.len();
            }
            if suffix_open {
              suffix_len += suffix_token.len();
            }
          } else {
            if !prefix_token.is_empty() {
              prefix_open = false;
            }
            if !suffix_token.is_empty() {
              suffix_open = false;
            }
          }
        }
      }
    }
  }

  super::wrapper::Wrapper::unwrap(remaining, prefix_len, suffix_len)
}
