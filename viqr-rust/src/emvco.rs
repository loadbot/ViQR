use std::collections::HashMap;
use std::sync::LazyLock;

use regex::Regex;
use serde::Serialize;
use unicode_normalization::UnicodeNormalization;

use crate::banks::find_bank;
use crate::error::ViqrError;
use crate::schema::ParamValue;

const fn build_crc16_table() -> [u16; 256] {
    let mut table = [0u16; 256];
    let mut i = 0usize;
    while i < 256 {
        let mut crc = (i as u16) << 8;
        let mut bit = 0;
        while bit < 8 {
            if (crc & 0x8000) != 0 {
                crc = (crc << 1) ^ 0x1021;
            } else {
                crc <<= 1;
            }
            bit += 1;
        }
        table[i] = crc;
        i += 1;
    }
    table
}

const CRC16_TABLE: [u16; 256] = build_crc16_table();

pub fn calc_crc16_bytes(bytes: &[u8]) -> u16 {
    let mut crc: u16 = 0xffff;
    for &b in bytes {
        let idx = (((crc >> 8) as u8) ^ b) as usize;
        crc = CRC16_TABLE[idx] ^ (crc << 8);
    }
    crc
}

pub fn calc_crc16(s: &str) -> u16 {
    calc_crc16_bytes(s.as_bytes())
}

pub fn format_crc_hex(crc: u16) -> String {
    format!("{:04X}", crc)
}

pub fn verify_viqr_crc(qr_string: &str) -> bool {
    let bytes = qr_string.as_bytes();
    if bytes.len() < 8 {
        return false;
    }
    let tag_pos = bytes.len() - 8;
    if &bytes[tag_pos..tag_pos + 4] != b"6304" {
        return false;
    }
    let tail = &bytes[tag_pos + 4..];
    if !tail.iter().all(|b| b.is_ascii_hexdigit()) {
        return false;
    }
    let expected = format_crc_hex(calc_crc16_bytes(&bytes[..tag_pos + 4]));
    tail.eq_ignore_ascii_case(expected.as_bytes())
}

pub fn normalize_viet_text(text: &str) -> String {
    let raw = text.trim();
    if raw.is_empty() {
        return String::new();
    }

    if raw.bytes().all(|b| (0x20..=0x7e).contains(&b)) {
        let mut out = String::with_capacity(raw.len());
        let mut prev_space = false;
        for ch in raw.chars() {
            if ch.is_ascii_whitespace() {
                if !prev_space {
                    out.push(' ');
                    prev_space = true;
                }
            } else {
                out.push(ch);
                prev_space = false;
            }
        }
        return out.trim().to_string();
    }

    let mut out = String::with_capacity(raw.len());
    let mut prev_space = false;
    for ch in raw
        .chars()
        .map(|c| match c {
            'đ' => 'd',
            'Đ' => 'D',
            other => other,
        })
        .nfd()
    {
        if ('\u{0300}'..='\u{036f}').contains(&ch) {
            continue;
        }
        if ch.is_whitespace() {
            if !prev_space && !out.is_empty() {
                out.push(' ');
                prev_space = true;
            }
        } else if ('\x20'..='\x7e').contains(&ch) {
            out.push(ch);
            prev_space = false;
        }
    }
    if out.ends_with(' ') {
        out.pop();
    }
    out
}

static UNSAFE_PAYMENT_TEXT_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?i-u)[<>]|(?:https?|ftp)://|(?:javascript|vbscript)\s*:|data:(?:text|image|application)/|\bwww\.[a-z0-9-]+\.[a-z]{2,}|\b(?:bit\.ly|tinyurl\.com|t\.me|zalo\.me|fb\.com|fb\.me|cutt\.ly|rebrand\.ly|shorturl\.at|is\.gd|v\.gd|goo\.gl|s\.id)\b|\b[a-z0-9-]{2,}\.(?:xyz|top|click|win|bet|buzz|icu)\b|\b[a-z0-9-]{2,}\.(?:com|vn|net|org|io|co|info|me|cc|vip|online|shop|site|link|app)/[a-z0-9_?=&%#./-]*",
    )
    .expect("valid unsafe payment text regex")
});

pub fn assert_safe_payment_text(
    raw_text: &str,
    field_label: &str,
    err_code: &'static str,
) -> Result<(), ViqrError> {
    if UNSAFE_PAYMENT_TEXT_RE.is_match(raw_text) {
        return Err(ViqrError::bad_request_msg(
            err_code,
            format!(
                "Trường '{}' không được chứa đường dẫn website, liên kết rút gọn hoặc thẻ HTML.",
                field_label
            ),
            Some(field_label),
        ));
    }
    Ok(())
}

fn tlv(id: &str, val: &str) -> Result<String, ViqrError> {
    if val.is_empty() {
        return Ok(String::new());
    }
    let len = val.len();
    if len > 99 {
        return Err(ViqrError::bad_request_msg(
            "qr.invalid_payload",
            format!(
                "Độ dài trường TLV {} ({}) vượt quá 99 ký tự chuẩn EMVCo.",
                id, len
            ),
            None,
        ));
    }
    Ok(format!("{}{:02}{}", id, len, val))
}

pub struct BuildFieldNames<'a> {
    pub bank: &'a str,
    pub account_no: &'a str,
    pub amount: &'a str,
    pub description: &'a str,
    pub bill_number: &'a str,
    pub reference_label: &'a str,
    pub service_type: &'a str,
    pub max_info_len: &'a str,
}

pub struct BuildViqrInput<'a> {
    pub bank_bin: &'a str,
    pub account_no: Option<&'a ParamValue>,
    pub amount: Option<&'a ParamValue>,
    pub description: Option<&'a ParamValue>,
    pub bill_number: Option<&'a ParamValue>,
    pub reference_label: Option<&'a ParamValue>,
    pub service_type: Option<&'a ParamValue>,
    pub max_purpose_length: usize,
    pub field_names: BuildFieldNames<'a>,
}

#[derive(Debug, Clone)]
pub struct BuiltViqr {
    pub qr_string: String,
    pub crc: String,
    pub is_dynamic: bool,
    pub service_code: &'static str,
    pub clean_account_no: String,
    pub clean_amount: String,
    pub clean_description: String,
    pub clean_bill_number: String,
    pub clean_reference_label: String,
}

pub fn build_viqr_payload(input: BuildViqrInput<'_>) -> Result<BuiltViqr, ViqrError> {
    let f = &input.field_names;
    let clean_bin = input.bank_bin.trim();
    if clean_bin.len() != 6 || !clean_bin.bytes().all(|b| b.is_ascii_digit()) {
        return Err(ViqrError::bad_request("qr.invalid_bin", Some(f.bank)));
    }

    let resolved_service = match input.service_type {
        None | Some(ParamValue::Null) => "QRIBFTTA",
        Some(ParamValue::Str(s)) => match s.trim().to_ascii_uppercase().as_str() {
            "ACCOUNT" | "QRIBFTTA" => "QRIBFTTA",
            "CARD" | "QRIBFTTC" => "QRIBFTTC",
            _ => return Err(ViqrError::bad_request("qr.invalid_service", Some(f.service_type))),
        },
        Some(_) => {
            return Err(ViqrError::bad_request(
                "qr.invalid_service",
                Some(f.service_type),
            ))
        }
    };

    let clean_acc = match input.account_no {
        None | Some(ParamValue::Null) => {
            return Err(ViqrError::bad_request_msg(
                "qr.missing_param",
                format!("Thiếu tham số bắt buộc: '{}'.", f.account_no),
                Some(f.account_no),
            ))
        }
        Some(ParamValue::Str(s)) if s.trim().is_empty() => {
            return Err(ViqrError::bad_request_msg(
                "qr.missing_param",
                format!("Thiếu tham số bắt buộc: '{}'.", f.account_no),
                Some(f.account_no),
            ))
        }
        Some(ParamValue::Str(s)) => s.trim().to_string(),
        Some(_) => {
            return Err(ViqrError::bad_request_msg(
                "qr.invalid_account",
                format!(
                    "Tham số '{}' bắt buộc phải truyền dưới dạng chuỗi ký tự (string) để bảo toàn số 0 ở đầu và độ chính xác của số thẻ.",
                    f.account_no
                ),
                Some(f.account_no),
            ))
        }
    };

    if clean_acc.bytes().all(|b| b == b'0') {
        return Err(ViqrError::bad_request_msg(
            "qr.invalid_account",
            "Số tài khoản hoặc số thẻ không hợp lệ (không được chỉ gồm toàn chữ số 0).",
            Some(f.account_no),
        ));
    }

    if resolved_service == "QRIBFTTC" {
        if !(15..=19).contains(&clean_acc.len()) || !clean_acc.bytes().all(|b| b.is_ascii_digit()) {
            return Err(ViqrError::bad_request_msg(
                "qr.invalid_account",
                "Số thẻ NAPAS (service='card') phải chỉ gồm chữ số và dài từ 15 đến 19 ký tự.",
                Some(f.account_no),
            ));
        }
    } else if !(3..=25).contains(&clean_acc.len())
        || !clean_acc.bytes().all(|b| b.is_ascii_alphanumeric())
    {
        return Err(ViqrError::bad_request_msg(
            "qr.invalid_account",
            "Số tài khoản phải gồm từ 3 đến 25 ký tự chữ hoặc số viết liền (không chứa khoảng trắng hay ký tự đặc biệt).",
            Some(f.account_no),
        ));
    }

    let mut clean_amount = String::new();
    if let Some(amt_val) = input.amount {
        if !matches!(amt_val, ParamValue::Null) {
            let amt_raw = match amt_val {
                ParamValue::Bool(_) | ParamValue::Float(_) => {
                    return Err(ViqrError::bad_request("qr.invalid_amount", Some(f.amount)))
                }
                ParamValue::Int(n) => {
                    if *n <= 0 {
                        return Err(ViqrError::bad_request("qr.invalid_amount", Some(f.amount)));
                    }
                    n.to_string()
                }
                ParamValue::Str(s) => s.trim().to_string(),
                ParamValue::Null => unreachable!(),
            };
            let bytes = amt_raw.as_bytes();
            if bytes.is_empty()
                || bytes.len() > 13
                || bytes[0] < b'1'
                || bytes[0] > b'9'
                || !bytes[1..].iter().all(|b| b.is_ascii_digit())
            {
                return Err(ViqrError::bad_request("qr.invalid_amount", Some(f.amount)));
            }
            clean_amount = amt_raw;
        }
    }

    if !(1..=95).contains(&input.max_purpose_length) {
        return Err(ViqrError::bad_request_msg(
            "qr.invalid_param",
            "Giới hạn độ dài nội dung (max_info_len) phải là số nguyên từ 1 đến 95.",
            Some(f.max_info_len),
        ));
    }

    let mut inner62 = String::new();
    let mut append_sub62 = |sub_id: &str,
                            raw_val: Option<&ParamValue>,
                            max_len: usize,
                            field_label: &str,
                            err_code: &'static str|
     -> Result<String, ViqrError> {
        let Some(val) = raw_val else {
            return Ok(String::new());
        };
        if matches!(val, ParamValue::Null) {
            return Ok(String::new());
        }
        let ParamValue::Str(raw_str) = val else {
            return Err(ViqrError::bad_request_msg(
                err_code,
                format!("Tham số '{}' phải là chuỗi ký tự (string).", field_label),
                Some(field_label),
            ));
        };
        let trimmed = raw_str.trim();
        if trimmed.is_empty() {
            return Ok(String::new());
        }
        if trimmed.encode_utf16().count() > 300 {
            return Err(ViqrError::bad_request_msg(
                err_code,
                format!("Trường '{}' vượt quá độ dài cho phép.", field_label),
                Some(field_label),
            ));
        }

        assert_safe_payment_text(trimmed, field_label, err_code)?;
        let clean = normalize_viet_text(trimmed);
        if clean.is_empty() {
            return Err(ViqrError::bad_request_msg(
                err_code,
                format!(
                    "Trường '{}' không chứa ký tự hợp lệ sau khi chuẩn hóa chuẩn EMVCo.",
                    field_label
                ),
                Some(field_label),
            ));
        }
        assert_safe_payment_text(&clean, field_label, err_code)?;

        if clean.len() > max_len {
            let hint = if sub_id == "08" && max_len < 95 {
                " (có thể mở rộng qua 'max_info_len' tối đa 95)"
            } else {
                ""
            };
            return Err(ViqrError::bad_request_msg(
                err_code,
                format!(
                    "Trường '{}' ({} ký tự) vượt quá giới hạn tối đa {} ký tự{}.",
                    field_label,
                    clean.len(),
                    max_len,
                    hint
                ),
                Some(field_label),
            ));
        }

        let remaining = 99isize - (inner62.len() as isize) - 4;
        if (clean.len() as isize) > remaining {
            return Err(ViqrError::bad_request_msg(
                err_code,
                format!(
                    "Tổng độ dài dữ liệu bổ sung Tag 62 (bill_no + ref + info) vượt quá giới hạn 99 ký tự chuẩn EMVCo (còn trống tối đa {} ký tự cho '{}').",
                    remaining.max(0),
                    field_label
                ),
                Some(field_label),
            ));
        }

        inner62.push_str(&tlv(sub_id, &clean)?);
        Ok(clean)
    };

    let clean_bill = append_sub62("01", input.bill_number, 25, f.bill_number, "qr.invalid_param")?;
    let clean_ref = append_sub62(
        "05",
        input.reference_label,
        25,
        f.reference_label,
        "qr.invalid_param",
    )?;
    let clean_desc = append_sub62(
        "08",
        input.description,
        input.max_purpose_length,
        f.description,
        "qr.invalid_description",
    )?;

    let is_dynamic =
        !clean_amount.is_empty() || !clean_bill.is_empty() || !clean_ref.is_empty();
    let ben_org = format!("{}{}", tlv("00", clean_bin)?, tlv("01", &clean_acc)?);
    let tag38_inner = format!(
        "0010A000000727{}0208{}",
        tlv("01", &ben_org)?,
        resolved_service
    );
    let tag38 = tlv("38", &tag38_inner)?;
    let tag62 = if inner62.is_empty() {
        String::new()
    } else {
        tlv("62", &inner62)?
    };
    let tag54 = if clean_amount.is_empty() {
        String::new()
    } else {
        tlv("54", &clean_amount)?
    };

    let body_without_crc = format!(
        "000201{}{}{}5303704{}5802VN{}6304",
        if is_dynamic { "010212" } else { "010211" },
        "",
        tag38,
        tag54,
        tag62
    );
    let crc_hex = format_crc_hex(calc_crc16(&body_without_crc));
    let qr_string = format!("{}{}", body_without_crc, crc_hex);

    Ok(BuiltViqr {
        qr_string,
        crc: crc_hex,
        is_dynamic,
        service_code: resolved_service,
        clean_account_no: clean_acc,
        clean_amount,
        clean_description: clean_desc,
        clean_bill_number: clean_bill,
        clean_reference_label: clean_ref,
    })
}

fn try_parse_tlv_bytes(bytes: &[u8]) -> Option<HashMap<String, String>> {
    let mut map = HashMap::new();
    let mut idx = 0usize;
    while idx < bytes.len() {
        if bytes.len() - idx < 4 {
            return None;
        }
        let t0 = bytes[idx];
        let t1 = bytes[idx + 1];
        let l0 = bytes[idx + 2];
        let l1 = bytes[idx + 3];
        if !t0.is_ascii_digit()
            || !t1.is_ascii_digit()
            || !l0.is_ascii_digit()
            || !l1.is_ascii_digit()
        {
            return None;
        }
        let len = ((l0 - b'0') as usize) * 10 + ((l1 - b'0') as usize);
        if idx + 4 + len > bytes.len() {
            return None;
        }
        let tag = String::from_utf8_lossy(&bytes[idx..idx + 2]).into_owned();
        let val = String::from_utf8_lossy(&bytes[idx + 4..idx + 4 + len]).into_owned();
        map.insert(tag, val);
        idx += 4 + len;
    }
    Some(map)
}

#[derive(Serialize)]
pub struct ParsedViqr {
    pub valid: bool,
    #[serde(rename = "isValidCrc")]
    pub is_valid_crc: bool,
    #[serde(rename = "qrType")]
    pub qr_type: &'static str,
    #[serde(rename = "serviceCode")]
    pub service_code: &'static str,
    #[serde(rename = "serviceType")]
    pub service_type: &'static str,
    #[serde(rename = "bankBin")]
    pub bank_bin: String,
    #[serde(rename = "bankCode")]
    pub bank_code: Option<&'static str>,
    #[serde(rename = "bankShortName")]
    pub bank_short_name: Option<&'static str>,
    #[serde(rename = "bankName")]
    pub bank_name: Option<&'static str>,
    #[serde(rename = "transferSupported")]
    pub transfer_supported: Option<bool>,
    #[serde(rename = "accountNo")]
    pub account_no: String,
    pub amount: Option<serde_json::Number>,
    pub currency: Option<String>,
    #[serde(rename = "countryCode")]
    pub country_code: Option<String>,
    #[serde(rename = "merchantName")]
    pub merchant_name: Option<String>,
    #[serde(rename = "merchantCity")]
    pub merchant_city: Option<String>,
    #[serde(rename = "billNumber")]
    pub bill_number: Option<String>,
    #[serde(rename = "referenceLabel")]
    pub reference_label: Option<String>,
    pub description: Option<String>,
    pub crc: Option<String>,
}

fn parse_pos_amount(s: &str) -> Option<serde_json::Number> {
    let trimmed = s.trim();
    if trimmed.is_empty() {
        return None;
    }
    let mut parts = trimmed.split('.');
    let int_part = parts.next()?;
    if int_part.is_empty() || !int_part.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    if let Some(frac) = parts.next() {
        if frac.is_empty() || !frac.bytes().all(|b| b.is_ascii_digit()) || parts.next().is_some() {
            return None;
        }
        let val: f64 = trimmed.parse().ok()?;
        if val.fract() == 0.0 && val >= 0.0 && val <= (u64::MAX as f64) {
            return Some(serde_json::Number::from(val as u64));
        }
        serde_json::Number::from_f64(val)
    } else {
        let val: u64 = int_part.parse().ok()?;
        Some(serde_json::Number::from(val))
    }
}

pub fn parse_viqr_payload(
    qr_string: &str,
    strict_crc: bool,
    max_payload_len: usize,
) -> Result<ParsedViqr, ViqrError> {
    if qr_string.trim().is_empty() || qr_string.encode_utf16().count() > max_payload_len {
        return Err(ViqrError::bad_request("qr.invalid_payload", None));
    }

    let is_valid_crc = verify_viqr_crc(qr_string);
    if strict_crc && !is_valid_crc {
        return Err(ViqrError::bad_request("qr.invalid_crc", None));
    }

    let root = try_parse_tlv_bytes(qr_string.as_bytes())
        .ok_or_else(|| ViqrError::bad_request("qr.invalid_payload", None))?;
    let Some(raw38) = root.get("38") else {
        return Err(ViqrError::bad_request("qr.not_viqr", None));
    };

    let tag38 = try_parse_tlv_bytes(raw38.as_bytes())
        .ok_or_else(|| ViqrError::bad_request("qr.invalid_payload", None))?;
    let aid = tag38
        .get("00")
        .map(|s| s.to_ascii_uppercase())
        .unwrap_or_default();
    let Some(raw_ben) = tag38.get("01") else {
        return Err(ViqrError::bad_request("qr.not_viqr", None));
    };
    if aid != "A000000727" {
        return Err(ViqrError::bad_request("qr.not_viqr", None));
    }

    let ben_org = try_parse_tlv_bytes(raw_ben.as_bytes())
        .ok_or_else(|| ViqrError::bad_request("qr.invalid_payload", None))?;
    let bank_bin = ben_org
        .get("00")
        .map(|s| s.trim().to_string())
        .unwrap_or_default();
    if bank_bin.is_empty() {
        return Err(ViqrError::bad_request("qr.not_viqr", None));
    }

    let account_no = ben_org
        .get("01")
        .map(|s| s.trim().to_string())
        .unwrap_or_default();
    let raw_svc = tag38
        .get("02")
        .map(|s| s.to_ascii_uppercase())
        .unwrap_or_else(|| "QRIBFTTA".to_string());
    let is_card = raw_svc == "QRIBFTTC";
    let bank_info = find_bank(&bank_bin);

    let mut bill_number = None;
    let mut reference_label = None;
    let mut description = None;
    if let Some(raw62) = root.get("62") {
        if let Some(add) = try_parse_tlv_bytes(raw62.as_bytes()) {
            bill_number = add.get("01").map(|s| s.trim().to_string());
            reference_label = add.get("05").map(|s| s.trim().to_string());
            description = add.get("08").map(|s| s.trim().to_string());
        }
    }

    let qr_type = if root.get("01").map(|s| s.trim()) == Some("12") {
        "DYNAMIC"
    } else {
        "STATIC"
    };

    Ok(ParsedViqr {
        valid: is_valid_crc,
        is_valid_crc,
        qr_type,
        service_code: if is_card { "QRIBFTTC" } else { "QRIBFTTA" },
        service_type: if is_card { "CARD" } else { "ACCOUNT" },
        bank_bin,
        bank_code: bank_info.map(|b| b.code),
        bank_short_name: bank_info.map(|b| b.short_name),
        bank_name: bank_info.map(|b| b.name),
        transfer_supported: bank_info.map(|b| b.transfer_supported),
        account_no,
        amount: root.get("54").and_then(|s| parse_pos_amount(s)),
        currency: root.get("53").map(|s| s.trim().to_string()),
        country_code: root.get("58").map(|s| s.trim().to_string()),
        merchant_name: root.get("59").map(|s| s.trim().to_string()),
        merchant_city: root.get("60").map(|s| s.trim().to_string()),
        bill_number,
        reference_label,
        description,
        crc: root.get("63").map(|s| s.trim().to_string()),
    })
}
