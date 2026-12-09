use std::collections::HashMap;
use std::fmt;
use std::sync::LazyLock;

use serde::de::{Deserializer, MapAccess, Visitor};
use unicode_normalization::UnicodeNormalization;

use crate::banks::{BankInfo, resolve_bank_strict};
use crate::emvco::{
    BuildFieldNames, BuildViqrInput, BuiltViqr, assert_safe_payment_text, build_viqr_payload,
    normalize_viet_text,
};
use crate::error::ViqrError;

#[derive(Debug, Clone)]
pub enum ParamValue {
    Str(String),
    Int(i64),
    Float(f64),
    Bool(bool),
    Null,
}

#[derive(Debug, Clone)]
pub struct SlotEntry {
    pub key: String,
    pub value: ParamValue,
}

pub struct SchemaDef {
    key_to_slot: HashMap<&'static str, &'static str>,
    all_keys: Vec<&'static str>,
}

fn build_schema(groups: &[(&'static str, &[&'static str])]) -> SchemaDef {
    let mut key_to_slot = HashMap::new();
    let mut all_keys = Vec::new();
    for &(slot, aliases) in groups {
        for &k in aliases {
            key_to_slot.insert(k, slot);
            all_keys.push(k);
        }
    }
    SchemaDef {
        key_to_slot,
        all_keys,
    }
}

pub static EMPTY_SCHEMA: LazyLock<SchemaDef> = LazyLock::new(|| build_schema(&[]));

pub static GENERATE_SCHEMA: LazyLock<SchemaDef> = LazyLock::new(|| {
    build_schema(&[
        ("bank", &["bank", "bank_bin", "bankBin", "bin"]),
        ("accountNo", &["account_no", "account", "accountNo", "acc"]),
        ("accountName", &["account_name", "accountName", "holder"]),
        ("amount", &["amount"]),
        ("description", &["info", "addInfo", "description", "des"]),
        ("serviceType", &["service", "service_type", "serviceType"]),
        ("billNumber", &["bill_no", "billNumber"]),
        ("referenceLabel", &["ref", "referenceLabel"]),
        ("format", &["format"]),
        ("imgType", &["type", "img_type"]),
        ("size", &["size"]),
        ("ecl", &["ecl"]),
        ("footer", &["footer"]),
        ("showInfo", &["show_info", "showinfo", "showInfo"]),
        ("store", &["store", "shop", "store_label", "storeLabel"]),
        ("maxInfoLen", &["max_info_len", "additionalDataMaxLength"]),
        ("paper", &["paper", "paper_width"]),
        ("cut", &["cut", "auto_cut"]),
        ("sig", &["sig", "signature"]),
        ("kid", &["kid", "key_id"]),
        ("exp", &["exp", "expires"]),
    ])
});

pub static SIGN_SCHEMA: LazyLock<SchemaDef> = LazyLock::new(|| {
    build_schema(&[
        ("bank", &["bank", "bank_bin", "bankBin", "bin"]),
        ("accountNo", &["account_no", "account", "accountNo", "acc"]),
        ("accountName", &["account_name", "accountName", "holder"]),
        ("amount", &["amount"]),
        ("description", &["info", "addInfo", "description", "des"]),
        ("serviceType", &["service", "service_type", "serviceType"]),
        ("billNumber", &["bill_no", "billNumber"]),
        ("referenceLabel", &["ref", "referenceLabel"]),
        ("format", &["format"]),
        ("imgType", &["type", "img_type"]),
        ("size", &["size"]),
        ("ecl", &["ecl"]),
        ("footer", &["footer"]),
        ("showInfo", &["show_info", "showinfo", "showInfo"]),
        ("store", &["store", "shop", "store_label", "storeLabel"]),
        ("maxInfoLen", &["max_info_len", "additionalDataMaxLength"]),
        ("paper", &["paper", "paper_width"]),
        ("cut", &["cut", "auto_cut"]),
        ("kid", &["kid", "key_id"]),
        ("secret", &["secret", "signing_secret"]),
        ("exp", &["exp", "expires"]),
        ("ttl", &["ttl", "expires_in"]),
    ])
});

pub static BANKS_SCHEMA: LazyLock<SchemaDef> =
    LazyLock::new(|| build_schema(&[("q", &["q"]), ("transfer", &["transfer"])]));

pub static PARSE_SCHEMA: LazyLock<SchemaDef> = LazyLock::new(|| {
    build_schema(&[
        ("qr", &["qr", "qr_string", "qrCode"]),
        ("strictCrc", &["strict_crc", "strictCrc"]),
    ])
});

fn levenshtein_distance(a: &str, b: &str) -> usize {
    let s: Vec<char> = a.to_lowercase().chars().collect();
    let t: Vec<char> = b.to_lowercase().chars().collect();
    if s == t {
        return 0;
    }
    let m = s.len();
    let n = t.len();
    if m.abs_diff(n) > 4 {
        return 99;
    }
    let mut dp: Vec<usize> = (0..=n).collect();
    for i in 1..=m {
        let mut prev = dp[0];
        dp[0] = i;
        for j in 1..=n {
            let temp = dp[j];
            let cost = usize::from(s[i - 1] != t[j - 1]);
            dp[j] = (dp[j] + 1).min(dp[j - 1] + 1).min(prev + cost);
            prev = temp;
        }
    }
    dp[n]
}

fn suggest_closest_param<'a>(unknown_key: &str, all_keys: &[&'a str]) -> Option<&'a str> {
    let mut best: Option<&'a str> = None;
    let mut best_dist = 3usize;
    for &candidate in all_keys {
        let d = levenshtein_distance(unknown_key, candidate);
        if d < best_dist {
            best_dist = d;
            best = Some(candidate);
        }
    }
    best
}

pub fn has_malicious_chars(s: &str) -> bool {
    s.chars().any(|c| {
        matches!(
            c,
            '\x00'..='\x08'
                | '\x0B'
                | '\x0C'
                | '\x0E'..='\x1F'
                | '\x7F'
                | '\u{202A}'..='\u{202E}'
                | '\u{2066}'..='\u{2069}'
        )
    })
}

pub fn extract_strict_slots(
    entries: Vec<(String, ParamValue)>,
    schema: &SchemaDef,
) -> Result<HashMap<&'static str, SlotEntry>, ViqrError> {
    if entries.len() > 22 {
        return Err(ViqrError::bad_request_msg(
            "qr.invalid_param",
            "Số lượng tham số vượt quá giới hạn cho phép (tối đa 22 tham số).",
            None,
        ));
    }

    let mut slots: HashMap<&'static str, SlotEntry> = HashMap::with_capacity(entries.len());
    let mut used_slot_key: HashMap<&'static str, String> = HashMap::with_capacity(entries.len());

    for (raw_key, raw_val) in entries {
        let Some(&slot) = schema.key_to_slot.get(raw_key.as_str()) else {
            let hint = suggest_closest_param(&raw_key, &schema.all_keys)
                .map(|sug| format!(" Có phải bạn muốn dùng '{}'?", sug))
                .unwrap_or_default();
            return Err(ViqrError::bad_request_msg(
                "qr.unknown_param",
                format!("Tham số '{}' không hợp lệ.{}", raw_key, hint),
                Some(&raw_key),
            ));
        };

        if let Some(prev_key) = used_slot_key.get(slot) {
            let msg = if prev_key == &raw_key {
                format!("Tham số '{}' bị truyền trùng lặp nhiều lần.", raw_key)
            } else {
                format!(
                    "Không được truyền đồng thời cả '{}' và '{}'.",
                    prev_key, raw_key
                )
            };
            return Err(ViqrError::bad_request_msg(
                "qr.duplicate_param",
                msg,
                Some(&raw_key),
            ));
        }

        if let ParamValue::Str(ref s) = raw_val {
            if has_malicious_chars(s) {
                return Err(ViqrError::bad_request_msg(
                    "qr.invalid_param",
                    format!(
                        "Tham số '{}' chứa ký tự điều khiển hoặc mã định hướng Unicode không an toàn.",
                        raw_key
                    ),
                    Some(&raw_key),
                ));
            }
        }

        used_slot_key.insert(slot, raw_key.clone());
        slots.insert(
            slot,
            SlotEntry {
                key: raw_key,
                value: raw_val,
            },
        );
    }

    Ok(slots)
}

/// Parses URL query string strictly (preserving duplicate keys and `+` -> space just like URLSearchParams).
pub fn parse_query_entries(raw_query: &str) -> Result<Vec<(String, ParamValue)>, ViqrError> {
    if raw_query.is_empty() {
        return Ok(Vec::new());
    }
    let mut out = Vec::new();
    for pair in raw_query.split('&') {
        if pair.is_empty() {
            continue;
        }
        let (k_raw, v_raw) = match pair.split_once('=') {
            Some((k, v)) => (k, v),
            None => (pair, ""),
        };
        let key = decode_form_component(k_raw)?;
        let val = decode_form_component(v_raw)?;
        out.push((key, ParamValue::Str(val)));
    }
    Ok(out)
}

pub fn decode_form_component(input: &str) -> Result<String, ViqrError> {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0usize;
    while i < bytes.len() {
        match bytes[i] {
            b'+' => {
                out.push(b' ');
                i += 1;
            }
            b'%' => {
                if i + 2 < bytes.len() {
                    let hi = (bytes[i + 1] as char).to_digit(16);
                    let lo = (bytes[i + 2] as char).to_digit(16);
                    if let (Some(h), Some(l)) = (hi, lo) {
                        out.push(((h << 4) | l) as u8);
                        i += 3;
                        continue;
                    }
                }
                // WHATWG application/x-www-form-urlencoded §5.1: literal '%' (e.g. "10%") stays '%'
                out.push(b'%');
                i += 1;
            }
            b => {
                out.push(b);
                i += 1;
            }
        }
    }
    String::from_utf8(out).map_err(|_| {
        ViqrError::bad_request_msg(
            "qr.invalid_param",
            "Tham số trên URL chứa chuỗi byte UTF-8 không hợp lệ.",
            None,
        )
    })
}

pub fn decode_path_segment(input: &str) -> Result<String, ViqrError> {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0usize;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            if i + 2 >= bytes.len() {
                return Err(ViqrError::bad_request_msg(
                    "qr.invalid_param",
                    "Đường dẫn mã ngân hàng chứa ký tự mã hóa URL không hợp lệ.",
                    Some("bank"),
                ));
            }
            let hi = (bytes[i + 1] as char).to_digit(16);
            let lo = (bytes[i + 2] as char).to_digit(16);
            match (hi, lo) {
                (Some(h), Some(l)) => {
                    out.push(((h << 4) | l) as u8);
                    i += 3;
                }
                _ => {
                    return Err(ViqrError::bad_request_msg(
                        "qr.invalid_param",
                        "Đường dẫn mã ngân hàng chứa ký tự mã hóa URL không hợp lệ.",
                        Some("bank"),
                    ));
                }
            }
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8(out).map_err(|_| {
        ViqrError::bad_request_msg(
            "qr.invalid_param",
            "Đường dẫn mã ngân hàng chứa ký tự mã hóa URL không hợp lệ.",
            Some("bank"),
        )
    })
}

/// Strict JSON body parser that preserves duplicate keys (so duplicate identical keys are also caught!)
/// and rejects nested objects/arrays cleanly.
pub fn parse_strict_json_entries(body: &[u8]) -> Result<Vec<(String, ParamValue)>, ViqrError> {
    struct EntriesVisitor;

    impl<'de> Visitor<'de> for EntriesVisitor {
        type Value = Result<Vec<(String, ParamValue)>, ViqrError>;

        fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
            formatter.write_str("a JSON object")
        }

        fn visit_map<M>(self, mut access: M) -> Result<Self::Value, M::Error>
        where
            M: MapAccess<'de>,
        {
            let mut entries = Vec::new();
            while let Some((key, val)) = access.next_entry::<String, serde_json::Value>()? {
                let pv = match val {
                    serde_json::Value::Null => ParamValue::Null,
                    serde_json::Value::Bool(b) => ParamValue::Bool(b),
                    serde_json::Value::String(s) => ParamValue::Str(s),
                    serde_json::Value::Number(n) => {
                        if let Some(i) = n.as_i64() {
                            ParamValue::Int(i)
                        } else if let Some(f) = n.as_f64() {
                            if f.fract() == 0.0 && f >= (i64::MIN as f64) && f <= (i64::MAX as f64)
                            {
                                ParamValue::Int(f as i64)
                            } else {
                                ParamValue::Float(f)
                            }
                        } else {
                            return Ok(Err(ViqrError::bad_request_msg(
                                "qr.invalid_param",
                                format!("Tham số '{}' có giá trị số vượt ngưỡng.", key),
                                Some(&key),
                            )));
                        }
                    }
                    serde_json::Value::Array(_) | serde_json::Value::Object(_) => {
                        return Ok(Err(ViqrError::bad_request_msg(
                            "qr.invalid_param",
                            format!(
                                "Tham số '{}' có kiểu dữ liệu không hợp lệ (chỉ chấp nhận chuỗi, số hoặc boolean).",
                                key
                            ),
                            Some(&key),
                        )));
                    }
                };
                entries.push((key, pv));
            }
            Ok(Ok(entries))
        }
    }

    let text = std::str::from_utf8(body)
        .map_err(|_| ViqrError::bad_request("qr.invalid_json", None))?;
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return Err(ViqrError::bad_request_msg(
            "qr.invalid_json",
            "Body JSON không được để trống.",
            None,
        ));
    }
    if !trimmed.starts_with('{') {
        // Verify valid JSON first: if invalid syntax -> qr.invalid_json default message; if valid array/primitive -> object required message
        let _: serde_json::Value = serde_json::from_str(trimmed)
            .map_err(|_| ViqrError::bad_request("qr.invalid_json", None))?;
        return Err(ViqrError::bad_request_msg(
            "qr.invalid_json",
            "Body JSON bắt buộc phải là một đối tượng (JSON Object).",
            None,
        ));
    }

    let mut de = serde_json::Deserializer::from_str(trimmed);
    let res = de
        .deserialize_map(EntriesVisitor)
        .map_err(|_| ViqrError::bad_request("qr.invalid_json", None))?;
    de.end()
        .map_err(|_| ViqrError::bad_request("qr.invalid_json", None))?;
    res
}

pub fn parse_boolean_option(
    entry: Option<&SlotEntry>,
    default_val: Option<bool>,
) -> Result<Option<bool>, ViqrError> {
    let Some(slot) = entry else {
        return Ok(default_val);
    };
    match &slot.value {
        ParamValue::Null => Ok(default_val),
        ParamValue::Bool(b) => Ok(Some(*b)),
        ParamValue::Int(1) => Ok(Some(true)),
        ParamValue::Int(0) => Ok(Some(false)),
        ParamValue::Str(s) => match s.trim().to_ascii_lowercase().as_str() {
            "1" | "true" => Ok(Some(true)),
            "0" | "false" => Ok(Some(false)),
            _ => Err(ViqrError::bad_request_msg(
                "qr.invalid_param",
                format!(
                    "Tham số '{}' chỉ chấp nhận '1', '0', 'true' hoặc 'false'.",
                    slot.key
                ),
                Some(&slot.key),
            )),
        },
        _ => Err(ViqrError::bad_request_msg(
            "qr.invalid_param",
            format!(
                "Tham số '{}' chỉ chấp nhận '1', '0', 'true' hoặc 'false'.",
                slot.key
            ),
            Some(&slot.key),
        )),
    }
}

pub fn parse_strict_render_size(
    entry: Option<&SlotEntry>,
    default_size: u32,
    max_size: u32,
    max_svg_size: u32,
    max_png_size: u32,
) -> Result<u32, ViqrError> {
    let Some(slot) = entry else {
        return Ok(default_size);
    };
    let n: u32 = match &slot.value {
        ParamValue::Null => return Ok(default_size),
        ParamValue::Bool(_) | ParamValue::Float(_) => {
            return Err(ViqrError::bad_request(
                "qr.invalid_render_size",
                Some(&slot.key),
            ))
        }
        ParamValue::Int(i) => {
            if *i < 0 {
                return Err(ViqrError::bad_request(
                    "qr.invalid_render_size",
                    Some(&slot.key),
                ));
            }
            u32::try_from(*i).map_err(|_| {
                ViqrError::bad_request("qr.invalid_render_size", Some(&slot.key))
            })?
        }
        ParamValue::Str(s) => {
            let raw = s.trim();
            if raw.is_empty() || !raw.bytes().all(|b| b.is_ascii_digit()) {
                return Err(ViqrError::bad_request(
                    "qr.invalid_render_size",
                    Some(&slot.key),
                ));
            }
            raw.parse::<u32>().map_err(|_| {
                ViqrError::bad_request("qr.invalid_render_size", Some(&slot.key))
            })?
        }
    };

    if n < 100 || n > max_size {
        if max_size == max_png_size && max_png_size < max_svg_size {
            return Err(ViqrError::bad_request_msg(
                "qr.invalid_render_size",
                format!(
                    "Kích thước ảnh PNG (size) phải là số nguyên từ 100 đến {} (ảnh vector SVG hỗ trợ tới {}).",
                    max_png_size, max_svg_size
                ),
                Some(&slot.key),
            ));
        }
        return Err(ViqrError::bad_request(
            "qr.invalid_render_size",
            Some(&slot.key),
        ));
    }
    Ok(n)
}

const VALID_STORE_EXTRA_CHARS: &str =
    "ÀÁÂÃÈÉÊÌÍÒÓÔÕÙÚÝàáâãèéêìíòóôõùúýĂăĐđĨĩŨũƠơƯưẠạẢảẤấẦầẨẩẪẫẬậẮắẰằẲẳẴẵẶặẸẹẺẻẼẽẾếỀềỂểỄễỆệỈỉỊịỌọỎỏỐốỒồỔổỖỗỘộỚớỜờỞởỠỡỢợỤụỦủỨứỪừỬửỮữỰựỲỳỴỵỶỷỸỹ .,'&()+%#/ _-";

fn is_valid_store_label(s: &str) -> bool {
    !s.is_empty()
        && s.chars()
            .all(|c| c.is_ascii_alphanumeric() || VALID_STORE_EXTRA_CHARS.contains(c))
}

#[derive(Debug, Clone)]
pub struct NormalizedGenerate {
    pub bank_info: &'static BankInfo,
    pub qr_result: BuiltViqr,
    pub formatted_account_name: String,
    pub formatted_store: String,
    pub format: &'static str,   // "image" | "json"
    pub img_type: &'static str, // "svg" | "png" | "escpos"
    pub target_size: u32,
    pub ecl: char,
    pub show_footer: bool,
    pub show_info: bool,
    pub paper: u8,              // 58 | 80
    pub cut: bool,
    pub sig: Option<String>,
    pub kid: Option<String>,
    pub exp: Option<u64>,
}

fn is_missing_slot(entry: Option<&SlotEntry>) -> bool {
    match entry {
        None => true,
        Some(e) => match &e.value {
            ParamValue::Null => true,
            ParamValue::Str(s) => s.trim().is_empty(),
            _ => false,
        },
    }
}

pub fn validate_and_normalize_generate(
    slots: &HashMap<&'static str, SlotEntry>,
    default_format: &'static str,
    max_png_size: u32,
    max_svg_size: u32,
) -> Result<NormalizedGenerate, ViqrError> {
    let mut missing: Vec<String> = Vec::new();
    let bank_slot = slots.get("bank");
    let acc_slot = slots.get("accountNo");

    if is_missing_slot(bank_slot) {
        missing.push(
            bank_slot
                .map(|s| s.key.clone())
                .unwrap_or_else(|| "bank".to_string()),
        );
    }
    if is_missing_slot(acc_slot) {
        missing.push(
            acc_slot
                .map(|s| s.key.clone())
                .unwrap_or_else(|| "account_no".to_string()),
        );
    }
    if !missing.is_empty() {
        return Err(ViqrError::bad_request_msg(
            "qr.missing_param",
            format!("Thiếu tham số bắt buộc: {}.", missing.join(", ")),
            Some(&missing[0]),
        ));
    }

    let bank_entry = bank_slot.unwrap();
    let acc_entry = acc_slot.unwrap();
    let bank_info = resolve_bank_strict(&bank_entry.value, &bank_entry.key)?;

    let mut format = default_format;
    if let Some(fmt_slot) = slots.get("format") {
        if !matches!(fmt_slot.value, ParamValue::Null) {
            let ParamValue::Str(ref s) = fmt_slot.value else {
                return Err(ViqrError::bad_request(
                    "qr.invalid_format",
                    Some(&fmt_slot.key),
                ));
            };
            format = match s.trim().to_ascii_lowercase().as_str() {
                "image" => "image",
                "json" => "json",
                _ => {
                    return Err(ViqrError::bad_request(
                        "qr.invalid_format",
                        Some(&fmt_slot.key),
                    ))
                }
            };
        }
    }

    let mut img_type = "svg";
    if let Some(tp_slot) = slots.get("imgType") {
        if !matches!(tp_slot.value, ParamValue::Null) {
            let ParamValue::Str(ref s) = tp_slot.value else {
                return Err(ViqrError::bad_request(
                    "qr.invalid_image_type",
                    Some(&tp_slot.key),
                ));
            };
            img_type = match s.trim().to_ascii_lowercase().as_str() {
                "svg" => "svg",
                "png" => "png",
                "escpos" => "escpos",
                _ => {
                    return Err(ViqrError::bad_request_msg(
                        "qr.invalid_image_type",
                        "Định dạng ảnh (type) chỉ chấp nhận 'svg', 'png' hoặc 'escpos'.",
                        Some(&tp_slot.key),
                    ))
                }
            };
        }
    }

    let max_allowed_size = if format == "image" && img_type == "png" {
        max_png_size
    } else {
        max_svg_size
    };
    let target_size = parse_strict_render_size(
        slots.get("size"),
        360,
        max_allowed_size,
        max_svg_size,
        max_png_size,
    )?;

    let mut ecl = 'M';
    if let Some(ecl_slot) = slots.get("ecl") {
        if !matches!(ecl_slot.value, ParamValue::Null) {
            let ParamValue::Str(ref s) = ecl_slot.value else {
                return Err(ViqrError::bad_request(
                    "qr.invalid_ecl",
                    Some(&ecl_slot.key),
                ));
            };
            ecl = match s.trim().to_ascii_uppercase().as_str() {
                "L" => 'L',
                "M" => 'M',
                "Q" => 'Q',
                "H" => 'H',
                _ => {
                    return Err(ViqrError::bad_request(
                        "qr.invalid_ecl",
                        Some(&ecl_slot.key),
                    ))
                }
            };
        }
    }

    let show_footer = parse_boolean_option(slots.get("footer"), Some(true))?.unwrap_or(true);
    let show_info = parse_boolean_option(slots.get("showInfo"), Some(false))?.unwrap_or(false);

    let mut formatted_account_name = String::new();
    if let Some(an_slot) = slots.get("accountName") {
        if !matches!(an_slot.value, ParamValue::Null) {
            let ParamValue::Str(ref s) = an_slot.value else {
                return Err(ViqrError::bad_request_msg(
                    "qr.invalid_param",
                    format!("Tham số '{}' phải là chuỗi ký tự.", an_slot.key),
                    Some(&an_slot.key),
                ));
            };
            let raw_name = s.trim();
            if raw_name.encode_utf16().count() > 150 {
                return Err(ViqrError::bad_request_msg(
                    "qr.invalid_param",
                    "Tên chủ tài khoản tối đa 50 ký tự.",
                    Some(&an_slot.key),
                ));
            }
            if !raw_name.is_empty() {
                assert_safe_payment_text(raw_name, &an_slot.key, "qr.invalid_param")?;
                let norm_name = normalize_viet_text(raw_name).to_ascii_uppercase();
                let valid_chars = !norm_name.is_empty()
                    && norm_name.bytes().all(|b| {
                        b.is_ascii_uppercase()
                            || b.is_ascii_digit()
                            || matches!(
                                b,
                                b' ' | b'.' | b',' | b'\'' | b'&' | b'+' | b'(' | b')' | b'/' | b'-'
                            )
                    });
                if !valid_chars {
                    return Err(ViqrError::bad_request_msg(
                        "qr.invalid_param",
                        "Tên chủ tài khoản chứa ký tự đặc biệt không hợp lệ theo chuẩn ngân hàng.",
                        Some(&an_slot.key),
                    ));
                }
                assert_safe_payment_text(&norm_name, &an_slot.key, "qr.invalid_param")?;
                if norm_name.len() > 50 {
                    return Err(ViqrError::bad_request_msg(
                        "qr.invalid_param",
                        "Tên chủ tài khoản tối đa 50 ký tự.",
                        Some(&an_slot.key),
                    ));
                }
                formatted_account_name = norm_name;
            }
        }
    }

    let mut formatted_store = String::new();
    if let Some(st_slot) = slots.get("store") {
        if !matches!(st_slot.value, ParamValue::Null) {
            let ParamValue::Str(ref s) = st_slot.value else {
                return Err(ViqrError::bad_request_msg(
                    "qr.invalid_param",
                    format!("Tham số '{}' phải là chuỗi ký tự.", st_slot.key),
                    Some(&st_slot.key),
                ));
            };
            let raw_store = s.trim();
            if raw_store.encode_utf16().count() > 150 {
                return Err(ViqrError::bad_request_msg(
                    "qr.invalid_param",
                    "Tên cửa hàng / điểm thu (store) tối đa 50 ký tự.",
                    Some(&st_slot.key),
                ));
            }
            if !raw_store.is_empty() {
                assert_safe_payment_text(raw_store, &st_slot.key, "qr.invalid_param")?;
                let ascii_check = normalize_viet_text(raw_store);
                assert_safe_payment_text(&ascii_check, &st_slot.key, "qr.invalid_param")?;

                let nfc: String = raw_store.nfc().collect();
                let collapsed = nfc.split_whitespace().collect::<Vec<_>>().join(" ");
                if !is_valid_store_label(&collapsed) {
                    return Err(ViqrError::bad_request_msg(
                        "qr.invalid_param",
                        "Tên cửa hàng / điểm thu (store) chứa ký tự đặc biệt không hợp lệ.",
                        Some(&st_slot.key),
                    ));
                }
                if collapsed.chars().count() > 50 {
                    return Err(ViqrError::bad_request_msg(
                        "qr.invalid_param",
                        "Tên cửa hàng / điểm thu (store) tối đa 50 ký tự.",
                        Some(&st_slot.key),
                    ));
                }
                formatted_store = collapsed;
            }
        }
    }

    let mut max_info_len = 50usize;
    if let Some(ml_slot) = slots.get("maxInfoLen") {
        if !matches!(ml_slot.value, ParamValue::Null) {
            let parsed_len = match &ml_slot.value {
                ParamValue::Bool(_) | ParamValue::Float(_) => {
                    return Err(ViqrError::bad_request_msg(
                        "qr.invalid_param",
                        "Giới hạn max_info_len phải là số nguyên từ 1 đến 95.",
                        Some(&ml_slot.key),
                    ))
                }
                ParamValue::Int(i) => usize::try_from(*i).unwrap_or(0),
                ParamValue::Str(s) => {
                    let raw = s.trim();
                    if raw.is_empty() || !raw.bytes().all(|b| b.is_ascii_digit()) {
                        return Err(ViqrError::bad_request_msg(
                            "qr.invalid_param",
                            "Giới hạn max_info_len phải là số nguyên từ 1 đến 95.",
                            Some(&ml_slot.key),
                        ));
                    }
                    raw.parse::<usize>().unwrap_or(0)
                }
                ParamValue::Null => unreachable!(),
            };
            if !(1..=95).contains(&parsed_len) {
                return Err(ViqrError::bad_request_msg(
                    "qr.invalid_param",
                    "Giới hạn max_info_len phải là số nguyên từ 1 đến 95.",
                    Some(&ml_slot.key),
                ));
            }
            max_info_len = parsed_len;
        }
    }

    let qr_result = build_viqr_payload(BuildViqrInput {
        bank_bin: bank_info.bin,
        account_no: Some(&acc_entry.value),
        amount: slots.get("amount").map(|e| &e.value),
        description: slots.get("description").map(|e| &e.value),
        bill_number: slots.get("billNumber").map(|e| &e.value),
        reference_label: slots.get("referenceLabel").map(|e| &e.value),
        service_type: slots.get("serviceType").map(|e| &e.value),
        max_purpose_length: max_info_len,
        field_names: BuildFieldNames {
            bank: &bank_entry.key,
            account_no: &acc_entry.key,
            amount: slots
                .get("amount")
                .map(|e| e.key.as_str())
                .unwrap_or("amount"),
            description: slots
                .get("description")
                .map(|e| e.key.as_str())
                .unwrap_or("info"),
            bill_number: slots
                .get("billNumber")
                .map(|e| e.key.as_str())
                .unwrap_or("bill_no"),
            reference_label: slots
                .get("referenceLabel")
                .map(|e| e.key.as_str())
                .unwrap_or("ref"),
            service_type: slots
                .get("serviceType")
                .map(|e| e.key.as_str())
                .unwrap_or("service"),
            max_info_len: slots
                .get("maxInfoLen")
                .map(|e| e.key.as_str())
                .unwrap_or("max_info_len"),
        },
    })?;

    let mut paper: u8 = 80;
    if let Some(paper_slot) = slots.get("paper") {
        if !matches!(paper_slot.value, ParamValue::Null) {
            let parsed = match &paper_slot.value {
                ParamValue::Int(i) => *i,
                ParamValue::Str(s) => {
                    let raw = s.trim();
                    if raw == "58" {
                        58
                    } else if raw == "80" {
                        80
                    } else {
                        -1
                    }
                }
                _ => -1,
            };
            if parsed != 58 && parsed != 80 {
                return Err(ViqrError::bad_request_msg(
                    "qr.invalid_param",
                    "Khổ giấy nhiệt (paper) chỉ chấp nhận 58 hoặc 80 (mm).",
                    Some(&paper_slot.key),
                ));
            }
            paper = parsed as u8;
        }
    }
    let cut = parse_boolean_option(slots.get("cut"), Some(true))?.unwrap_or(true);

    let mut sig: Option<String> = None;
    if let Some(sig_slot) = slots.get("sig") {
        if !matches!(sig_slot.value, ParamValue::Null) {
            let ParamValue::Str(ref s) = sig_slot.value else {
                return Err(ViqrError::bad_request_msg(
                    "qr.invalid_param",
                    format!("Tham số '{}' phải là chuỗi ký tự.", sig_slot.key),
                    Some(&sig_slot.key),
                ));
            };
            let raw = s.trim();
            if !raw.is_empty() {
                if raw.len() > 128
                    || !raw
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
                {
                    return Err(ViqrError::new(
                        "qr.invalid_signature",
                        None,
                        http::StatusCode::FORBIDDEN,
                        Some(&sig_slot.key),
                    ));
                }
                sig = Some(raw.to_string());
            }
        }
    }

    let mut kid: Option<String> = None;
    if let Some(kid_slot) = slots.get("kid") {
        if !matches!(kid_slot.value, ParamValue::Null) {
            let ParamValue::Str(ref s) = kid_slot.value else {
                return Err(ViqrError::bad_request_msg(
                    "qr.invalid_param",
                    format!("Tham số '{}' phải là chuỗi ký tự.", kid_slot.key),
                    Some(&kid_slot.key),
                ));
            };
            let raw = s.trim();
            if !raw.is_empty() {
                if !(4..=32).contains(&raw.len())
                    || !raw
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
                {
                    return Err(ViqrError::bad_request_msg(
                        "qr.invalid_param",
                        "Mã định danh khóa (kid) chỉ chấp nhận 4–32 ký tự chữ, số, '-' hoặc '_'.",
                        Some(&kid_slot.key),
                    ));
                }
                kid = Some(raw.to_string());
            }
        }
    }

    let mut exp: Option<u64> = None;
    if let Some(exp_slot) = slots.get("exp") {
        if !matches!(exp_slot.value, ParamValue::Null) {
            let parsed_exp = match &exp_slot.value {
                ParamValue::Int(i) if *i > 0 => *i as u64,
                ParamValue::Str(s) => {
                    let raw = s.trim();
                    if raw.is_empty() || !raw.bytes().all(|b| b.is_ascii_digit()) {
                        return Err(ViqrError::bad_request_msg(
                            "qr.invalid_param",
                            "Thời hạn (exp) phải là Unix timestamp nguyên dương (giây).",
                            Some(&exp_slot.key),
                        ));
                    }
                    raw.parse::<u64>().ok().filter(|&v| v > 0).ok_or_else(|| {
                        ViqrError::bad_request_msg(
                            "qr.invalid_param",
                            "Thời hạn (exp) phải là Unix timestamp nguyên dương (giây).",
                            Some(&exp_slot.key),
                        )
                    })?
                }
                _ => {
                    return Err(ViqrError::bad_request_msg(
                        "qr.invalid_param",
                        "Thời hạn (exp) phải là Unix timestamp nguyên dương (giây).",
                        Some(&exp_slot.key),
                    ))
                }
            };
            exp = Some(parsed_exp);
        }
    }

    Ok(NormalizedGenerate {
        bank_info,
        qr_result,
        formatted_account_name,
        formatted_store,
        format,
        img_type,
        target_size,
        ecl,
        show_footer,
        show_info,
        paper,
        cut,
        sig,
        kid,
        exp,
    })
}
