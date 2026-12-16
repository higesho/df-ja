#[derive(Debug, Default)]
pub struct Wrapper<'a> {
  pub prefix: &'a str,
  pub suffix: &'a str,
}

pub type UnwrapResult<'a> = (&'a str, Wrapper<'a>);

impl<'a> Wrapper<'a> {
  pub fn unwrap(remaining: &'a str, prefix_len: usize, suffix_len: usize) -> UnwrapResult<'a> {
    // 前後の長さが重なる、または文字の途中を指すときは何も外さない。
    // ここで切ると落ちるので、長さの数え方を間違えても落とさないための歯止め
    if prefix_len + suffix_len > remaining.len()
      || !remaining.is_char_boundary(prefix_len)
      || !remaining.is_char_boundary(remaining.len() - suffix_len)
    {
      log::debug!("印の長さが合いません（外さずに進みます）: {remaining:?} 前={prefix_len} 後={suffix_len}");
      return (remaining, Self::default());
    }
    let mut remaining = remaining;
    let prefix;
    let suffix;

    (prefix, remaining) = remaining.split_at(prefix_len);
    (remaining, suffix) = remaining.split_at(remaining.len() - suffix_len);

    (remaining, Self { prefix, suffix })
  }

  pub fn wrap(&self, text: &str) -> String {
    format!("{}{}{}", self.prefix, text, self.suffix)
  }
}
