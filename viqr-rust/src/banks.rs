use std::collections::HashMap;
use std::sync::LazyLock;

pub use crate::banks_data::{BANK_ALIASES, BANK_LIST, BankInfo};
use crate::emvco::normalize_viet_text;
use crate::error::ViqrError;
use crate::schema::ParamValue;

struct BankDirectory {
    lookup: HashMap<String, &'static BankInfo>,
    search_index: HashMap<&'static str, String>,
    transfer_count: usize,
}

static DIRECTORY: LazyLock<BankDirectory> = LazyLock::new(|| {
    let mut lookup: HashMap<String, &'static BankInfo> = HashMap::with_capacity(512);
    let mut alias_by_bin: HashMap<&'static str, Vec<&'static str>> = HashMap::new();

    for bank in &BANK_LIST {
        lookup.insert(bank.bin.to_string(), bank);
        let code_up = bank.code.to_uppercase();
        let code_compact: String = code_up.chars().filter(|c| !c.is_whitespace()).collect();
        let short_up = bank.short_name.to_uppercase();
        let short_compact: String = short_up.chars().filter(|c| !c.is_whitespace()).collect();
        lookup.insert(code_up, bank);
        lookup.insert(code_compact, bank);
        lookup.insert(short_up, bank);
        lookup.insert(short_compact, bank);
    }

    for &(alias, bin) in &BANK_ALIASES {
        if let Some(&target) = lookup.get(bin) {
            lookup.insert(alias.to_string(), target);
            alias_by_bin.entry(bin).or_default().push(alias);
        }
    }

    let mut search_index = HashMap::with_capacity(BANK_LIST.len());
    for bank in &BANK_LIST {
        let code_up = bank.code.to_uppercase();
        let code_compact: String = code_up.chars().filter(|c| !c.is_whitespace()).collect();
        let short_up = bank.short_name.to_uppercase();
        let short_compact: String = short_up.chars().filter(|c| !c.is_whitespace()).collect();
        let name_norm = normalize_viet_text(bank.name).to_uppercase();

        let mut parts = vec![
            bank.bin.to_string(),
            code_up,
            code_compact,
            short_up,
            short_compact,
            name_norm,
        ];
        if let Some(aliases) = alias_by_bin.get(bank.bin) {
            for &a in aliases {
                parts.push(a.to_string());
            }
        }
        search_index.insert(bank.bin, parts.join(" | "));
    }

    let transfer_count = BANK_LIST.iter().filter(|b| b.transfer_supported).count();

    BankDirectory {
        lookup,
        search_index,
        transfer_count,
    }
});

pub fn transfer_bank_count() -> usize {
    DIRECTORY.transfer_count
}

pub fn bank_search_text(bin: &str) -> &str {
    DIRECTORY
        .search_index
        .get(bin)
        .map(|s| s.as_str())
        .unwrap_or("")
}

pub fn find_bank(bin_or_code: &str) -> Option<&'static BankInfo> {
    let trimmed = bin_or_code.trim();
    if trimmed.is_empty() {
        return None;
    }
    let key = trimmed.to_uppercase();
    if let Some(&b) = DIRECTORY.lookup.get(&key) {
        return Some(b);
    }
    let compact: String = key.chars().filter(|c| !c.is_whitespace()).collect();
    DIRECTORY.lookup.get(&compact).copied()
}

pub fn resolve_bank_strict(
    input: &ParamValue,
    field_name: &str,
) -> Result<&'static BankInfo, ViqrError> {
    if matches!(input, ParamValue::Bool(_)) {
        return Err(ViqrError::bad_request_msg(
            "qr.invalid_param",
            format!("Tham số '{}' không chấp nhận kiểu boolean.", field_name),
            Some(field_name),
        ));
    }

    let raw_str = match input {
        ParamValue::Null => String::new(),
        ParamValue::Str(s) => s.trim().to_string(),
        ParamValue::Int(n) => n.to_string(),
        ParamValue::Float(f) => f.to_string(),
        ParamValue::Bool(_) => unreachable!(),
    };

    if raw_str.is_empty() {
        return Err(ViqrError::bad_request_msg(
            "qr.missing_param",
            "Thiếu tham số bắt buộc: 'bank' (hoặc 'bank_bin').",
            Some(field_name),
        ));
    }

    if raw_str.bytes().all(|b| b.is_ascii_digit()) {
        if raw_str.len() != 6 {
            return Err(ViqrError::bad_request_msg(
                "qr.invalid_bin",
                format!("Mã BIN '{}' sai định dạng (bắt buộc đúng 6 chữ số).", raw_str),
                Some(field_name),
            ));
        }
        if let Some(&by_bin) = DIRECTORY.lookup.get(&raw_str) {
            return Ok(by_bin);
        }
        return Err(ViqrError::bad_request_msg(
            "qr.bank_not_found",
            format!(
                "Không tìm thấy ngân hàng nào trong danh mục NAPAS ứng với mã BIN '{}'.",
                raw_str
            ),
            Some(field_name),
        ));
    }

    find_bank(&raw_str).ok_or_else(|| {
        ViqrError::bad_request_msg(
            "qr.bank_not_found",
            format!(
                "Không tìm thấy ngân hàng '{}' trong danh mục 76 ngân hàng NAPAS (tra cứu tại /banks).",
                raw_str
            ),
            Some(field_name),
        )
    })
}
