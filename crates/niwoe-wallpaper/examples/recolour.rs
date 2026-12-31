//! NIWOE's own wallpaper in the colours of another colour world: every
//! colour keeps its lightness, only the hue turns. How the pictures in
//! `themes/*/assets` were made (`assets/wallpapers/README.md`):
//! `cargo run --release -p niwoe-wallpaper --example recolour -- IN.png
//! OUT.jpg LEAF MAIN CHROMA`, hues in degrees (OKLCH).

use image::{codecs::jpeg::JpegEncoder, RgbImage};

/// The hues of the leaf and of everything blue in the picture.
const LEAF: f32 = 148.0;
const BLUE: f32 = 250.0;
/// Few steps of a dark gradient survive a weaker compression.
const QUALITY: u8 = 95;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [from, to, leaf, blue, chroma] = &args[..] else {
        panic!("IN.png OUT.jpg LEAF MAIN CHROMA");
    };
    let number = |text: &String| text.parse::<f32>().expect("a number");
    let (leaf, blue, chroma) = (number(leaf), number(blue), number(chroma));
    let mut picture: RgbImage = image::open(from).expect("the picture").into_rgb8();
    for pixel in picture.pixels_mut() {
        let [l, a, b] = lab(pixel.0);
        let (c, hue) = (a.hypot(b), b.atan2(a).to_degrees().rem_euclid(360.0));
        // Between leaf and blue the hues follow in between.
        let part = (hue - LEAF) / (BLUE - LEAF);
        let part = if part < -1.0 {
            part + 360.0 / (BLUE - LEAF)
        } else {
            part
        };
        let hue = (leaf + (blue - leaf) * part.clamp(-0.1, 1.15)).to_radians();
        pixel.0 = rgb(l, c * chroma, hue);
    }
    let out = std::io::BufWriter::new(std::fs::File::create(to).expect("the new file"));
    JpegEncoder::new_with_quality(out, QUALITY)
        .encode_image(&picture)
        .expect("written");
}

fn lab([r, g, b]: [u8; 3]) -> [f32; 3] {
    let line = |v: u8| {
        let s = f32::from(v) / 255.0;
        if s <= 0.04045 {
            s / 12.92
        } else {
            ((s + 0.055) / 1.055).powf(2.4)
        }
    };
    let (r, g, b) = (line(r), line(g), line(b));
    let l = (0.412_221_47 * r + 0.536_332_55 * g + 0.051_445_995 * b).cbrt();
    let m = (0.211_903_5 * r + 0.680_699_5 * g + 0.107_396_96 * b).cbrt();
    let s = (0.088_302_46 * r + 0.281_718_85 * g + 0.629_978_7 * b).cbrt();
    [
        0.210_454_26 * l + 0.793_617_8 * m - 0.004_072_047 * s,
        1.977_998_5 * l - 2.428_592_2 * m + 0.450_593_7 * s,
        0.025_904_037 * l + 0.782_771_77 * m - 0.808_675_77 * s,
    ]
}

/// Back to a screen colour; one the screen cannot show gets paler.
fn rgb(l: f32, mut chroma: f32, hue: f32) -> [u8; 3] {
    loop {
        let (a, b) = (chroma * hue.cos(), chroma * hue.sin());
        let x = (l + 0.396_337_78 * a + 0.215_803_76 * b).powi(3);
        let y = (l - 0.105_561_346 * a - 0.063_854_17 * b).powi(3);
        let z = (l - 0.089_484_18 * a - 1.291_485_5 * b).powi(3);
        let color = [
            4.076_741_7 * x - 3.307_711_6 * y + 0.230_969_94 * z,
            -1.268_438 * x + 2.609_757_4 * y - 0.341_319_38 * z,
            -0.004_196_086_3 * x - 0.703_418_6 * y + 1.707_614_7 * z,
        ];
        if chroma < 0.002 || color.iter().all(|c| (-0.0005..=1.0005).contains(c)) {
            return color.map(|c| {
                let c = c.clamp(0.0, 1.0);
                let s = if c <= 0.003_130_8 {
                    c * 12.92
                } else {
                    1.055 * c.powf(1.0 / 2.4) - 0.055
                };
                (s * 255.0).round() as u8
            });
        }
        chroma *= 0.95;
    }
}
