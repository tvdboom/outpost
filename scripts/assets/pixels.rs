use image::{ImageBuffer, Rgba, RgbaImage};

pub type FloatImage = ImageBuffer<Rgba<f32>, Vec<f32>>;

pub fn ease(t: f32) -> f32 {
    let t = t.clamp(0., 1.);
    t * t * (3. - 2. * t)
}

pub fn sample(tile: &FloatImage, x: f32, y: f32) -> [f32; 4] {
    let px = x * tile.width() as f32 - 0.5;
    let py = y * tile.height() as f32 - 0.5;
    let left = px.floor();
    let top = py.floor();
    let fx = px - left;
    let fy = py - top;
    let mut color = [0.; 4];
    for (dx, dy, weight) in [
        (0, 0, (1. - fx) * (1. - fy)),
        (1, 0, fx * (1. - fy)),
        (0, 1, (1. - fx) * fy),
        (1, 1, fx * fy),
    ] {
        if let Some(pixel) =
            tile.get_pixel_checked((left as i32 + dx) as u32, (top as i32 + dy) as u32)
        {
            for (dst, src) in color.iter_mut().zip(pixel.0) {
                *dst += src * weight;
            }
        }
    }
    color
}

pub fn sprite([r, g, b, alpha]: [f32; 4], visibility: f32) -> Rgba<u8> {
    let scale = if alpha > 0.001 { alpha.recip() } else { 0. };
    Rgba([r * scale, g * scale, b * scale, alpha * visibility].map(byte))
}

pub fn byte(value: f32) -> u8 {
    (value.clamp(0., 1.) * 255.).round() as u8
}

pub fn polygon(image: &mut RgbaImage, points: &[[f32; 2]], color: Rgba<u8>) {
    let bounds = |axis| {
        let min = points.iter().map(|p| p[axis]).fold(f32::INFINITY, f32::min);
        let max = points
            .iter()
            .map(|p| p[axis])
            .fold(f32::NEG_INFINITY, f32::max);
        min as u32..=max.ceil() as u32
    };
    let (width, height) = image.dimensions();
    for row in bounds(1).take_while(|y| *y < height) {
        let y = row as f32;
        for col in bounds(0).take_while(|x| *x < width) {
            let x = col as f32;
            let inside = points.iter().zip(points.iter().cycle().skip(1)).fold(
                false,
                |inside, (&[ax, ay], &[bx, by])| {
                    inside ^ ((ay > y) != (by > y) && x < (bx - ax) * (y - ay) / (by - ay) + ax)
                },
            );
            if inside {
                image.put_pixel(col, row, color);
            }
        }
    }
}

pub fn ellipse(image: &mut RgbaImage, x: f32, y: f32, rx: f32, ry: f32, color: Rgba<u8>) {
    if rx <= 0. || ry <= 0. {
        return;
    }
    let right = ((x + rx).ceil() as u32).min(image.width() - 1);
    let bottom = ((y + ry).ceil() as u32).min(image.height() - 1);
    for row in (y - ry) as u32..=bottom {
        for col in (x - rx) as u32..=right {
            if ((col as f32 - x) / rx).powi(2) + ((row as f32 - y) / ry).powi(2) <= 1. {
                image.put_pixel(col, row, color);
            }
        }
    }
}
