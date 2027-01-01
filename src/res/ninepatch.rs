use crate::cursor::Cursor;
use std::io::Write;
const COLOR_TICK: u8 = 0x00;
// Alpha values for which OpenJDK's PNG unpremultiplication rounds an exact
// half-way quotient down; matching ImageIO requires the same tie-break.
const TIE_DOWN: [u8; 51] = [
    22, 26, 36, 38, 46, 52, 54, 56, 70, 74, 84, 86, 88, 90, 92, 94, 104, 108, 110, 114, 118, 130,
    138, 142, 144, 150, 152, 154, 156, 158, 166, 168, 172, 174, 176, 184, 188, 194, 196, 200, 206,
    214, 218, 222, 230, 232, 236, 242, 248, 250, 254,
];
fn unpremultiply(c: u8, a: u8) -> u8 {
    let av = a as u32;
    let premult = (c as u32 * av + 127) / 255;
    let numer = premult * 255;
    let tie_down = av % 2 == 0 && numer % av == av / 2 && TIE_DOWN.binary_search(&a).is_ok();
    let v = if tie_down {
        (numer + av / 2 - 1) / av
    } else {
        (numer + av / 2) / av
    };
    v.min(255) as u8
}
struct NinePatchData {
    padding_left: i32,
    padding_right: i32,
    padding_top: i32,
    padding_bottom: i32,
    x_divs: Vec<i32>,
    y_divs: Vec<i32>,
}
struct LayoutBounds {
    left: i32,
    right: i32,
    top: i32,
    bottom: i32,
}
pub fn decode_nine_patch(data: &[u8]) -> Option<Vec<u8>> {
    let np = find_nine_patch_data(data)?;
    let lb = find_layout_bounds(data);
    let decoder = png::Decoder::new(std::io::Cursor::new(data));
    let mut reader = decoder.read_info().ok()?;
    let raw_info = reader.info().clone();
    let mut buf = vec![0u8; reader.output_buffer_size()];
    let info = reader.next_frame(&mut buf).ok()?;
    let w = info.width as usize;
    let h = info.height as usize;
    let channels = info.color_type.samples();
    let palette: Option<Vec<[u8; 4]>> = if info.color_type == png::ColorType::Indexed {
        match (&raw_info.palette, &raw_info.trns) {
            (Some(plte), trns) => {
                let trns = trns.clone().unwrap_or_default();
                Some(
                    plte.chunks_exact(3)
                        .enumerate()
                        .map(|(i, c)| {
                            let a = trns.get(i).copied().unwrap_or(255);
                            [c[0], c[1], c[2], a]
                        })
                        .collect(),
                )
            }
            _ => None,
        }
    } else {
        None
    };
    let dw = w.checked_add(2)?;
    let dh = h.checked_add(2)?;
    let dst_len = dw.checked_mul(dh)?.checked_mul(4)?;
    let mut dst = Vec::new();
    dst.try_reserve_exact(dst_len).ok()?;
    dst.resize(dst_len, 0u8);
    for y in 0..h {
        for x in 0..w {
            let sp = y.checked_mul(w)?.checked_add(x)?.checked_mul(channels)?;
            let sample = buf.get(sp..sp.checked_add(channels)?)?;
            let dp = y
                .checked_add(1)?
                .checked_mul(dw)?
                .checked_add(x.checked_add(1)?)?
                .checked_mul(4)?;
            let pixel = dst.get_mut(dp..dp.checked_add(4)?)?;
            let (r, g, b, a) = match info.color_type {
                png::ColorType::Rgba => (sample[0], sample[1], sample[2], sample[3]),
                png::ColorType::Rgb => (sample[0], sample[1], sample[2], 255),
                png::ColorType::Grayscale => (sample[0], sample[0], sample[0], 255),
                png::ColorType::GrayscaleAlpha => (sample[0], sample[0], sample[0], sample[1]),
                png::ColorType::Indexed => {
                    let idx = sample[0] as usize;
                    match palette.as_ref().and_then(|p| p.get(idx)) {
                        Some(rgba) => (rgba[0], rgba[1], rgba[2], rgba[3]),
                        None => (0, 0, 0, 0),
                    }
                }
            };
            let direct_copy = info.color_type == png::ColorType::GrayscaleAlpha;
            if direct_copy {
                pixel.copy_from_slice(&[r, g, b, a]);
            } else if a == 0 {
                pixel.copy_from_slice(&[0, 0, 0, 0]);
            } else {
                pixel.copy_from_slice(&[
                    unpremultiply(r, a),
                    unpremultiply(g, a),
                    unpremultiply(b, a),
                    a,
                ]);
            }
        }
    }
    draw_h_line(
        &mut dst,
        dw,
        h + 1,
        np.padding_left.saturating_add(1),
        (w as i32).saturating_sub(np.padding_right),
    );
    draw_v_line(
        &mut dst,
        dw,
        dh,
        w + 1,
        np.padding_top.saturating_add(1),
        (h as i32).saturating_sub(np.padding_bottom),
    );
    if np.x_divs.is_empty() {
        draw_h_line(&mut dst, dw, 0, 1, w as i32);
    } else {
        let mut i = 0;
        while i + 1 < np.x_divs.len() {
            draw_h_line(
                &mut dst,
                dw,
                0,
                np.x_divs[i].saturating_add(1),
                np.x_divs[i + 1],
            );
            i += 2;
        }
    }
    if np.y_divs.is_empty() {
        draw_v_line(&mut dst, dw, dh, 0, 1, h as i32);
    } else {
        let mut i = 0;
        while i + 1 < np.y_divs.len() {
            draw_v_line(
                &mut dst,
                dw,
                dh,
                0,
                np.y_divs[i].saturating_add(1),
                np.y_divs[i + 1],
            );
            i += 2;
        }
    }
    if let Some(lb) = lb {
        let red = [0xFF, 0x00, 0x00, 0xFF];
        let left = lb.left.clamp(0, dw as i32);
        for i in 0..left {
            let x = 1 + i;
            if (x as usize) < dw {
                set_pixel(&mut dst, dw, x as usize, h + 1, red);
            }
        }
        let right = lb.right.clamp(0, w as i32 + 1);
        for i in 0..right {
            let x = (w as i32 - i) as usize;
            if x < dw {
                set_pixel(&mut dst, dw, x, h + 1, red);
            }
        }
        let top = lb.top.clamp(0, dh as i32);
        for i in 0..top {
            let y = 1 + i;
            if (y as usize) < dh {
                set_pixel(&mut dst, dw, w + 1, y as usize, red);
            }
        }
        let bottom = lb.bottom.clamp(0, h as i32 + 1);
        for i in 0..bottom {
            let y = (h as i32 - i) as usize;
            if y < dh {
                set_pixel(&mut dst, dw, w + 1, y, red);
            }
        }
    }
    encode_png_rgba(dw, dh, &dst)
}
fn zlib_compress_level4(data: &[u8]) -> Option<Vec<u8>> {
    let mut enc = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::new(4));
    enc.write_all(data).ok()?;
    enc.finish().ok()
}
fn crc32(data: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &b in data {
        crc ^= b as u32;
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xEDB8_8320u32 & mask);
        }
    }
    !crc
}
fn write_png_chunk(out: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
    out.extend_from_slice(&(data.len() as u32).to_be_bytes());
    out.extend_from_slice(kind);
    out.extend_from_slice(data);
    let mut crc_input = Vec::with_capacity(4 + data.len());
    crc_input.extend_from_slice(kind);
    crc_input.extend_from_slice(data);
    out.extend_from_slice(&crc32(&crc_input).to_be_bytes());
}
fn encode_png_rgba(w: usize, h: usize, rgba: &[u8]) -> Option<Vec<u8>> {
    let row_bytes = w.checked_mul(4)?;
    let raw_len = h.checked_mul(row_bytes.checked_add(1)?)?;
    let mut raw = Vec::new();
    raw.try_reserve_exact(raw_len).ok()?;
    for y in 0..h {
        let start = y.checked_mul(row_bytes)?;
        let end = start.checked_add(row_bytes)?;
        raw.push(0);
        raw.extend_from_slice(rgba.get(start..end)?);
    }
    let compressed = zlib_compress_level4(&raw)?;
    let mut out = Vec::new();
    out.extend_from_slice(b"\x89PNG\r\n\x1a\n");
    let mut ihdr = Vec::with_capacity(13);
    ihdr.extend_from_slice(&(w as u32).to_be_bytes());
    ihdr.extend_from_slice(&(h as u32).to_be_bytes());
    ihdr.extend_from_slice(&[8, 6, 0, 0, 0]);
    write_png_chunk(&mut out, b"IHDR", &ihdr);
    write_png_chunk(&mut out, b"IDAT", &compressed);
    write_png_chunk(&mut out, b"IEND", &[]);
    Some(out)
}
fn set_pixel(dst: &mut [u8], dw: usize, x: usize, y: usize, rgba: [u8; 4]) {
    let Some(dp) = y
        .checked_mul(dw)
        .and_then(|v| v.checked_add(x))
        .and_then(|v| v.checked_mul(4))
    else {
        return;
    };
    let Some(end) = dp.checked_add(4) else {
        return;
    };
    if let Some(pixel) = dst.get_mut(dp..end) {
        pixel.copy_from_slice(&rgba);
    }
}
fn draw_h_line(dst: &mut [u8], dw: usize, y: usize, x1: i32, x2: i32) {
    let Some(max_x) = dw.checked_sub(1).and_then(|v| i32::try_from(v).ok()) else {
        return;
    };
    let x2 = x2.min(max_x);
    let mut x = x1.max(0);
    while x <= x2 {
        set_pixel(
            dst,
            dw,
            x as usize,
            y,
            [COLOR_TICK, COLOR_TICK, COLOR_TICK, 255],
        );
        x += 1;
    }
}
fn draw_v_line(dst: &mut [u8], dw: usize, dh: usize, x: usize, y1: i32, y2: i32) {
    let Some(max_y) = dh.checked_sub(1).and_then(|v| i32::try_from(v).ok()) else {
        return;
    };
    let y2 = y2.min(max_y);
    let mut y = y1.max(0);
    while y <= y2 {
        set_pixel(
            dst,
            dw,
            x,
            y as usize,
            [COLOR_TICK, COLOR_TICK, COLOR_TICK, 255],
        );
        y += 1;
    }
}
fn be_u32(c: &mut Cursor) -> Option<u32> {
    let mut b = [0u8; 4];
    for i in 0..4 {
        b[i] = c.read_u8().ok()?;
    }
    Some(u32::from_be_bytes(b))
}
fn find_nine_patch_data(data: &[u8]) -> Option<NinePatchData> {
    let mut c = Cursor::new(data);
    let _ = c.skip(8);
    loop {
        let size = be_u32(&mut c)?;
        let magic = be_u32(&mut c)?;
        if magic == 0x6E705463 {
            return Some(read_nine_patch_chunk(&mut c));
        }
        let _ = c.skip((size as usize).saturating_add(4));
    }
}
fn read_nine_patch_chunk(c: &mut Cursor) -> NinePatchData {
    let _was_deserialized = c.read_u8().unwrap_or(0);
    let num_x_divs = c.read_u8().unwrap_or(0) as usize;
    let num_y_divs = c.read_u8().unwrap_or(0) as usize;
    let _num_colors = c.read_u8().unwrap_or(0);
    let _ = c.skip(8);
    let padding_left = be_i32(c);
    let padding_right = be_i32(c);
    let padding_top = be_i32(c);
    let padding_bottom = be_i32(c);
    let _ = c.skip(4);
    let mut x_divs = Vec::with_capacity(num_x_divs);
    for _ in 0..num_x_divs {
        x_divs.push(be_i32(c));
    }
    let mut y_divs = Vec::with_capacity(num_y_divs);
    for _ in 0..num_y_divs {
        y_divs.push(be_i32(c));
    }
    NinePatchData {
        padding_left,
        padding_right,
        padding_top,
        padding_bottom,
        x_divs,
        y_divs,
    }
}
fn be_i32(c: &mut Cursor) -> i32 {
    let mut b = [0u8; 4];
    for i in 0..4 {
        b[i] = c.read_u8().unwrap_or(0);
    }
    i32::from_be_bytes(b)
}
fn le_i32(c: &mut Cursor) -> i32 {
    let mut b = [0u8; 4];
    for i in 0..4 {
        b[i] = c.read_u8().unwrap_or(0);
    }
    i32::from_le_bytes(b)
}
fn find_layout_bounds(data: &[u8]) -> Option<LayoutBounds> {
    let mut c = Cursor::new(data);
    let _ = c.skip(8);
    loop {
        let size = be_u32(&mut c)?;
        let magic = be_u32(&mut c)?;
        if magic == 0x6E704C62 {
            let left = le_i32(&mut c);
            let top = le_i32(&mut c);
            let right = le_i32(&mut c);
            let bottom = le_i32(&mut c);
            return Some(LayoutBounds {
                left,
                right,
                top,
                bottom,
            });
        }
        let _ = c.skip((size as usize).saturating_add(4));
    }
}
