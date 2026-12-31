// ResNinePatchStreamDecoder port: converts an embedded (compiled) 9-patch PNG
// back to a source 9-patch PNG with a 1-pixel border.
use crate::cursor::Cursor;

const COLOR_TICK: u8 = 0x00; // black (Java 0xFF000000: opaque black)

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

/// Returns the re-encoded PNG with the 9-patch border drawn, or None when the
/// data has no npTc chunk (a plain PNG).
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

    // Indexed palette (PLTE + optional tRNS).
    let palette: Option<Vec<[u8; 4]>> = if info.color_type == png::ColorType::Indexed {
        match (&raw_info.palette, &raw_info.trns) {
            (Some(plte), trns) => {
                let trns = trns.clone().unwrap_or_default();
                Some(
                    plte
                        .chunks(3)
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

    // Destination image (w+2) x (h+2), RGBA.
    let dw = w + 2;
    let dh = h + 2;
    let mut dst = vec![0u8; dw * dh * 4];
    // Copy source pixels.
    for y in 0..h {
        for x in 0..w {
            let sp = (y * w + x) * channels;
            let dp = ((y + 1) * dw + (x + 1)) * 4;
            let (r, g, b, a) = match info.color_type {
                png::ColorType::Rgba => (buf[sp], buf[sp + 1], buf[sp + 2], buf[sp + 3]),
                png::ColorType::Rgb => (buf[sp], buf[sp + 1], buf[sp + 2], 255),
                png::ColorType::Grayscale => (buf[sp], buf[sp], buf[sp], 255),
                png::ColorType::GrayscaleAlpha => (buf[sp], buf[sp], buf[sp], buf[sp + 1]),
                png::ColorType::Indexed => {
                    let idx = buf[sp] as usize;
                    match palette.as_ref().and_then(|p| p.get(idx)) {
                        Some(rgba) => (rgba[0], rgba[1], rgba[2], rgba[3]),
                        None => (0, 0, 0, 0),
                    }
                }
            };
            dst[dp] = r;
            dst[dp + 1] = g;
            dst[dp + 2] = b;
            dst[dp + 3] = a;
        }
    }

    // Draw the padding lines.
    draw_h_line(&mut dst, dw, h + 1, np.padding_left + 1, w as i32 - np.padding_right);
    draw_v_line(&mut dst, dw, w + 1, np.padding_top + 1, h as i32 - np.padding_bottom);

    // Draw the stretch divs.
    if np.x_divs.is_empty() {
        draw_h_line(&mut dst, dw, 0, 1, w as i32);
    } else {
        let mut i = 0;
        while i + 1 < np.x_divs.len() {
            draw_h_line(&mut dst, dw, 0, np.x_divs[i] + 1, np.x_divs[i + 1]);
            i += 2;
        }
    }
    if np.y_divs.is_empty() {
        draw_v_line(&mut dst, dw, 0, 1, h as i32);
    } else {
        let mut i = 0;
        while i + 1 < np.y_divs.len() {
            draw_v_line(&mut dst, dw, 0, np.y_divs[i] + 1, np.y_divs[i + 1]);
            i += 2;
        }
    }

    // Optical bounds.
    if let Some(lb) = lb {
        let (left, right, top, bottom) = (lb.left, lb.right, lb.top, lb.bottom);
        let red = [0xFF, 0x00, 0x00, 0xFF];
        for i in 0..left {
            let x = 1 + i;
            if (x as usize) < dw {
                set_pixel(&mut dst, dw, x as usize, h + 1, red);
            }
        }
        for i in 0..right {
            let x = (w as i32 - i) as usize;
            if x < dw {
                set_pixel(&mut dst, dw, x, h + 1, red);
            }
        }
        for i in 0..top {
            let y = 1 + i;
            if (y as usize) < dh {
                set_pixel(&mut dst, dw, w + 1, y as usize, red);
            }
        }
        for i in 0..bottom {
            let y = (h as i32 - i) as usize;
            if y < dh {
                set_pixel(&mut dst, dw, w + 1, y, red);
            }
        }
    }

    // Encode.
    let mut out = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut out, dw as u32, dh as u32);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header().ok()?;
        writer.write_image_data(&dst).ok()?;
    }
    Some(out)
}

fn set_pixel(dst: &mut [u8], dw: usize, x: usize, y: usize, rgba: [u8; 4]) {
    let dp = (y * dw + x) * 4;
    if dp + 3 < dst.len() {
        dst[dp..dp + 4].copy_from_slice(&rgba);
    }
}

fn draw_h_line(dst: &mut [u8], dw: usize, y: usize, x1: i32, x2: i32) {
    let mut x = x1.max(0);
    while x <= x2 {
        set_pixel(dst, dw, x as usize, y, [COLOR_TICK, COLOR_TICK, COLOR_TICK, 255]);
        x += 1;
    }
}

fn draw_v_line(dst: &mut [u8], dw: usize, x: usize, y1: i32, y2: i32) {
    let mut y = y1.max(0);
    while y <= y2 {
        set_pixel(dst, dw, x, y as usize, [COLOR_TICK, COLOR_TICK, COLOR_TICK, 255]);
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
    // Chunk walk is big-endian (PNG chunk format).
    let mut c = Cursor::new(data);
    let _ = c.skip(8);
    loop {
        let size = be_u32(&mut c)?;
        let magic = be_u32(&mut c)?;
        if magic == 0x6E705463 {
            // 'npTc'
            return Some(read_nine_patch_chunk(&mut c, size as usize));
        }
        // Skip the chunk data and CRC.
        if c.skip((size + 4) as usize).is_err() {
            return None;
        }
    }
}

/// res_png_9patch chunk layout (big-endian):
/// wasDeserialized u8, numXDivs u8, numYDivs u8, numColors u8 [8 bytes with padding],
/// xDivs offset, yDivs offset, padding offset, colors offset...
/// Layout per NinePatchData.read in apktool: reads ints after the 4 bytes.
fn read_nine_patch_chunk(c: &mut Cursor, _size: usize) -> NinePatchData {
    // Chunk (big-endian): wasDeserialized, numXDivs, numYDivs, numColors,
    // xDivsOffset, yDivsOffset, padding(4), colorsOffset, xDivs[], yDivs[].
    let _was_deserialized = c.read_u8().unwrap_or(0);
    let num_x_divs = c.read_u8().unwrap_or(0) as usize;
    let num_y_divs = c.read_u8().unwrap_or(0) as usize;
    let _num_colors = c.read_u8().unwrap_or(0);
    let _ = c.skip(8); // xDivsOffset, yDivsOffset

    let padding_left = be_i32(c);
    let padding_right = be_i32(c);
    let padding_top = be_i32(c);
    let padding_bottom = be_i32(c);
    let _ = c.skip(4); // colorsOffset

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
            // 'npLb' — values are little-endian (Integer.reverseBytes of a BE read).
            let left = le_i32(&mut c);
            let top = le_i32(&mut c);
            let right = le_i32(&mut c);
            let bottom = le_i32(&mut c);
            return Some(LayoutBounds { left, right, top, bottom });
        }
        if c.skip((size + 4) as usize).is_err() {
            return None;
        }
    }
}
