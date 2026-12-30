use crate::offsets;

/// タイル番号の画像の、左上の画素の色
pub fn texture_pixel(addr: usize, tile: u32) -> Option<super::common::Color> {
  use sdl2::sys as sdl;
  let base = addr + offsets::FIELDS.get("enabler.textures")?;
  let (begin, end): (usize, usize) = (raw::read(base), raw::read(base + 8));
  let slot = begin.checked_add(tile as usize * 8)?;
  if begin == 0 || slot + 8 > end {
    return None;
  }
  let surface = raw::read::<usize>(slot) as *mut sdl::SDL_Surface;
  unsafe {
    if surface.is_null() || (*surface).pixels.is_null() || (*(*surface).format).BytesPerPixel != 4 {
      return None;
    }
    let pixel = (*surface).pixels as *const u32;
    let (mut r, mut g, mut b) = (0, 0, 0);
    sdl::SDL_GetRGB(pixel.read_unaligned(), (*surface).format, &mut r, &mut g, &mut b);
    Some(super::common::Color::rgb(r, g, b))
  }
}

pub fn get_curses_surface(addr: usize, code: u8) -> usize {
  let texture_base: usize = raw::read(addr + offsets::FIELDS.get("enabler.textures").unwrap());
  raw::read(texture_base + (code as usize * 8))
}
