use std::collections::HashMap;
use std::io::Read;
use std::sync::{LazyLock, OnceLock};

use base64::Engine;
use flate2::read::ZlibDecoder;

use crate::assets_data::{
    BANK_LOGOS_RAW, FONT_ATLAS_BASELINE, FONT_ATLAS_BOLD_B64, FONT_ATLAS_EM,
    FONT_ATLAS_REGULAR_B64, NAPAS_LOGO_RAW, RawLogoSpec,
};

pub struct DecodedLogo {
    pub display_w: u32,
    pub display_h: u32,
    pub visual_cy: f64,
    pub png_b64: &'static str,
    pub width: usize,
    pub height: usize,
    pub rgb: Vec<u8>,
    pub plte: Vec<u8>,
}

pub struct Glyph {
    pub adv: f64,
    pub ox: i32,
    pub oy: i32,
    pub w: usize,
    pub h: usize,
    pub px: Vec<u8>,
}

pub struct FontAtlas {
    pub em: f64,
    pub baseline: f64,
    pub regular: HashMap<u32, Glyph>,
    pub bold: HashMap<u32, Glyph>,
}

pub struct CardPalette {
    pub plte_chunk: Vec<u8>,
    pub lut15: Box<[u8; 32768]>,
}

const BG_RGB: [u8; 3] = [255, 255, 255];
const FG_RGB: [u8; 3] = [0, 0, 0];
const BORDER_RGB: [u8; 3] = [0, 89, 148]; // #005994
const DIVIDER_RGB: [u8; 3] = [213, 220, 228]; // #D5DCE4
const DARK_TEXT_RGB: [u8; 3] = [15, 23, 42]; // #0F172A
const MUTED_TEXT_RGB: [u8; 3] = [100, 116, 139]; // #64748B

fn decode_png_logo(spec: &RawLogoSpec) -> DecodedLogo {
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(spec.png_b64)
        .expect("valid embedded logo base64");

    let mut pos = 8usize;
    let mut width = 0usize;
    let mut height = 0usize;
    let mut plte: Vec<u8> = Vec::new();
    let mut idat: Vec<u8> = Vec::new();

    while pos + 12 <= bytes.len() {
        let len = u32::from_be_bytes([bytes[pos], bytes[pos + 1], bytes[pos + 2], bytes[pos + 3]])
            as usize;
        let chunk_type = &bytes[pos + 4..pos + 8];
        let data = &bytes[pos + 8..pos + 8 + len];
        match chunk_type {
            b"IHDR" => {
                width = u32::from_be_bytes([data[0], data[1], data[2], data[3]]) as usize;
                height = u32::from_be_bytes([data[4], data[5], data[6], data[7]]) as usize;
            }
            b"PLTE" => {
                plte.extend_from_slice(data);
            }
            b"IDAT" => {
                idat.extend_from_slice(data);
            }
            b"IEND" => break,
            _ => {}
        }
        pos += 12 + len;
    }

    let mut decoder = ZlibDecoder::new(&idat[..]);
    let mut raw = Vec::with_capacity(height * (1 + width));
    decoder
        .read_to_end(&mut raw)
        .expect("valid embedded logo zlib stream");

    let stride = 1 + width;
    let mut rgb = vec![0u8; width * height * 3];
    for y in 0..height {
        let src_off = y * stride + 1;
        let dst_off = y * width * 3;
        for x in 0..width {
            let p_idx = (raw[src_off + x] as usize) * 3;
            let o = dst_off + x * 3;
            rgb[o] = plte[p_idx];
            rgb[o + 1] = plte[p_idx + 1];
            rgb[o + 2] = plte[p_idx + 2];
        }
    }

    DecodedLogo {
        display_w: spec.display_w,
        display_h: spec.display_h,
        visual_cy: spec.visual_cy,
        png_b64: spec.png_b64,
        width,
        height,
        rgb,
        plte,
    }
}

fn build_card_palette(napas: Option<&DecodedLogo>, bank: Option<&DecodedLogo>) -> CardPalette {
    let mut colors: Vec<[u8; 3]> = Vec::with_capacity(160);
    colors.push(BG_RGB); // 0
    colors.push(FG_RGB); // 1

    fn push_ramp(colors: &mut Vec<[u8; 3]>, target: [u8; 3]) {
        for step in 1..=8 {
            let a = (step as f64) / 8.0;
            let inv = 1.0 - a;
            colors.push([
                ((target[0] as f64) * a + (BG_RGB[0] as f64) * inv).round() as u8,
                ((target[1] as f64) * a + (BG_RGB[1] as f64) * inv).round() as u8,
                ((target[2] as f64) * a + (BG_RGB[2] as f64) * inv).round() as u8,
            ]);
        }
    }

    push_ramp(&mut colors, BORDER_RGB); // 2..9
    colors.push(DIVIDER_RGB); // 10
    push_ramp(&mut colors, DARK_TEXT_RGB); // 11..18
    push_ramp(&mut colors, MUTED_TEXT_RGB); // 19..26

    let mut seen = std::collections::HashSet::with_capacity(256);
    for c in &colors {
        seen.insert(((c[0] as u32) << 16) | ((c[1] as u32) << 8) | (c[2] as u32));
    }

    let mut add_plte = |plte_bytes: &[u8]| {
        let mut i = 0;
        while i + 2 < plte_bytes.len() && colors.len() < 256 {
            let r = plte_bytes[i];
            let g = plte_bytes[i + 1];
            let b = plte_bytes[i + 2];
            let key = ((r as u32) << 16) | ((g as u32) << 8) | (b as u32);
            if seen.insert(key) {
                colors.push([r, g, b]);
            }
            i += 3;
        }
    };

    if let Some(n) = napas {
        add_plte(&n.plte);
    }
    if let Some(b) = bank {
        add_plte(&b.plte);
    }

    let mut plte_chunk = Vec::with_capacity(colors.len() * 3);
    for c in &colors {
        plte_chunk.extend_from_slice(c);
    }

    let mut lut15 = Box::new([0u8; 32768]);
    for r5 in 0..32usize {
        let r = ((r5 << 3) | (r5 >> 2)) as i32;
        for g5 in 0..32usize {
            let g = ((g5 << 3) | (g5 >> 2)) as i32;
            for b5 in 0..32usize {
                let b = ((b5 << 3) | (b5 >> 2)) as i32;
                let mut best = 0u8;
                let mut best_dist = i32::MAX;
                for (idx, c) in colors.iter().enumerate() {
                    let dr = r - (c[0] as i32);
                    let dg = g - (c[1] as i32);
                    let db = b - (c[2] as i32);
                    let d = dr * dr + dg * dg + db * db;
                    if d < best_dist {
                        best_dist = d;
                        best = idx as u8;
                        if d == 0 {
                            break;
                        }
                    }
                }
                lut15[(r5 << 10) | (g5 << 5) | b5] = best;
            }
        }
    }

    CardPalette { plte_chunk, lut15 }
}

fn decode_font_weight(b64: &str) -> HashMap<u32, Glyph> {
    let compressed = base64::engine::general_purpose::STANDARD
        .decode(b64)
        .expect("valid font atlas base64");
    let mut decoder = ZlibDecoder::new(&compressed[..]);
    let mut buf = Vec::new();
    decoder
        .read_to_end(&mut buf)
        .expect("valid font atlas zlib stream");

    let count = u16::from_le_bytes([buf[0], buf[1]]) as usize;
    let mut glyphs = HashMap::with_capacity(count);
    let mut meta_pos = 2usize;
    let mut alpha_nib_off = (2 + count * 8) * 2;

    for _ in 0..count {
        let code = u16::from_le_bytes([buf[meta_pos], buf[meta_pos + 1]]) as u32;
        let adv = (u16::from_le_bytes([buf[meta_pos + 2], buf[meta_pos + 3]]) as f64) / 16.0;
        let ox = (buf[meta_pos + 4] as i8) as i32;
        let oy = (buf[meta_pos + 5] as i8) as i32;
        let w = buf[meta_pos + 6] as usize;
        let h = buf[meta_pos + 7] as usize;
        meta_pos += 8;

        let total_px = w * h;
        let mut px = vec![0u8; total_px];
        for (k, item) in px.iter_mut().enumerate() {
            let nib = alpha_nib_off + k;
            let b = buf[nib >> 1];
            *item = if (nib & 1) == 0 { b >> 4 } else { b & 0x0f };
        }
        alpha_nib_off += total_px + (total_px & 1);
        glyphs.insert(code, Glyph { adv, ox, oy, w, h, px });
    }
    glyphs
}

pub struct BankAssetSlot {
    pub spec_idx: usize,
    logo: OnceLock<DecodedLogo>,
    palette: OnceLock<CardPalette>,
}

impl BankAssetSlot {
    pub fn logo(&self) -> &DecodedLogo {
        self.logo
            .get_or_init(|| decode_png_logo(&BANK_LOGOS_RAW[self.spec_idx]))
    }

    pub fn palette(&self) -> &CardPalette {
        self.palette
            .get_or_init(|| build_card_palette(Some(napas_logo()), Some(self.logo())))
    }
}

static NAPAS_DECODED: LazyLock<DecodedLogo> = LazyLock::new(|| decode_png_logo(&NAPAS_LOGO_RAW));
static NO_LOGO_PALETTE: LazyLock<CardPalette> = LazyLock::new(|| build_card_palette(None, None));
static FONT_ATLAS: LazyLock<FontAtlas> = LazyLock::new(|| FontAtlas {
    em: FONT_ATLAS_EM,
    baseline: FONT_ATLAS_BASELINE,
    regular: decode_font_weight(FONT_ATLAS_REGULAR_B64),
    bold: decode_font_weight(FONT_ATLAS_BOLD_B64),
});
static BANK_SLOTS: LazyLock<HashMap<&'static str, BankAssetSlot>> = LazyLock::new(|| {
    let mut map = HashMap::with_capacity(BANK_LOGOS_RAW.len());
    for (idx, spec) in BANK_LOGOS_RAW.iter().enumerate() {
        map.insert(
            spec.bin,
            BankAssetSlot {
                spec_idx: idx,
                logo: OnceLock::new(),
                palette: OnceLock::new(),
            },
        );
    }
    map
});

pub fn napas_logo() -> &'static DecodedLogo {
    &NAPAS_DECODED
}

pub fn no_logo_palette() -> &'static CardPalette {
    &NO_LOGO_PALETTE
}

pub fn font_atlas() -> &'static FontAtlas {
    &FONT_ATLAS
}

pub fn get_bank_slot(bin: &str) -> Option<&'static BankAssetSlot> {
    BANK_SLOTS.get(bin)
}

pub fn warmup_core_assets() {
    let _ = napas_logo();
    let _ = no_logo_palette();
    let _ = font_atlas();
    // Warm up top popular banks immediately so first requests have 0 cold-init cost
    for bin in ["970422", "970436", "970407", "970415", "970418", "970416", "970405", "970432"] {
        if let Some(slot) = get_bank_slot(bin) {
            let _ = slot.palette();
        }
    }
}
