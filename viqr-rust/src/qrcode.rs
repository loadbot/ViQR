use std::collections::HashMap;
use std::fmt::Write as FmtWrite;
use std::io::Write as IoWrite;
use std::sync::LazyLock;

use flate2::Compression;
use flate2::write::ZlibEncoder;

use crate::assets::{
    BankAssetSlot, CardPalette, DecodedLogo, FontAtlas, font_atlas, napas_logo, no_logo_palette,
};
use crate::qr_tables::{ALIGNMENT_POSITIONS, RS_BLOCK_TABLE};

const MODE_NUMERIC: u8 = 1;
const MODE_ALPHANUMERIC: u8 = 2;
const MODE_BYTE: u8 = 4;

const fn build_alphanum_map() -> [i8; 128] {
    let chars = b"0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ $%*+-./:";
    let mut map = [-1i8; 128];
    let mut i = 0usize;
    while i < chars.len() {
        map[chars[i] as usize] = i as i8;
        i += 1;
    }
    map
}

const ALPHANUM_MAP: [i8; 128] = build_alphanum_map();

const fn build_gf_tables() -> ([u8; 512], [u8; 256]) {
    let mut exp = [0u8; 512];
    let mut log = [0u8; 256];
    let mut x = 1u16;
    let mut i = 0usize;
    while i < 255 {
        exp[i] = x as u8;
        exp[i + 255] = x as u8;
        log[x as usize] = i as u8;
        x <<= 1;
        if (x & 0x100) != 0 {
            x ^= 0x11d;
        }
        i += 1;
    }
    exp[510] = exp[0];
    exp[511] = exp[1];
    (exp, log)
}

const GF_TABLES: ([u8; 512], [u8; 256]) = build_gf_tables();

const fn build_png_crc32_table() -> [u32; 256] {
    let mut table = [0u32; 256];
    let mut i = 0usize;
    while i < 256 {
        let mut c = i as u32;
        let mut k = 0;
        while k < 8 {
            if (c & 1) != 0 {
                c = 0xedb8_8320 ^ (c >> 1);
            } else {
                c >>= 1;
            }
            k += 1;
        }
        table[i] = c;
        i += 1;
    }
    table
}

const PNG_CRC32_TABLE: [u32; 256] = build_png_crc32_table();

fn crc32_png(type_bytes: &[u8; 4], data: &[u8]) -> u32 {
    let mut crc = 0xffff_ffffu32;
    for &b in type_bytes.iter().chain(data.iter()) {
        crc = PNG_CRC32_TABLE[((crc ^ (b as u32)) & 0xff) as usize] ^ (crc >> 8);
    }
    !crc
}

static DATA_CAPACITY_BITS: LazyLock<[usize; 160]> = LazyLock::new(|| {
    let mut caps = [0usize; 160];
    for (i, entry) in RS_BLOCK_TABLE.iter().enumerate() {
        let mut data_bytes = 0usize;
        let mut j = 0;
        while j + 2 < entry.len() {
            data_bytes += entry[j] * entry[j + 2];
            j += 3;
        }
        caps[i] = data_bytes * 8;
    }
    caps
});

static RS_DIVISORS: LazyLock<HashMap<usize, Vec<u8>>> = LazyLock::new(|| {
    let (gf_exp, gf_log) = &GF_TABLES;
    let mut map = HashMap::new();
    for entry in &RS_BLOCK_TABLE {
        let mut j = 0;
        while j + 2 < entry.len() {
            let degree = entry[j + 1] - entry[j + 2];
            map.entry(degree).or_insert_with(|| {
                let mut poly = vec![0u8; degree];
                poly[degree - 1] = 1;
                let mut root = 1u8;
                for _ in 0..degree {
                    for k in 0..degree {
                        poly[k] = if poly[k] != 0 {
                            gf_exp[(gf_log[poly[k] as usize] as usize)
                                + (gf_log[root as usize] as usize)]
                        } else {
                            0
                        };
                        if k + 1 < degree {
                            poly[k] ^= poly[k + 1];
                        }
                    }
                    root = gf_exp[(gf_log[root as usize] as usize) + 1];
                }
                poly
            });
            j += 3;
        }
    }
    map
});

fn compute_rs_remainder(data: &[u8], degree: usize) -> Vec<u8> {
    let (gf_exp, gf_log) = &GF_TABLES;
    let divisor = RS_DIVISORS.get(&degree).expect("precomputed RS divisor");
    let mut rem = vec![0u8; degree];
    for &byte in data {
        let factor = byte ^ rem[0];
        rem.copy_within(1.., 0);
        rem[degree - 1] = 0;
        if factor != 0 {
            let log_factor = gf_log[factor as usize] as usize;
            for j in 0..degree {
                let d = divisor[j];
                if d != 0 {
                    rem[j] ^= gf_exp[(gf_log[d as usize] as usize) + log_factor];
                }
            }
        }
    }
    rem
}

const fn get_char_count_bits(mode: u8, version_group: usize) -> usize {
    match mode {
        MODE_NUMERIC => match version_group {
            0 => 10,
            1 => 12,
            _ => 14,
        },
        MODE_ALPHANUMERIC => match version_group {
            0 => 9,
            1 => 11,
            _ => 13,
        },
        _ => match version_group {
            0 => 8,
            _ => 16,
        },
    }
}

struct QrToken {
    code: u32,
    is_num: bool,
    alpha_val: i8,
    bytes_len: usize,
    bytes: [u8; 4],
}

fn tokenize_content(text: &str) -> Vec<QrToken> {
    let mut tokens = Vec::with_capacity(text.len());
    for ch in text.chars() {
        let code = ch as u32;
        let is_num = (48..=57).contains(&code);
        let alpha_val = if code < 128 {
            ALPHANUM_MAP[code as usize]
        } else {
            -1
        };
        let mut bytes = [0u8; 4];
        let encoded = ch.encode_utf8(&mut bytes);
        tokens.push(QrToken {
            code,
            is_num,
            alpha_val,
            bytes_len: encoded.len(),
            bytes,
        });
    }
    tokens
}

#[derive(Clone, Copy)]
struct QrSegment {
    mode: u8,
    start: usize,
    end: usize,
}

fn segment_optimal(tokens: &[QrToken], version_group: usize) -> (Vec<QrSegment>, usize) {
    const INF: usize = 1_000_000_000;
    let n = tokens.len();
    let num_hdr = 4 + get_char_count_bits(MODE_NUMERIC, version_group);
    let alpha_hdr = 4 + get_char_count_bits(MODE_ALPHANUMERIC, version_group);
    let byte_hdr = 4 + get_char_count_bits(MODE_BYTE, version_group);

    let mut prev_state = vec![-1i8; n * 6];
    let mut cost = [INF; 6];

    for (i, tok) in tokens.iter().enumerate() {
        let mut next_cost = [INF; 6];
        let base_off = i * 6;

        let (min_prev, min_prev_idx) = if i == 0 {
            (0usize, -1i8)
        } else {
            let mut mp = INF;
            let mut mpi = -1i8;
            for (s, &c) in cost.iter().enumerate() {
                if c < mp {
                    mp = c;
                    mpi = s as i8;
                }
            }
            (mp, mpi)
        };

        let byte_bits = tok.bytes_len * 8;
        let start_byte = min_prev + byte_hdr + byte_bits;
        let cont_byte = cost[0].saturating_add(byte_bits);
        if cont_byte <= start_byte {
            next_cost[0] = cont_byte;
            prev_state[base_off] = 0;
        } else {
            next_cost[0] = start_byte;
            prev_state[base_off] = min_prev_idx;
        }

        if tok.alpha_val >= 0 {
            let start_alpha = min_prev + alpha_hdr + 6;
            let cont_alpha_odd = cost[1].saturating_add(6);
            if cont_alpha_odd <= start_alpha {
                next_cost[2] = cont_alpha_odd;
                prev_state[base_off + 2] = 1;
            } else {
                next_cost[2] = start_alpha;
                prev_state[base_off + 2] = min_prev_idx;
            }
            if cost[2] < INF {
                next_cost[1] = cost[2] + 5;
                prev_state[base_off + 1] = 2;
            }
        }

        if tok.is_num {
            let start_num = min_prev + num_hdr + 4;
            let cont_num1 = cost[3].saturating_add(4);
            if cont_num1 <= start_num {
                next_cost[4] = cont_num1;
                prev_state[base_off + 4] = 3;
            } else {
                next_cost[4] = start_num;
                prev_state[base_off + 4] = min_prev_idx;
            }
            if cost[4] < INF {
                next_cost[5] = cost[4] + 3;
                prev_state[base_off + 5] = 4;
            }
            if cost[5] < INF {
                next_cost[3] = cost[5] + 3;
                prev_state[base_off + 3] = 5;
            }
        }

        cost = next_cost;
    }

    let mut best_state = 0usize;
    let mut best_bits = cost[0];
    for (s, &c) in cost.iter().enumerate().skip(1) {
        if c < best_bits {
            best_bits = c;
            best_state = s;
        }
    }

    let mut token_modes = vec![0u8; n];
    let mut cur = best_state as i8;
    for i in (0..n).rev() {
        let s = cur as usize;
        token_modes[i] = if s == 0 {
            MODE_BYTE
        } else if s == 1 || s == 2 {
            MODE_ALPHANUMERIC
        } else {
            MODE_NUMERIC
        };
        cur = prev_state[i * 6 + s];
    }

    let mut segments = Vec::new();
    let mut i = 0usize;
    while i < n {
        let mode = token_modes[i];
        let mut j = i + 1;
        while j < n && token_modes[j] == mode {
            j += 1;
        }
        segments.push(QrSegment {
            mode,
            start: i,
            end: j,
        });
        i = j;
    }

    let mut exact_bits = 0usize;
    for seg in &segments {
        let count = seg.end - seg.start;
        if seg.mode == MODE_NUMERIC {
            exact_bits += num_hdr
                + (count / 3) * 10
                + match count % 3 {
                    2 => 7,
                    1 => 4,
                    _ => 0,
                };
        } else if seg.mode == MODE_ALPHANUMERIC {
            exact_bits += alpha_hdr + (count / 2) * 11 + if (count & 1) == 1 { 6 } else { 0 };
        } else {
            let mut byte_count = 0usize;
            for tok in &tokens[seg.start..seg.end] {
                byte_count += tok.bytes_len;
            }
            if version_group == 0 && byte_count > 255 {
                return (segments, INF);
            }
            exact_bits += byte_hdr + byte_count * 8;
        }
    }

    (segments, exact_bits)
}

struct BitStream {
    bytes: Vec<u8>,
    bit_len: usize,
}

impl BitStream {
    fn new(cap_bytes: usize) -> Self {
        Self {
            bytes: vec![0u8; cap_bytes],
            bit_len: 0,
        }
    }

    fn append_bits(&mut self, val: usize, num_bits: usize) {
        for i in (0..num_bits).rev() {
            if ((val >> i) & 1) != 0 {
                self.bytes[self.bit_len >> 3] |= 0x80 >> (self.bit_len & 7);
            }
            self.bit_len += 1;
        }
    }
}

fn encode_codewords(
    tokens: &[QrToken],
    segments: &[QrSegment],
    version: usize,
    ecl_offset: usize,
) -> Vec<u8> {
    let version_group = if version <= 9 {
        0
    } else if version <= 26 {
        1
    } else {
        2
    };
    let rs_def = RS_BLOCK_TABLE[(version - 1) * 4 + ecl_offset];

    let mut total_data_bytes = 0usize;
    let mut total_codewords = 0usize;
    let mut idx = 0;
    while idx + 2 < rs_def.len() {
        total_codewords += rs_def[idx] * rs_def[idx + 1];
        total_data_bytes += rs_def[idx] * rs_def[idx + 2];
        idx += 3;
    }

    let mut bs = BitStream::new(total_data_bytes);
    for seg in segments {
        bs.append_bits(seg.mode as usize, 4);
        let cc_bits = get_char_count_bits(seg.mode, version_group);

        if seg.mode == MODE_NUMERIC {
            let len = seg.end - seg.start;
            bs.append_bits(len, cc_bits);
            let mut i = seg.start;
            while i + 3 <= seg.end {
                let v = ((tokens[i].code - 48) * 100
                    + (tokens[i + 1].code - 48) * 10
                    + (tokens[i + 2].code - 48)) as usize;
                bs.append_bits(v, 10);
                i += 3;
            }
            if seg.end - i == 2 {
                let v = ((tokens[i].code - 48) * 10 + (tokens[i + 1].code - 48)) as usize;
                bs.append_bits(v, 7);
            } else if seg.end - i == 1 {
                bs.append_bits((tokens[i].code - 48) as usize, 4);
            }
        } else if seg.mode == MODE_ALPHANUMERIC {
            let len = seg.end - seg.start;
            bs.append_bits(len, cc_bits);
            let mut i = seg.start;
            while i + 2 <= seg.end {
                let v = (tokens[i].alpha_val as usize) * 45 + (tokens[i + 1].alpha_val as usize);
                bs.append_bits(v, 11);
                i += 2;
            }
            if seg.end - i == 1 {
                bs.append_bits(tokens[i].alpha_val as usize, 6);
            }
        } else {
            let byte_len: usize = tokens[seg.start..seg.end].iter().map(|t| t.bytes_len).sum();
            bs.append_bits(byte_len, cc_bits);
            for tok in &tokens[seg.start..seg.end] {
                for &b in &tok.bytes[..tok.bytes_len] {
                    bs.append_bits(b as usize, 8);
                }
            }
        }
    }

    let capacity_bits = total_data_bytes * 8;
    let terminator = 4usize.min(capacity_bits.saturating_sub(bs.bit_len));
    if terminator > 0 {
        bs.append_bits(0, terminator);
    }
    if (bs.bit_len & 7) != 0 {
        bs.append_bits(0, 8 - (bs.bit_len & 7));
    }

    let mut pad_toggle = true;
    while bs.bit_len < capacity_bits {
        bs.append_bits(if pad_toggle { 0xec } else { 0x11 }, 8);
        pad_toggle = !pad_toggle;
    }

    let mut data_blocks: Vec<&[u8]> = Vec::new();
    let mut ecc_blocks: Vec<Vec<u8>> = Vec::new();
    let mut max_data_len = 0usize;
    let mut ecc_len = 0usize;
    let mut read_offset = 0usize;

    let mut g = 0;
    while g + 2 < rs_def.len() {
        let count = rs_def[g];
        let total_words = rs_def[g + 1];
        let data_words = rs_def[g + 2];
        ecc_len = total_words - data_words;
        max_data_len = max_data_len.max(data_words);
        for _ in 0..count {
            let slice = &bs.bytes[read_offset..read_offset + data_words];
            data_blocks.push(slice);
            ecc_blocks.push(compute_rs_remainder(slice, ecc_len));
            read_offset += data_words;
        }
        g += 3;
    }

    let mut final_cw = Vec::with_capacity(total_codewords);
    for i in 0..max_data_len {
        for blk in &data_blocks {
            if i < blk.len() {
                final_cw.push(blk[i]);
            }
        }
    }
    for i in 0..ecc_len {
        for blk in &ecc_blocks {
            final_cw.push(blk[i]);
        }
    }
    final_cw
}

const fn bch_digit(mut v: u32) -> i32 {
    let mut d = 0i32;
    while v != 0 {
        d += 1;
        v >>= 1;
    }
    d
}

const fn calc_format_bits(ecl_format: u32, mask: u32) -> u32 {
    let data = (ecl_format << 3) | mask;
    let mut rem = data << 10;
    while bch_digit(rem) - 11 >= 0 {
        rem ^= 0x537 << (bch_digit(rem) - 11);
    }
    ((data << 10) | rem) ^ 0x5412
}

const fn calc_version_bits(version: u32) -> u32 {
    let mut rem = version << 12;
    while bch_digit(rem) - 13 >= 0 {
        rem ^= 0x1f25 << (bch_digit(rem) - 13);
    }
    (version << 12) | rem
}

fn draw_format_bits(modules: &mut [u8], size: usize, ecl_format: u32, mask: u32) {
    let bits = calc_format_bits(ecl_format, mask);
    for i in 0..15usize {
        let bit = ((bits >> i) & 1) as u8;
        let r1 = if i < 6 {
            i
        } else if i < 8 {
            i + 1
        } else {
            size - 15 + i
        };
        modules[r1 * size + 8] = bit;

        let c2 = if i < 8 {
            size - i - 1
        } else if i < 9 {
            15 - i
        } else {
            14 - i
        };
        modules[8 * size + c2] = bit;
    }
    modules[(size - 8) * size + 8] = 1;
}

fn evaluate_mask_penalty(modules: &[u8], size: usize) -> i32 {
    let mut penalty = 0i32;

    for r in 0..size {
        let row_off = r * size;
        let mut run_color = modules[row_off];
        let mut run_len = 1usize;
        let mut bits = run_color as u16;
        for c in 1..size {
            let val = modules[row_off + c];
            if val == run_color {
                run_len += 1;
                if run_len == 5 {
                    penalty += 3;
                } else if run_len > 5 {
                    penalty += 1;
                }
            } else {
                run_color = val;
                run_len = 1;
            }
            bits = ((bits << 1) & 0x7ff) | (val as u16);
            if c >= 10 && (bits == 0x5d0 || bits == 0x05d) {
                penalty += 40;
            }
        }
    }

    for c in 0..size {
        let mut run_color = modules[c];
        let mut run_len = 1usize;
        let mut bits = run_color as u16;
        for r in 1..size {
            let val = modules[r * size + c];
            if val == run_color {
                run_len += 1;
                if run_len == 5 {
                    penalty += 3;
                } else if run_len > 5 {
                    penalty += 1;
                }
            } else {
                run_color = val;
                run_len = 1;
            }
            bits = ((bits << 1) & 0x7ff) | (val as u16);
            if r >= 10 && (bits == 0x5d0 || bits == 0x05d) {
                penalty += 40;
            }
        }
    }

    for r in 0..size - 1 {
        let r0 = r * size;
        let r1 = r0 + size;
        for c in 0..size - 1 {
            let v = modules[r0 + c];
            if v == modules[r0 + c + 1] && v == modules[r1 + c] && v == modules[r1 + c + 1] {
                penalty += 3;
            }
        }
    }

    let dark_count: i32 = modules.iter().map(|&b| b as i32).sum();
    let total = (size * size) as i32;
    let k = ((dark_count * 20 - total * 10).abs() + total - 1) / total - 1;
    if k > 0 {
        penalty += k * 10;
    }
    penalty
}

#[inline]
const fn test_mask_bit(mask: u32, r: usize, c: usize) -> bool {
    match mask {
        0 => ((r + c) & 1) == 0,
        1 => (r & 1) == 0,
        2 => c % 3 == 0,
        3 => (r + c) % 3 == 0,
        4 => (((r >> 1) + (c / 3)) & 1) == 0,
        5 => ((r * c) & 1) + ((r * c) % 3) == 0,
        6 => ((((r * c) & 1) + ((r * c) % 3)) & 1) == 0,
        _ => ((((r * c) % 3) + ((r + c) & 1)) & 1) == 0,
    }
}

pub struct QrMatrix {
    pub size: usize,
    pub modules: Vec<u8>,
}

pub fn create_qr_matrix(content: &str, ecl: char) -> QrMatrix {
    let (ecl_format, ecl_offset) = match ecl.to_ascii_uppercase() {
        'L' => (1u32, 0usize),
        'Q' => (3u32, 2usize),
        'H' => (2u32, 3usize),
        _ => (0u32, 1usize),
    };

    let tokens = tokenize_content(content);
    let mut chosen_version = 0usize;
    let mut chosen_segments = Vec::new();

    for &(v_start, v_end, v_group) in &[(1usize, 9usize, 0usize), (10, 26, 1), (27, 40, 2)] {
        let (segs, total_bits) = segment_optimal(&tokens, v_group);
        for v in v_start..=v_end {
            if total_bits <= DATA_CAPACITY_BITS[(v - 1) * 4 + ecl_offset] {
                chosen_version = v;
                chosen_segments = segs;
                break;
            }
        }
        if chosen_version > 0 {
            break;
        }
    }

    assert!(chosen_version > 0, "Content exceeds QR capacity");
    let size = chosen_version * 4 + 17;
    let total_cells = size * size;
    let mut base_modules = vec![0u8; total_cells];
    let mut is_function = vec![0u8; total_cells];

    #[inline]
    fn set_func(base: &mut [u8], is_func: &mut [u8], size: usize, r: usize, c: usize, dark: bool) {
        let idx = r * size + c;
        base[idx] = u8::from(dark);
        is_func[idx] = 1;
    }

    for &(top_r, left_c) in &[(0isize, 0isize), ((size as isize) - 7, 0), (0, (size as isize) - 7)]
    {
        for dr in -1..=7isize {
            let r = top_r + dr;
            if r < 0 || r >= (size as isize) {
                continue;
            }
            for dc in -1..=7isize {
                let c = left_c + dc;
                if c < 0 || c >= (size as isize) {
                    continue;
                }
                let dark = ((0..=6).contains(&dr) && (dc == 0 || dc == 6))
                    || ((0..=6).contains(&dc) && (dr == 0 || dr == 6))
                    || ((2..=4).contains(&dr) && (2..=4).contains(&dc));
                set_func(&mut base_modules, &mut is_function, size, r as usize, c as usize, dark);
            }
        }
    }

    for i in 8..size - 8 {
        let dark = (i & 1) == 0;
        if is_function[i * size + 6] == 0 {
            set_func(&mut base_modules, &mut is_function, size, i, 6, dark);
        }
        if is_function[6 * size + i] == 0 {
            set_func(&mut base_modules, &mut is_function, size, 6, i, dark);
        }
    }

    let align_coords = ALIGNMENT_POSITIONS[chosen_version - 1];
    for &cr in align_coords {
        for &cc in align_coords {
            if is_function[cr * size + cc] != 0 {
                continue;
            }
            for dr in -2..=2isize {
                for dc in -2..=2isize {
                    let dark = dr.abs().max(dc.abs()) != 1;
                    set_func(
                        &mut base_modules,
                        &mut is_function,
                        size,
                        (cr as isize + dr) as usize,
                        (cc as isize + dc) as usize,
                        dark,
                    );
                }
            }
        }
    }

    for i in 0..15usize {
        let r1 = if i < 6 {
            i
        } else if i < 8 {
            i + 1
        } else {
            size - 15 + i
        };
        is_function[r1 * size + 8] = 1;
        let c2 = if i < 8 {
            size - i - 1
        } else if i < 9 {
            15 - i
        } else {
            14 - i
        };
        is_function[8 * size + c2] = 1;
    }
    set_func(&mut base_modules, &mut is_function, size, size - 8, 8, true);

    if chosen_version >= 7 {
        let v_bits = calc_version_bits(chosen_version as u32);
        for i in 0..18usize {
            let dark = ((v_bits >> i) & 1) == 1;
            let a = i / 3;
            let b = (i % 3) + size - 11;
            set_func(&mut base_modules, &mut is_function, size, a, b, dark);
            set_func(&mut base_modules, &mut is_function, size, b, a, dark);
        }
    }

    let codewords = encode_codewords(&tokens, &chosen_segments, chosen_version, ecl_offset);
    let total_bits = codewords.len() * 8;
    let mut bit_idx = 0usize;
    let mut upward = true;
    let mut right = (size as isize) - 1;

    while right >= 1 {
        if right == 6 {
            right = 5;
        }
        for vert in 0..size {
            let r = if upward { size - 1 - vert } else { vert };
            for j in 0..2isize {
                let c = (right - j) as usize;
                let idx = r * size + c;
                if is_function[idx] == 0 {
                    let mut dark = 0u8;
                    if bit_idx < total_bits {
                        dark = (codewords[bit_idx >> 3] >> (7 - (bit_idx & 7))) & 1;
                        bit_idx += 1;
                    }
                    base_modules[idx] = dark;
                }
            }
        }
        upward = !upward;
        right -= 2;
    }

    let mut candidate = vec![0u8; total_cells];
    let mut best_modules = base_modules.clone();
    let mut best_penalty = i32::MAX;

    for mask in 0..8u32 {
        candidate.copy_from_slice(&base_modules);
        for r in 0..size {
            let row_off = r * size;
            for c in 0..size {
                let idx = row_off + c;
                if is_function[idx] == 0 && test_mask_bit(mask, r, c) {
                    candidate[idx] ^= 1;
                }
            }
        }
        draw_format_bits(&mut candidate, size, ecl_format, mask);
        let penalty = evaluate_mask_penalty(&candidate, size);
        if penalty < best_penalty {
            best_penalty = penalty;
            best_modules.copy_from_slice(&candidate);
        }
    }

    QrMatrix {
        size,
        modules: best_modules,
    }
}

#[derive(Clone, Debug)]
pub struct InfoDetails {
    pub account_name: String,
    pub account_label: &'static str,
    pub account_value: String,
    pub amount_text: String,
    pub description: String,
    pub bank_full_name: &'static str,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum TextRole {
    Muted,
    Dark,
    Accent,
}

#[derive(Clone)]
struct StyledSpan {
    text: String,
    bold: bool,
    role: TextRole,
}

struct LayoutLine {
    font_size: f64,
    baseline_y: i32,
    spans: Vec<StyledSpan>,
}

fn escape_xml_text(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            other => out.push(other),
        }
    }
    out
}

fn estimate_char_em(ch: char, is_bold: bool) -> f64 {
    let base = if matches!(ch, 'W' | 'M' | '@' | '#' | '%' | '&') {
        0.92
    } else if ch.is_ascii_uppercase()
        || ch.is_ascii_digit()
        || "ĐƯƠẤẦẨẪẬẮẰẲẴẶỐỒỔỖỘỚỜỞỠỢỨỪỬỮỰ".contains(ch)
    {
        0.67
    } else if "iljtI1.,:;!'|()[]/\\ -".contains(ch) {
        0.34
    } else {
        0.56
    };
    if is_bold { base * 1.06 } else { base }
}

fn merge_adjacent_spans(tokens: &[(String, bool, TextRole, f64, bool)]) -> Vec<StyledSpan> {
    let mut merged: Vec<StyledSpan> = Vec::new();
    for (text, bold, role, _, _) in tokens {
        if let Some(prev) = merged.last_mut() {
            if prev.bold == *bold && prev.role == *role {
                prev.text.push_str(text);
                continue;
            }
        }
        merged.push(StyledSpan {
            text: text.clone(),
            bold: *bold,
            role: *role,
        });
    }
    merged
}

fn wrap_styled_spans(spans: &[StyledSpan], max_em_width: f64) -> Vec<Vec<StyledSpan>> {
    let mut words: Vec<(String, bool, TextRole, f64, bool)> = Vec::new();
    for sp in spans {
        if sp.text.is_empty() {
            continue;
        }
        let mut start = 0usize;
        let chars: Vec<(usize, char)> = sp.text.char_indices().collect();
        let mut idx = 0usize;
        while idx < chars.len() {
            let is_space = chars[idx].1.is_whitespace();
            let mut end_idx = idx + 1;
            while end_idx < chars.len() && chars[end_idx].1.is_whitespace() == is_space {
                end_idx += 1;
            }
            let end_byte = if end_idx < chars.len() {
                chars[end_idx].0
            } else {
                sp.text.len()
            };
            let part = &sp.text[start..end_byte];
            start = end_byte;
            idx = end_idx;

            let em: f64 = part.chars().map(|c| estimate_char_em(c, sp.bold)).sum();
            if !is_space && em > max_em_width {
                let mut chunk = String::new();
                let mut chunk_em = 0.0;
                for ch in part.chars() {
                    let cem = estimate_char_em(ch, sp.bold);
                    if !chunk.is_empty() && chunk_em + cem > max_em_width {
                        words.push((chunk, sp.bold, sp.role, chunk_em, false));
                        chunk = ch.to_string();
                        chunk_em = cem;
                    } else {
                        chunk.push(ch);
                        chunk_em += cem;
                    }
                }
                if !chunk.is_empty() {
                    words.push((chunk, sp.bold, sp.role, chunk_em, false));
                }
            } else {
                words.push((part.to_string(), sp.bold, sp.role, em, is_space));
            }
        }
    }

    let mut lines = Vec::new();
    let mut cur_tokens: Vec<(String, bool, TextRole, f64, bool)> = Vec::new();
    let mut cur_em = 0.0;

    for w in words {
        if cur_tokens.is_empty() && w.4 {
            continue;
        }
        if !cur_tokens.is_empty() && cur_em + w.3 > max_em_width && !w.4 {
            while cur_tokens.last().map(|t| t.4).unwrap_or(false) {
                cur_tokens.pop();
            }
            lines.push(merge_adjacent_spans(&cur_tokens));
            cur_em = w.3;
            cur_tokens.clear();
            cur_tokens.push(w);
        } else {
            cur_em += w.3;
            cur_tokens.push(w);
        }
    }
    while cur_tokens.last().map(|t| t.4).unwrap_or(false) {
        cur_tokens.pop();
    }
    if !cur_tokens.is_empty() {
        lines.push(merge_adjacent_spans(&cur_tokens));
    }
    lines
}

fn build_info_text_layout(
    info: Option<&InfoDetails>,
    card_w: usize,
    start_top_y: i32,
    scale: f64,
) -> (Vec<LayoutLine>, usize) {
    let Some(details) = info else {
        return (Vec::new(), start_top_y as usize);
    };

    let max_line_px = 80.0f64.max((card_w as f64) - (44.0 * scale).round());
    let mut specs: Vec<(f64, f64, Vec<StyledSpan>)> = Vec::with_capacity(5);

    if !details.account_name.is_empty() {
        specs.push((
            13.5 * scale,
            22.0 * scale,
            vec![
                StyledSpan {
                    text: "Tên chủ TK: ".to_string(),
                    bold: false,
                    role: TextRole::Muted,
                },
                StyledSpan {
                    text: details.account_name.clone(),
                    bold: true,
                    role: TextRole::Dark,
                },
            ],
        ));
    }

    if !details.account_value.is_empty() {
        specs.push((
            14.5 * scale,
            23.0 * scale,
            vec![StyledSpan {
                text: format!("{}{}", details.account_label, details.account_value),
                bold: true,
                role: TextRole::Accent,
            }],
        ));
    }

    if !details.amount_text.is_empty() {
        specs.push((
            13.5 * scale,
            22.0 * scale,
            vec![
                StyledSpan {
                    text: "Số tiền: ".to_string(),
                    bold: false,
                    role: TextRole::Muted,
                },
                StyledSpan {
                    text: details.amount_text.clone(),
                    bold: true,
                    role: TextRole::Accent,
                },
            ],
        ));
    }

    if !details.description.is_empty() {
        specs.push((
            13.5 * scale,
            22.0 * scale,
            vec![
                StyledSpan {
                    text: "Nội dung CK: ".to_string(),
                    bold: false,
                    role: TextRole::Muted,
                },
                StyledSpan {
                    text: details.description.clone(),
                    bold: true,
                    role: TextRole::Accent,
                },
            ],
        ));
    }

    if !details.bank_full_name.is_empty() {
        specs.push((
            12.5 * scale,
            21.0 * scale,
            vec![StyledSpan {
                text: details.bank_full_name.to_string(),
                bold: false,
                role: TextRole::Muted,
            }],
        ));
    }

    let mut out_lines = Vec::new();
    let mut cursor_y = start_top_y as f64;

    for (font_size, line_gap, spans) in specs {
        let max_em = max_line_px / font_size;
        let wrapped = wrap_styled_spans(&spans, max_em);
        for (w_idx, line_spans) in wrapped.into_iter().enumerate() {
            if !out_lines.is_empty() {
                cursor_y += if w_idx == 0 {
                    line_gap
                } else {
                    font_size * 1.42
                };
            }
            out_lines.push(LayoutLine {
                font_size: (font_size * 100.0).round() / 100.0,
                baseline_y: cursor_y.round() as i32,
                spans: line_spans,
            });
        }
    }

    let bottom_y = if out_lines.is_empty() {
        start_top_y as usize
    } else {
        (cursor_y + 22.0 * scale).round() as usize
    };
    (out_lines, bottom_y)
}

struct FooterCardLayout {
    card_w: usize,
    card_h: usize,
    bx0: i32,
    by0: i32,
    bx1: i32,
    by1: i32,
    corner_radius: i32,
    corner_arm: i32,
    stroke_w: f64,
    corner_pad: i32,
    module_px: usize,
    qr_span: usize,
    qr_x: usize,
    qr_y: usize,
    has_logos: bool,
    napas_x: i32,
    napas_y: i32,
    nw: usize,
    nh: usize,
    sep_x: i32,
    sep_y: i32,
    sep_w: usize,
    sep_h: usize,
    bank_x: i32,
    bank_y: i32,
    bw: usize,
    bh: usize,
    info_lines: Vec<LayoutLine>,
}

fn compute_footer_card_layout(
    target_width: u32,
    module_count: usize,
    napas: Option<&DecodedLogo>,
    bank: Option<&DecodedLogo>,
    info: Option<&InfoDetails>,
) -> FooterCardLayout {
    let scale = (target_width as f64) / 500.0;
    let max_qr_box = (414.0 * scale).round() as usize;
    let module_px = 1usize.max(max_qr_box / module_count);
    let qr_span = module_count * module_px;

    let bracket_gap = (18.0 * scale).round() as i32;
    let corner_radius = 6i32.max((20.0 * scale).round() as i32);
    let corner_arm = (corner_radius + 6).max((54.0 * scale).round() as i32);
    let stroke_w = ((1.8f64.max(3.6 * scale)) * 100.0).round() / 100.0;
    let corner_pad = (stroke_w / 2.0 + 2.0).ceil() as i32;

    let min_w = qr_span + ((bracket_gap + corner_pad) as usize) * 2;
    let card_w = ((500.0 * scale).round() as usize).max(min_w);
    let qr_x = (card_w - qr_span) / 2;
    let qr_y = ((bracket_gap + corner_pad) as usize).max((36.0 * scale).round() as usize);

    let bx0 = (qr_x as i32) - bracket_gap;
    let by0 = (qr_y as i32) - bracket_gap;
    let bx1 = (qr_x + qr_span) as i32 + bracket_gap;
    let by1 = (qr_y + qr_span) as i32 + bracket_gap;
    let bracket_span = (bx1 - bx0) as f64;

    let mut has_logos = false;
    let (mut nw, mut nh, mut bw, mut bh) = (0usize, 0usize, 0usize, 0usize);
    let (mut napas_x, mut napas_y, mut sep_x, mut sep_y, mut bank_x, mut bank_y) =
        (0i32, 0i32, 0i32, 0i32, 0i32, 0i32);
    let (mut sep_w, mut sep_h) = (0usize, 0usize);
    let mut base_bottom_y = (by1 + (28.0 * scale).round() as i32) as usize;

    if let (Some(n_logo), Some(b_logo)) = (napas, bank) {
        has_logos = true;
        let footer_center_y = (by1 as f64) + (40.0 * scale).round();
        base_bottom_y = (by1 + (76.0 * scale).round() as i32) as usize;

        let mut f_scale = scale;
        let raw_group_w =
            ((n_logo.display_w as f64) + 16.0 + 1.5 + 16.0 + (b_logo.display_w as f64)) * f_scale;
        if raw_group_w > bracket_span {
            f_scale *= bracket_span / raw_group_w;
        }

        nw = 1usize.max(((n_logo.display_w as f64) * f_scale).round() as usize);
        nh = 1usize.max(((n_logo.display_h as f64) * f_scale).round() as usize);
        let ncy = n_logo.visual_cy * f_scale;

        bw = 1usize.max(((b_logo.display_w as f64) * f_scale).round() as usize);
        bh = 1usize.max(((b_logo.display_h as f64) * f_scale).round() as usize);
        let bcy = b_logo.visual_cy * f_scale;

        let gap = 6usize.max((16.0 * f_scale).round() as usize);
        sep_w = 1usize.max((1.5 * f_scale).round() as usize);
        sep_h = 12usize.max((36.0 * f_scale).round() as usize);

        let total_w = nw + gap + sep_w + gap + bw;
        napas_x = (((card_w as f64) - (total_w as f64)) / 2.0).round() as i32;
        napas_y = (footer_center_y - ncy).round() as i32;
        sep_x = napas_x + (nw as i32) + (gap as i32);
        sep_y = (footer_center_y - (sep_h as f64) / 2.0).round() as i32;
        bank_x = sep_x + (sep_w as i32) + (gap as i32);
        bank_y = (footer_center_y - bcy).round() as i32;
    }

    let info_start_y = if has_logos {
        by1 + (92.0 * scale).round() as i32
    } else {
        by1 + (38.0 * scale).round() as i32
    };
    let (info_lines, info_bottom_y) = build_info_text_layout(info, card_w, info_start_y, scale);
    let card_h = if !info_lines.is_empty() {
        info_bottom_y
    } else {
        base_bottom_y
    };

    FooterCardLayout {
        card_w,
        card_h,
        bx0,
        by0,
        bx1,
        by1,
        corner_radius,
        corner_arm,
        stroke_w,
        corner_pad,
        module_px,
        qr_span,
        qr_x,
        qr_y,
        has_logos,
        napas_x,
        napas_y,
        nw,
        nh,
        sep_x,
        sep_y,
        sep_w,
        sep_h,
        bank_x,
        bank_y,
        bw,
        bh,
        info_lines,
    }
}

pub fn render_qr_svg(
    matrix: &QrMatrix,
    target_width: u32,
    bank_slot: Option<&BankAssetSlot>,
    info: Option<&InfoDetails>,
) -> String {
    let n = matrix.size;
    let modules = &matrix.modules;

    if bank_slot.is_some() || info.is_some() {
        let napas = bank_slot.map(|_| napas_logo());
        let bank = bank_slot.map(|s| s.logo());
        let l = compute_footer_card_layout(target_width, n, napas, bank, info);

        let mut qr_path = String::with_capacity(n * n * 4);
        for r in 0..n {
            let row_off = r * n;
            let mut c = 0usize;
            while c < n {
                if modules[row_off + c] != 0 {
                    let start_c = c;
                    c += 1;
                    while c < n && modules[row_off + c] != 0 {
                        c += 1;
                    }
                    let run = c - start_c;
                    let _ = write!(qr_path, "M{} {}h{}v1h-{}z", start_c, r, run, run);
                } else {
                    c += 1;
                }
            }
        }

        let (bx0, by0, bx1, by1, arm, rad) =
            (l.bx0, l.by0, l.bx1, l.by1, l.corner_arm, l.corner_radius);
        let corners_d = format!(
            "M{} {}V{}A{} {} 0 0 1 {} {}H{}M{} {}H{}A{} {} 0 0 1 {} {}V{}M{} {}V{}A{} {} 0 0 0 {} {}H{}M{} {}H{}A{} {} 0 0 0 {} {}V{}",
            bx0,
            by0 + arm,
            by0 + rad,
            rad,
            rad,
            bx0 + rad,
            by0,
            bx0 + arm,
            bx1 - arm,
            by0,
            bx1 - rad,
            rad,
            rad,
            bx1,
            by0 + rad,
            by0 + arm,
            bx0,
            by1 - arm,
            by1 - rad,
            rad,
            rad,
            bx0 + rad,
            by1,
            bx0 + arm,
            bx1 - arm,
            by1,
            bx1 - rad,
            rad,
            rad,
            bx1,
            by1 - rad,
            by1 - arm
        );

        let footer_svg = if let (true, Some(n_logo), Some(b_logo)) = (l.has_logos, napas, bank) {
            format!(
                "<image href=\"data:image/png;base64,{}\" x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\"/><rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" fill=\"#D5DCE4\"/><image href=\"data:image/png;base64,{}\" x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\"/>",
                n_logo.png_b64,
                l.napas_x,
                l.napas_y,
                l.nw,
                l.nh,
                l.sep_x,
                l.sep_y,
                l.sep_w,
                l.sep_h,
                b_logo.png_b64,
                l.bank_x,
                l.bank_y,
                l.bw,
                l.bh
            )
        } else {
            String::new()
        };

        let mut info_svg = String::new();
        if !l.info_lines.is_empty() {
            let cx = ((l.card_w as f64) / 2.0 * 10.0).round() / 10.0;
            info_svg.push_str("<g text-anchor=\"middle\" font-family=\"-apple-system,BlinkMacSystemFont,'Segoe UI',Roboto,Helvetica,Arial,sans-serif\">");
            for ln in &l.info_lines {
                let _ = write!(
                    info_svg,
                    "<text x=\"{}\" y=\"{}\" font-size=\"{}\">",
                    cx, ln.baseline_y, ln.font_size
                );
                for sp in &ln.spans {
                    let fill = match sp.role {
                        TextRole::Muted => "#64748B",
                        TextRole::Dark => "#0F172A",
                        TextRole::Accent => "#005994",
                    };
                    let fw = if sp.bold { " font-weight=\"700\"" } else { "" };
                    let _ = write!(
                        info_svg,
                        "<tspan fill=\"{}\"{}>{}</tspan>",
                        fill,
                        fw,
                        escape_xml_text(&sp.text)
                    );
                }
                info_svg.push_str("</text>");
            }
            info_svg.push_str("</g>");
        }

        return format!(
            "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {} {}\" width=\"{}\" height=\"{}\"><rect width=\"{}\" height=\"{}\" fill=\"#ffffff\"/><path d=\"{}\" fill=\"none\" stroke=\"#005994\" stroke-width=\"{}\" stroke-linecap=\"round\" stroke-linejoin=\"round\"/><svg x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" viewBox=\"0 0 {} {}\" shape-rendering=\"crispEdges\"><path fill=\"#000000\" d=\"{}\"/></svg>{}{}</svg>",
            l.card_w,
            l.card_h,
            l.card_w,
            l.card_h,
            l.card_w,
            l.card_h,
            corners_d,
            l.stroke_w,
            l.qr_x,
            l.qr_y,
            l.qr_span,
            l.qr_span,
            n,
            n,
            qr_path,
            footer_svg,
            info_svg
        );
    }

    let padding = 4usize;
    let view_size = n + padding * 2;
    let mut qr_path = String::with_capacity(n * n * 4);
    for r in 0..n {
        let row_off = r * n;
        let y = r + padding;
        let mut c = 0usize;
        while c < n {
            if modules[row_off + c] != 0 {
                let start_c = c;
                c += 1;
                while c < n && modules[row_off + c] != 0 {
                    c += 1;
                }
                let run = c - start_c;
                let _ = write!(qr_path, "M{} {}h{}v1h-{}z", start_c + padding, y, run, run);
            } else {
                c += 1;
            }
        }
    }

    format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {} {}\" width=\"{}\" height=\"{}\" shape-rendering=\"crispEdges\"><rect width=\"{}\" height=\"{}\" fill=\"#ffffff\"/><path fill=\"#000000\" d=\"{}\"/></svg>",
        view_size, view_size, target_width, target_width, view_size, view_size, qr_path
    )
}

fn compress_zlib_fast(raw: &[u8]) -> Vec<u8> {
    let mut enc = ZlibEncoder::new(Vec::with_capacity(raw.len() / 8 + 128), Compression::fast());
    enc.write_all(raw).expect("in-memory zlib write");
    enc.finish().expect("in-memory zlib finish")
}

fn write_png_chunk(out: &mut Vec<u8>, chunk_type: &[u8; 4], data: &[u8]) {
    out.extend_from_slice(&(data.len() as u32).to_be_bytes());
    out.extend_from_slice(chunk_type);
    out.extend_from_slice(data);
    out.extend_from_slice(&crc32_png(chunk_type, data).to_be_bytes());
}

fn fill_rect_idx(
    canvas: &mut [u8],
    canvas_w: usize,
    canvas_h: usize,
    rx: i32,
    ry: i32,
    rw: usize,
    rh: usize,
    color_idx: u8,
) {
    let x0 = rx.max(0) as usize;
    let y0 = ry.max(0) as usize;
    let x1 = ((rx + rw as i32).max(0) as usize).min(canvas_w);
    let y1 = ((ry + rh as i32).max(0) as usize).min(canvas_h);
    if x0 >= x1 || y0 >= y1 {
        return;
    }
    for y in y0..y1 {
        canvas[y * canvas_w + x0..y * canvas_w + x1].fill(color_idx);
    }
}

fn blit_logo_bilinear_idx(
    canvas: &mut [u8],
    canvas_w: usize,
    canvas_h: usize,
    src: &DecodedLogo,
    dst_x: i32,
    dst_y: i32,
    dst_w: usize,
    dst_h: usize,
    pal: &CardPalette,
) {
    let sw = src.width;
    let sh = src.height;
    let srgb = &src.rgb;
    let scale_x = (sw as f64) / (dst_w as f64);
    let scale_y = (sh as f64) / (dst_h as f64);
    let lut = &pal.lut15;

    for dy in 0..dst_h {
        let py_i = dst_y + (dy as i32);
        if py_i < 0 || (py_i as usize) >= canvas_h {
            continue;
        }
        let py = py_i as usize;
        let row_off = py * canvas_w;
        let sy = ((dy as f64) + 0.5) * scale_y - 0.5;
        let y0 = (sy.floor() as isize).clamp(0, (sh as isize) - 1) as usize;
        let y1 = (y0 + 1).min(sh - 1);
        let wy = (sy - (y0 as f64)).max(0.0);
        let wy0 = 1.0 - wy;

        for dx in 0..dst_w {
            let px_i = dst_x + (dx as i32);
            if px_i < 0 || (px_i as usize) >= canvas_w {
                continue;
            }
            let px = px_i as usize;
            let sx = ((dx as f64) + 0.5) * scale_x - 0.5;
            let x0 = (sx.floor() as isize).clamp(0, (sw as isize) - 1) as usize;
            let x1 = (x0 + 1).min(sw - 1);
            let wx = (sx - (x0 as f64)).max(0.0);
            let wx0 = 1.0 - wx;

            let i00 = (y0 * sw + x0) * 3;
            let i10 = (y0 * sw + x1) * 3;
            let i01 = (y1 * sw + x0) * 3;
            let i11 = (y1 * sw + x1) * 3;

            let w00 = wx0 * wy0;
            let w10 = wx * wy0;
            let w01 = wx0 * wy;
            let w11 = wx * wy;

            let r = ((srgb[i00] as f64) * w00
                + (srgb[i10] as f64) * w10
                + (srgb[i01] as f64) * w01
                + (srgb[i11] as f64) * w11)
                .round() as usize;
            let g = ((srgb[i00 + 1] as f64) * w00
                + (srgb[i10 + 1] as f64) * w10
                + (srgb[i01 + 1] as f64) * w01
                + (srgb[i11 + 1] as f64) * w11)
                .round() as usize;
            let b = ((srgb[i00 + 2] as f64) * w00
                + (srgb[i10 + 2] as f64) * w10
                + (srgb[i01 + 2] as f64) * w01
                + (srgb[i11 + 2] as f64) * w11)
                .round() as usize;

            if r >= 251 && g >= 251 && b >= 251 {
                continue;
            }
            let key15 = ((r >> 3) << 10) | ((g >> 3) << 5) | (b >> 3);
            canvas[row_off + px] = lut[key15 & 0x7fff];
        }
    }
}

fn draw_rounded_viewfinder_corners_idx(
    canvas: &mut [u8],
    canvas_w: usize,
    canvas_h: usize,
    l: &FooterCardLayout,
) {
    let half_stroke = l.stroke_w / 2.0;
    let pad = l.corner_pad;
    let max_local = l.corner_arm + pad;
    let rad = l.corner_radius as f64;
    let arm = l.corner_arm as f64;

    let mut set_px = |px: i32, py: i32, idx: u8| {
        if px >= 0 && py >= 0 && (px as usize) < canvas_w && (py as usize) < canvas_h {
            canvas[(py as usize) * canvas_w + (px as usize)] = idx;
        }
    };

    for v in -pad..=max_local {
        for u in -pad..=max_local {
            if u > l.corner_radius + pad && v > pad {
                continue;
            }
            let uf = u as f64;
            let vf = v as f64;
            let cx = uf.clamp(rad, arm);
            let dist_h = (uf - cx).hypot(vf);
            let cy = vf.clamp(rad, arm);
            let dist_v = uf.hypot(vf - cy);
            let mut dist = dist_h.min(dist_v);
            if u <= l.corner_radius && v <= l.corner_radius {
                let dist_arc = ((uf - rad).hypot(vf - rad) - rad).abs();
                dist = dist.min(dist_arc);
            }

            let alpha = (half_stroke + 0.5 - dist).clamp(0.0, 1.0);
            let level = (alpha * 8.0).round() as u8;
            if level == 0 {
                continue;
            }
            let pal_idx = 1 + level;
            set_px(l.bx0 + u, l.by0 + v, pal_idx);
            set_px(l.bx1 - u, l.by0 + v, pal_idx);
            set_px(l.bx0 + u, l.by1 - v, pal_idx);
            set_px(l.bx1 - u, l.by1 - v, pal_idx);
        }
    }
}

#[inline]
fn sample_glyph_zero_padded(w: usize, h: usize, px: &[u8], sx: f64, sy: f64) -> f64 {
    let x0 = sx.floor() as isize;
    let y0 = sy.floor() as isize;
    let wi = w as isize;
    let hi = h as isize;
    if x0 >= wi || x0 < -1 || y0 >= hi || y0 < -1 {
        return 0.0;
    }
    let wx = sx - (x0 as f64);
    let wy = sy - (y0 as f64);
    let wx0 = 1.0 - wx;
    let wy0 = 1.0 - wy;

    if x0 >= 0 && x0 + 1 < wi && y0 >= 0 && y0 + 1 < hi {
        let r0 = (y0 as usize) * w + (x0 as usize);
        let r1 = r0 + w;
        return (px[r0] as f64) * wx0 * wy0
            + (px[r0 + 1] as f64) * wx * wy0
            + (px[r1] as f64) * wx0 * wy
            + (px[r1 + 1] as f64) * wx * wy;
    }

    let v00 = if x0 >= 0 && y0 >= 0 {
        px[(y0 as usize) * w + (x0 as usize)] as f64
    } else {
        0.0
    };
    let v10 = if x0 + 1 < wi && y0 >= 0 {
        px[(y0 as usize) * w + ((x0 + 1) as usize)] as f64
    } else {
        0.0
    };
    let v01 = if x0 >= 0 && y0 + 1 < hi {
        px[((y0 + 1) as usize) * w + (x0 as usize)] as f64
    } else {
        0.0
    };
    let v11 = if x0 + 1 < wi && y0 + 1 < hi {
        px[((y0 + 1) as usize) * w + ((x0 + 1) as usize)] as f64
    } else {
        0.0
    };
    v00 * wx0 * wy0 + v10 * wx * wy0 + v01 * wx0 * wy + v11 * wx * wy
}

fn draw_info_lines_idx(
    canvas: &mut [u8],
    canvas_w: usize,
    canvas_h: usize,
    info_lines: &[LayoutLine],
    atlas: &FontAtlas,
) {
    let max_safe_w = (canvas_w as f64) - 12.0f64.max(((canvas_w as f64) * 0.06).round());
    let fallback = atlas.regular.get(&63);

    for line in info_lines {
        let mut f_scale = line.font_size / atlas.em;
        let mut raw_units_w = 0.0;
        for sp in &line.spans {
            let map = if sp.bold { &atlas.bold } else { &atlas.regular };
            for ch in sp.text.chars() {
                let code = ch as u32;
                if let Some(g) = map
                    .get(&code)
                    .or_else(|| atlas.regular.get(&code))
                    .or(fallback)
                {
                    raw_units_w += g.adv;
                }
            }
        }

        let mut line_px_w = raw_units_w * f_scale;
        if line_px_w > max_safe_w && line_px_w > 0.0 {
            f_scale *= max_safe_w / line_px_w;
            line_px_w = max_safe_w;
        }

        let mut pen_x = ((canvas_w as f64) - line_px_w) / 2.0;
        let inv_scale = 1.0 / f_scale;
        let origin_y = (line.baseline_y as f64) - atlas.baseline * f_scale;
        let use_supersample = f_scale < 0.55;

        for sp in &line.spans {
            let map = if sp.bold { &atlas.bold } else { &atlas.regular };
            let ramp_base: u8 = match sp.role {
                TextRole::Accent => 2,
                TextRole::Dark => 11,
                TextRole::Muted => 19,
            };

            for ch in sp.text.chars() {
                let code = ch as u32;
                let Some(g) = map
                    .get(&code)
                    .or_else(|| atlas.regular.get(&code))
                    .or(fallback)
                else {
                    continue;
                };

                if g.w > 0 && g.h > 0 {
                    let gx0 = pen_x + (g.ox as f64) * f_scale;
                    let gy0 = origin_y + (g.oy as f64) * f_scale;
                    let gx1 = gx0 + (g.w as f64) * f_scale;
                    let gy1 = gy0 + (g.h as f64) * f_scale;

                    let py_start = (gy0.floor() as isize).max(0) as usize;
                    let py_end = ((gy1.ceil() as isize - 1).max(0) as usize).min(canvas_h - 1);
                    let px_start = (gx0.floor() as isize).max(0) as usize;
                    let px_end = ((gx1.ceil() as isize - 1).max(0) as usize).min(canvas_w - 1);

                    if py_start <= py_end && px_start <= px_end {
                        if use_supersample {
                            for py in py_start..=py_end {
                                let row_off = py * canvas_w;
                                let sy_a = ((py as f64) + 0.25 - gy0) * inv_scale - 0.5;
                                let sy_b = ((py as f64) + 0.75 - gy0) * inv_scale - 0.5;
                                for px in px_start..=px_end {
                                    let sx_a = ((px as f64) + 0.25 - gx0) * inv_scale - 0.5;
                                    let sx_b = ((px as f64) + 0.75 - gx0) * inv_scale - 0.5;
                                    let a15 = (sample_glyph_zero_padded(
                                        g.w, g.h, &g.px, sx_a, sy_a,
                                    ) + sample_glyph_zero_padded(
                                        g.w, g.h, &g.px, sx_b, sy_a,
                                    ) + sample_glyph_zero_padded(
                                        g.w, g.h, &g.px, sx_a, sy_b,
                                    ) + sample_glyph_zero_padded(
                                        g.w, g.h, &g.px, sx_b, sy_b,
                                    ))
                                        * 0.25;
                                    let level = ((a15 * 8.0) / 15.0 + 0.5) as u8;
                                    if level == 0 {
                                        continue;
                                    }
                                    let idx = row_off + px;
                                    let prev = canvas[idx];
                                    if prev == 0 {
                                        canvas[idx] = ramp_base + level - 1;
                                    } else if prev >= ramp_base && prev < ramp_base + 8 {
                                        let combined = (prev - ramp_base + 1 + level).min(8);
                                        canvas[idx] = ramp_base + combined - 1;
                                    } else if level >= 5 {
                                        canvas[idx] = ramp_base + level - 1;
                                    }
                                }
                            }
                        } else {
                            for py in py_start..=py_end {
                                let row_off = py * canvas_w;
                                let sy = ((py as f64) + 0.5 - gy0) * inv_scale - 0.5;
                                for px in px_start..=px_end {
                                    let sx = ((px as f64) + 0.5 - gx0) * inv_scale - 0.5;
                                    let a15 = sample_glyph_zero_padded(g.w, g.h, &g.px, sx, sy);
                                    let level = ((a15 * 8.0) / 15.0 + 0.5) as u8;
                                    if level == 0 {
                                        continue;
                                    }
                                    let idx = row_off + px;
                                    let prev = canvas[idx];
                                    if prev == 0 {
                                        canvas[idx] = ramp_base + level - 1;
                                    } else if prev >= ramp_base && prev < ramp_base + 8 {
                                        let combined = (prev - ramp_base + 1 + level).min(8);
                                        canvas[idx] = ramp_base + combined - 1;
                                    } else if level >= 5 {
                                        canvas[idx] = ramp_base + level - 1;
                                    }
                                }
                            }
                        }
                    }
                }
                pen_x += g.adv * f_scale;
            }
        }
    }
}

pub fn render_qr_png(
    matrix: &QrMatrix,
    target_width: u32,
    bank_slot: Option<&BankAssetSlot>,
    info: Option<&InfoDetails>,
) -> Vec<u8> {
    let n = matrix.size;
    let modules = &matrix.modules;

    if bank_slot.is_some() || info.is_some() {
        let napas = bank_slot.map(|_| napas_logo());
        let bank = bank_slot.map(|s| s.logo());
        let pal = bank_slot
            .map(|s| s.palette())
            .unwrap_or_else(|| no_logo_palette());
        let l = compute_footer_card_layout(target_width, n, napas, bank, info);

        let mut canvas = vec![0u8; l.card_w * l.card_h];
        draw_rounded_viewfinder_corners_idx(&mut canvas, l.card_w, l.card_h, &l);

        for r in 0..n {
            let row_off = r * n;
            let first_y = l.qr_y + r * l.module_px;
            let first_row_start = first_y * l.card_w;
            for c in 0..n {
                if modules[row_off + c] != 0 {
                    let sx = first_row_start + l.qr_x + c * l.module_px;
                    canvas[sx..sx + l.module_px].fill(1);
                }
            }
            let slice_start = first_row_start + l.qr_x;
            let slice_end = slice_start + l.qr_span;
            for dy in 1..l.module_px {
                canvas.copy_within(slice_start..slice_end, (first_y + dy) * l.card_w + l.qr_x);
            }
        }

        if let (true, Some(n_dec), Some(b_dec)) = (l.has_logos, napas, bank) {
            blit_logo_bilinear_idx(
                &mut canvas, l.card_w, l.card_h, n_dec, l.napas_x, l.napas_y, l.nw, l.nh, pal,
            );
            fill_rect_idx(
                &mut canvas, l.card_w, l.card_h, l.sep_x, l.sep_y, l.sep_w, l.sep_h, 10,
            );
            blit_logo_bilinear_idx(
                &mut canvas, l.card_w, l.card_h, b_dec, l.bank_x, l.bank_y, l.bw, l.bh, pal,
            );
        }

        if !l.info_lines.is_empty() {
            draw_info_lines_idx(&mut canvas, l.card_w, l.card_h, &l.info_lines, font_atlas());
        }

        let stride = 1 + l.card_w;
        let mut raw = vec![0u8; l.card_h * stride];
        raw[0] = 0;
        raw[1..1 + l.card_w].copy_from_slice(&canvas[..l.card_w]);

        let corner_pad = l.corner_pad;
        let top_blank_end = 1usize.max(
            (l.qr_y as i32)
                .min(l.by0 - corner_pad)
                .max(1) as usize,
        );
        let safe_qr_repeat_top = (l.qr_y + 1)
            .max((l.by0 + l.corner_arm + corner_pad + 2).max(1) as usize);
        let safe_qr_repeat_bot = (l.qr_y + l.qr_span)
            .min((l.by1 - l.corner_arm - corner_pad).max(0) as usize);

        for y in 1..l.card_h {
            let out_row = y * stride;
            raw[out_row] = 2; // Filter 2 (Up)
            if y < top_blank_end {
                continue;
            }
            if y >= safe_qr_repeat_top
                && y < safe_qr_repeat_bot
                && (y - l.qr_y) % l.module_px != 0
            {
                continue;
            }
            let cur_off = y * l.card_w;
            let prev_off = cur_off - l.card_w;
            for x in 0..l.card_w {
                raw[out_row + 1 + x] = canvas[cur_off + x].wrapping_sub(canvas[prev_off + x]);
            }
        }

        let idat = compress_zlib_fast(&raw);
        let plte = &pal.plte_chunk;
        let mut png = Vec::with_capacity(8 + 25 + 12 + plte.len() + 12 + idat.len() + 12);
        png.extend_from_slice(&[0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]);

        let mut ihdr = [0u8; 13];
        ihdr[0..4].copy_from_slice(&(l.card_w as u32).to_be_bytes());
        ihdr[4..8].copy_from_slice(&(l.card_h as u32).to_be_bytes());
        ihdr[8] = 8;
        ihdr[9] = 3;
        write_png_chunk(&mut png, b"IHDR", &ihdr);
        write_png_chunk(&mut png, b"PLTE", plte);
        write_png_chunk(&mut png, b"IDAT", &idat);
        write_png_chunk(&mut png, b"IEND", &[]);
        return png;
    }

    // Plain 1-bit Indexed PNG
    let min_quiet = 4usize;
    let target_sz = target_width as usize;
    let module_px = 1usize.max(target_sz / (n + min_quiet * 2));
    let img_size = target_sz.max((n + min_quiet * 2) * module_px);
    let qr_span_px = n * module_px;
    let margin_px = (img_size - qr_span_px) / 2;

    let row_bytes = (img_size + 7) >> 3;
    let stride = 1 + row_bytes;
    let mut raw = vec![0u8; img_size * stride];

    for y in 1..margin_px {
        raw[y * stride] = 2;
    }

    let mut packed_row = vec![0u8; row_bytes];
    for r in 0..n {
        packed_row.fill(0);
        let row_off = r * n;
        for c in 0..n {
            if modules[row_off + c] != 0 {
                let start_x = margin_px + c * module_px;
                let end_x = start_x + module_px;
                for x in start_x..end_x {
                    packed_row[x >> 3] |= 0x80 >> (x & 7);
                }
            }
        }
        let first_y = margin_px + r * module_px;
        let first_off = first_y * stride;
        raw[first_off] = 0;
        raw[first_off + 1..first_off + 1 + row_bytes].copy_from_slice(&packed_row);
        for dy in 1..module_px {
            raw[(first_y + dy) * stride] = 2;
        }
    }

    let bottom_start = margin_px + qr_span_px;
    if bottom_start < img_size {
        raw[bottom_start * stride] = 0;
        for y in (bottom_start + 1)..img_size {
            raw[y * stride] = 2;
        }
    }

    let idat = compress_zlib_fast(&raw);
    let mut png = Vec::with_capacity(8 + 25 + 18 + 12 + idat.len() + 12);
    png.extend_from_slice(&[0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]);

    let mut ihdr = [0u8; 13];
    ihdr[0..4].copy_from_slice(&(img_size as u32).to_be_bytes());
    ihdr[4..8].copy_from_slice(&(img_size as u32).to_be_bytes());
    ihdr[8] = 1;
    ihdr[9] = 3;
    write_png_chunk(&mut png, b"IHDR", &ihdr);
    write_png_chunk(&mut png, b"PLTE", &[255, 255, 255, 0, 0, 0]);
    write_png_chunk(&mut png, b"IDAT", &idat);
    write_png_chunk(&mut png, b"IEND", &[]);
    png
}

fn sanitize_escpos_ascii(s: &str) -> String {
    s.chars()
        .map(|c| {
            if c.is_ascii() && !c.is_ascii_control() {
                c
            } else {
                ' '
            }
        })
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

fn wrap_escpos_line(text: &str, cols: usize) -> Vec<String> {
    let clean = sanitize_escpos_ascii(text);
    if clean.is_empty() {
        return Vec::new();
    }
    let mut lines = Vec::new();
    let mut cur = String::new();
    for word in clean.split(' ') {
        if word.len() > cols {
            if !cur.is_empty() {
                lines.push(cur);
                cur = String::new();
            }
            let mut idx = 0;
            while idx < word.len() {
                let end = (idx + cols).min(word.len());
                lines.push(word[idx..end].to_string());
                idx = end;
            }
        } else if cur.is_empty() {
            cur.push_str(word);
        } else if cur.len() + 1 + word.len() <= cols {
            cur.push(' ');
            cur.push_str(word);
        } else {
            lines.push(cur);
            cur = word.to_string();
        }
    }
    if !cur.is_empty() {
        lines.push(cur);
    }
    lines
}

pub struct EscposDetails<'a> {
    pub bank_short: &'a str,
    pub account_label: &'a str,
    pub account_no: &'a str,
    pub account_name: &'a str,
    pub amount_text: &'a str,
    pub description: &'a str,
    pub store: &'a str,
}

pub fn render_qr_escpos(
    matrix: &QrMatrix,
    paper_mm: u8,
    cut: bool,
    details: &EscposDetails<'_>,
) -> Vec<u8> {
    let (max_dots, cols, target_qr_box) = if paper_mm == 58 {
        (384usize, 32usize, 264usize)
    } else {
        (576usize, 48usize, 384usize)
    };
    let x_bytes = max_dots / 8;
    let n = matrix.size;
    let module_px = 1usize.max(target_qr_box / n);
    let qr_px = n * module_px;
    let x_off = (max_dots.saturating_sub(qr_px)) / 2;
    let quiet_y = 8usize;
    let raster_h = qr_px + quiet_y * 2;

    let mut out = Vec::with_capacity(x_bytes * raster_h + 512);
    // ESC @ (Initialize)
    out.extend_from_slice(&[0x1B, 0x40]);
    // ESC a 1 (Center) + ESC E 1 (Bold ON)
    out.extend_from_slice(&[0x1B, 0x61, 0x01, 0x1B, 0x45, 0x01]);

    let header = if !details.store.trim().is_empty() {
        sanitize_escpos_ascii(details.store).to_ascii_uppercase()
    } else {
        "THANH TOAN CHUYEN KHOAN".to_string()
    };
    for line in wrap_escpos_line(&header, cols) {
        out.extend_from_slice(line.as_bytes());
        out.push(b'\n');
    }
    // ESC E 0 (Bold OFF)
    out.extend_from_slice(&[0x1B, 0x45, 0x00]);
    for _ in 0..cols {
        out.push(b'-');
    }
    out.push(b'\n');

    // GS v 0 (Raster Bit Image): 1D 76 30 00 xL xH yL yH
    out.extend_from_slice(&[
        0x1D,
        0x76,
        0x30,
        0x00,
        (x_bytes & 0xFF) as u8,
        ((x_bytes >> 8) & 0xFF) as u8,
        (raster_h & 0xFF) as u8,
        ((raster_h >> 8) & 0xFF) as u8,
    ]);

    // Top quiet zone
    out.resize(out.len() + quiet_y * x_bytes, 0u8);

    let mut row_buf = vec![0u8; x_bytes];
    for mr in 0..n {
        row_buf.fill(0);
        let row_off = mr * n;
        for mc in 0..n {
            if matrix.modules[row_off + mc] != 0 {
                let px_start = x_off + mc * module_px;
                let px_end = (px_start + module_px).min(max_dots);
                for x in px_start..px_end {
                    row_buf[x >> 3] |= 0x80 >> (x & 7);
                }
            }
        }
        for _ in 0..module_px {
            out.extend_from_slice(&row_buf);
        }
    }

    // Bottom quiet zone
    out.resize(out.len() + quiet_y * x_bytes, 0u8);
    out.push(b'\n');

    // ESC a 0 (Left align) for payment details
    out.extend_from_slice(&[0x1B, 0x61, 0x00]);
    let mut info_lines: Vec<String> = Vec::new();
    if !details.bank_short.is_empty() {
        info_lines.push(format!("Ngan hang: {}", details.bank_short));
    }
    if !details.account_name.is_empty() {
        info_lines.push(format!("Chu TK: {}", details.account_name));
    }
    if !details.account_no.is_empty() {
        info_lines.push(format!("{}{}", details.account_label, details.account_no));
    }
    if !details.amount_text.is_empty() {
        info_lines.push(format!("So tien: {}", details.amount_text));
    }
    if !details.description.is_empty() {
        info_lines.push(format!("Noi dung: {}", details.description));
    }
    for raw_line in info_lines {
        for wrapped in wrap_escpos_line(&raw_line, cols) {
            out.extend_from_slice(wrapped.as_bytes());
            out.push(b'\n');
        }
    }

    for _ in 0..cols {
        out.push(b'-');
    }
    out.push(b'\n');
    // ESC a 1 (Center) footer
    out.extend_from_slice(&[0x1B, 0x61, 0x01]);
    out.extend_from_slice(b"Powered by ViQR\n");
    // ESC d 3 (Feed 3 lines)
    out.extend_from_slice(&[0x1B, 0x64, 0x03]);
    if cut {
        // GS V 66 0 (Partial cut)
        out.extend_from_slice(&[0x1D, 0x56, 0x42, 0x00]);
    }
    out
}
