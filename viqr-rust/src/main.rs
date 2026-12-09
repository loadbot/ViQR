mod assets;
mod assets_data;
mod banks;
mod banks_data;
mod cache;
mod docs;
mod emvco;
mod error;
mod qr_tables;
mod qrcode;
mod ratelimit;
mod schema;
mod signing;

use std::env;
use std::net::SocketAddr;
use std::sync::{Arc, LazyLock};

use axum::Router;
use axum::body::Body;
use axum::extract::{ConnectInfo, State};
use axum::response::Response;
use bytes::Bytes;
use http::{HeaderMap, HeaderValue, Method, Request, StatusCode};
use http_body_util::BodyExt;
use regex::Regex;
use serde::Serialize;

use crate::assets::{get_bank_slot, warmup_core_assets};
use crate::banks::{
    BANK_LIST, BankInfo, bank_search_text, find_bank, transfer_bank_count,
};
use crate::cache::{CachedEntry, MemoryLruCache, Singleflight};
use crate::docs::{VIQR_FAVICON_SVG, render_docs_html, resolve_seo_context};
use crate::emvco::{
    calc_crc16, format_crc_hex, normalize_viet_text, parse_viqr_payload,
};
use crate::error::{ErrorBody, ViqrError, default_error_message};
use crate::qrcode::{
    EscposDetails, InfoDetails, create_qr_matrix, render_qr_escpos, render_qr_png, render_qr_svg,
};
use crate::ratelimit::{
    INVALID_REQUEST_PENALTY, PNG_RENDER_COST, RateDecision, RateLimiter, RejectReason,
    normalize_client_ip,
};
use crate::schema::{
    BANKS_SCHEMA, EMPTY_SCHEMA, GENERATE_SCHEMA, NormalizedGenerate, PARSE_SCHEMA, ParamValue,
    SIGN_SCHEMA, decode_path_segment, extract_strict_slots, has_malicious_chars,
    parse_boolean_option, parse_query_entries, parse_strict_json_entries,
    validate_and_normalize_generate,
};
use crate::signing::{
    build_canonical_signing_payload, constant_time_eq, derive_client_secret, generate_random_kid,
    now_unix_secs, sign_payload,
};

const MAX_URL_LENGTH: usize = 1_024;
const MAX_POST_BODY_BYTES: usize = 16_384;
const MAX_UA_LENGTH: usize = 512;
const IMAGE_CSP: &str = "default-src 'none'; img-src data:; style-src 'unsafe-inline'; sandbox";
const DOCS_CSP: &str = "default-src 'none'; connect-src 'self'; img-src 'self' data: blob:; style-src 'unsafe-inline'; script-src 'unsafe-inline'; frame-ancestors 'none'; base-uri 'none'; form-action 'none'";

static BLOCKED_SCANNER_UA_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)(?:sqlmap|nikto|nuclei|masscan|zgrab|gobuster|dirbuster|ffuf|wfuzz|acunetix|nessus|havij|appscan)")
        .expect("valid scanner UA regex")
});

static JSON_CONTENT_TYPE_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)^application/(?:[a-z0-9.+-]+\+)?json(?:\s*;|$)")
        .expect("valid content-type regex")
});

struct AppConfig {
    max_png_size: u32,
    max_svg_size: u32,
    trust_proxy_headers: bool,
    signing_secret: Option<String>,
    require_signature: bool,
    canonical_origin: Option<String>,
    seo_noindex: bool,
}

struct AppState {
    cfg: AppConfig,
    limiter: RateLimiter,
    cache: MemoryLruCache,
    singleflight: Singleflight,
}

fn apply_base_headers(headers: &mut HeaderMap) {
    headers.insert("Access-Control-Allow-Origin", HeaderValue::from_static("*"));
    headers.insert(
        "Access-Control-Allow-Methods",
        HeaderValue::from_static("GET, HEAD, POST, OPTIONS"),
    );
    headers.insert(
        "Access-Control-Allow-Headers",
        HeaderValue::from_static("Content-Type"),
    );
    headers.insert(
        "Access-Control-Expose-Headers",
        HeaderValue::from_static(
            "ETag, X-RateLimit-Limit, X-RateLimit-Remaining, X-RateLimit-Reset, Retry-After",
        ),
    );
    headers.insert(
        "Cross-Origin-Resource-Policy",
        HeaderValue::from_static("cross-origin"),
    );
    headers.insert(
        "X-Content-Type-Options",
        HeaderValue::from_static("nosniff"),
    );
    headers.insert(
        "Referrer-Policy",
        HeaderValue::from_static("strict-origin-when-cross-origin"),
    );
}

fn apply_rate_headers(headers: &mut HeaderMap, rl: Option<&RateDecision>) {
    if let Some(d) = rl {
        if let Ok(v) = HeaderValue::from_str(&d.limit.to_string()) {
            headers.insert("X-RateLimit-Limit", v);
        }
        if let Ok(v) = HeaderValue::from_str(&d.remaining.to_string()) {
            headers.insert("X-RateLimit-Remaining", v);
        }
        if let Ok(v) = HeaderValue::from_str(&d.reset_sec.to_string()) {
            headers.insert("X-RateLimit-Reset", v);
        }
    }
}

fn build_json_response<T: Serialize>(
    payload: &T,
    status: StatusCode,
    cache_control: &'static str,
    rl: Option<&RateDecision>,
    retry_after: Option<u64>,
) -> Response {
    let body_bytes = serde_json::to_vec(payload).unwrap_or_else(|_| {
        b"{\"code\":\"qr.system_error\",\"desc\":\"L\xE1\xBB\x97i x\xE1\xBB\xAD l\xC3\xBD h\xE1\xBB\x87 th\xE1\xBB\x91ng.\"}".to_vec()
    });
    let mut res = Response::new(Body::from(body_bytes));
    *res.status_mut() = status;
    let h = res.headers_mut();
    apply_base_headers(h);
    h.insert(
        "Content-Type",
        HeaderValue::from_static("application/json;charset=UTF-8"),
    );
    h.insert("Cache-Control", HeaderValue::from_static(cache_control));
    apply_rate_headers(h, rl);
    if let Some(ra) = retry_after {
        if let Ok(v) = HeaderValue::from_str(&ra.to_string()) {
            h.insert("Retry-After", v);
        }
    }
    res
}

fn finalize_method_response(mut res: Response, is_head: bool) -> Response {
    if is_head {
        *res.body_mut() = Body::empty();
    }
    res
}

fn response_from_cached(entry: &CachedEntry, rl: Option<&RateDecision>, is_head: bool) -> Response {
    let body = if is_head {
        Body::empty()
    } else {
        Body::from(entry.body.clone())
    };
    let mut res = Response::new(body);
    *res.status_mut() = StatusCode::OK;
    let h = res.headers_mut();
    apply_base_headers(h);
    h.insert("Content-Type", HeaderValue::from_static(entry.content_type));
    h.insert(
        "Cache-Control",
        HeaderValue::from_static(entry.cache_control),
    );
    if let Some(ref disp) = entry.disposition {
        if let Ok(v) = HeaderValue::from_str(disp) {
            h.insert("Content-Disposition", v);
        }
    }
    if let Some(ref etag) = entry.etag {
        if let Ok(v) = HeaderValue::from_str(etag) {
            h.insert("ETag", v);
        }
    }
    if let Some(csp) = entry.csp {
        h.insert("Content-Security-Policy", HeaderValue::from_static(csp));
    }
    if entry.x_frame_deny {
        h.insert("X-Frame-Options", HeaderValue::from_static("DENY"));
    }
    apply_rate_headers(h, rl);
    res
}

fn matches_if_none_match(header_val: Option<&HeaderValue>, etag: &str) -> bool {
    let Some(hv) = header_val else {
        return false;
    };
    let Ok(raw) = hv.to_str() else {
        return false;
    };
    if raw.trim() == "*" {
        return true;
    }
    for part in raw.split(',') {
        let mut cand = part.trim();
        if cand.len() >= 2 && (cand.starts_with("W/") || cand.starts_with("w/")) {
            cand = &cand[2..];
        }
        if cand == etag {
            return true;
        }
    }
    false
}

fn extract_client_ip(
    headers: &HeaderMap,
    peer_addr: Option<SocketAddr>,
    trust_proxy: bool,
) -> String {
    if trust_proxy {
        if let Some(cf_ip) = headers.get("cf-connecting-ip").and_then(|v| v.to_str().ok()) {
            if !cf_ip.trim().is_empty() {
                return normalize_client_ip(Some(cf_ip));
            }
        }
        if let Some(real_ip) = headers.get("x-real-ip").and_then(|v| v.to_str().ok()) {
            if !real_ip.trim().is_empty() {
                return normalize_client_ip(Some(real_ip));
            }
        }
        if let Some(xff) = headers.get("x-forwarded-for").and_then(|v| v.to_str().ok()) {
            if let Some(first) = xff.split(',').next() {
                if !first.trim().is_empty() {
                    return normalize_client_ip(Some(first));
                }
            }
        }
    }
    match peer_addr {
        Some(addr) => normalize_client_ip(Some(&addr.ip().to_string())),
        None => "unknown".to_string(),
    }
}

fn resolve_public_origin(headers: &HeaderMap) -> String {
    let proto = headers
        .get("x-forwarded-proto")
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.split(',').next())
        .map(|s| s.trim())
        .filter(|&s| s == "https" || s == "http")
        .unwrap_or("http");

    let host = headers
        .get("host")
        .and_then(|v| v.to_str().ok())
        .map(|s| s.trim())
        .filter(|s| {
            !s.is_empty()
                && s.len() <= 128
                && s.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b':' | b'[' | b']'))
        })
        .unwrap_or("localhost:8080");

    format!("{}://{}", proto, host)
}

fn format_vnd_dot(amount_str: &str) -> String {
    let bytes = amount_str.as_bytes();
    let len = bytes.len();
    let mut out = String::with_capacity(len + len / 3);
    for (i, &b) in bytes.iter().enumerate() {
        if i > 0 && (len - i) % 3 == 0 {
            out.push('.');
        }
        out.push(b as char);
    }
    out
}

fn to_radix36(mut n: usize) -> String {
    const DIGITS: &[u8; 36] = b"0123456789abcdefghijklmnopqrstuvwxyz";
    if n == 0 {
        return "0".to_string();
    }
    let mut buf = Vec::with_capacity(8);
    while n > 0 {
        buf.push(DIGITS[n % 36] as char);
        n /= 36;
    }
    buf.iter().rev().collect()
}

fn build_canonical_cache_key(norm: &NormalizedGenerate) -> String {
    let mut key = format!(
        "v7|b={}|a={}|s={}|m={}|d={}|bl={}|rf={}|fmt={}",
        norm.bank_info.bin,
        norm.qr_result.clean_account_no,
        norm.qr_result.service_code,
        norm.qr_result.clean_amount,
        norm.qr_result.clean_description,
        norm.qr_result.clean_bill_number,
        norm.qr_result.clean_reference_label,
        norm.format
    );
    if norm.format == "json" {
        key.push_str("|tp=");
        key.push_str(norm.img_type);
        if norm.img_type == "escpos" {
            key.push_str(&format!("|pp={}|ct={}", norm.paper, u8::from(norm.cut)));
        }
        key.push_str("|an=");
        key.push_str(&norm.formatted_account_name);
        key.push_str("|st=");
        key.push_str(&norm.formatted_store);
    } else if norm.img_type == "escpos" {
        key.push_str(&format!(
            "|tp=escpos|pp={}|ct={}|ecl={}|an={}|st={}",
            norm.paper,
            u8::from(norm.cut),
            norm.ecl,
            norm.formatted_account_name,
            norm.formatted_store
        ));
    } else {
        key.push_str(&format!(
            "|tp={}|sz={}|ecl={}|ft={}|si={}",
            norm.img_type,
            norm.target_size,
            norm.ecl,
            u8::from(norm.show_footer),
            u8::from(norm.show_info)
        ));
        if norm.show_info {
            key.push_str("|an=");
            key.push_str(&norm.formatted_account_name);
            key.push_str("|st=");
            key.push_str(&norm.formatted_store);
        }
    }
    key
}

async fn read_strict_json_body(
    headers: &HeaderMap,
    mut body: Body,
) -> Result<Vec<(String, ParamValue)>, ViqrError> {
    let ct = headers
        .get("content-type")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .trim();
    if !JSON_CONTENT_TYPE_RE.is_match(ct) {
        return Err(ViqrError::new(
            "qr.unsupported_media_type",
            None,
            StatusCode::UNSUPPORTED_MEDIA_TYPE,
            None,
        ));
    }

    if let Some(cl_val) = headers.get("content-length") {
        let cl_str = cl_val.to_str().map_err(|_| {
            ViqrError::bad_request_msg(
                "qr.invalid_param",
                "Header Content-Length không hợp lệ.",
                None,
            )
        })?;
        let cl: i64 = cl_str.trim().parse().map_err(|_| {
            ViqrError::bad_request_msg(
                "qr.invalid_param",
                "Header Content-Length không hợp lệ.",
                None,
            )
        })?;
        if cl < 0 {
            return Err(ViqrError::bad_request_msg(
                "qr.invalid_param",
                "Header Content-Length không hợp lệ.",
                None,
            ));
        }
        if (cl as usize) > MAX_POST_BODY_BYTES {
            return Err(ViqrError::new(
                "qr.payload_too_large",
                Some("Body JSON vượt quá giới hạn tối đa 16 KB.".to_string()),
                StatusCode::PAYLOAD_TOO_LARGE,
                None,
            ));
        }
    }

    let mut merged = Vec::with_capacity(512);
    while let Some(frame_res) = body.frame().await {
        let frame = frame_res.map_err(|_| ViqrError::bad_request("qr.invalid_json", None))?;
        if let Ok(chunk) = frame.into_data() {
            if merged.len().saturating_add(chunk.len()) > MAX_POST_BODY_BYTES {
                // Immediately drop `body` stream to abort reading further chunks!
                return Err(ViqrError::new(
                    "qr.payload_too_large",
                    Some("Body JSON vượt quá giới hạn tối đa 16 KB.".to_string()),
                    StatusCode::PAYLOAD_TOO_LARGE,
                    None,
                ));
            }
            merged.extend_from_slice(&chunk);
        }
    }

    if merged.is_empty() {
        return Err(ViqrError::bad_request_msg(
            "qr.invalid_json",
            "Body JSON không được để trống.",
            None,
        ));
    }

    parse_strict_json_entries(&merged)
}

#[derive(Serialize)]
struct HealthResponse {
    code: &'static str,
    status: &'static str,
    banks: usize,
    transfer_banks: usize,
}

#[derive(Serialize)]
struct SingleBankResponse {
    code: &'static str,
    data: &'static BankInfo,
}

#[derive(Serialize)]
struct BankListResponse {
    code: &'static str,
    desc: String,
    total: usize,
    data: Vec<&'static BankInfo>,
}

#[derive(Serialize)]
struct ParseSuccessResponse<T: Serialize> {
    code: &'static str,
    data: T,
}

#[derive(Serialize)]
struct GenerateDataPayload<'a> {
    qr_string: &'a str,
    bank_bin: &'a str,
    bank_code: &'a str,
    bank_name: &'a str,
    transfer_supported: bool,
    account_no: &'a str,
    account_name: &'a str,
    amount: Option<u64>,
    info: &'a str,
    qr_type: &'static str,
    service_code: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    store: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    bill_no: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[serde(rename = "ref")]
    reference: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    escpos_base64: Option<String>,
}

#[derive(Serialize)]
struct KeysDataPayload {
    kid: String,
    secret: String,
    algorithm: &'static str,
}

#[derive(Serialize)]
struct SignDataPayload {
    signed_url: String,
    query: String,
    sig: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    kid: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    exp: Option<u64>,
}

fn b64_standard_encode(data: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity((data.len() + 2) / 3 * 4);
    for chunk in data.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = if chunk.len() > 1 { chunk[1] as u32 } else { 0 };
        let b2 = if chunk.len() > 2 { chunk[2] as u32 } else { 0 };
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((n >> 18) & 63) as usize] as char);
        out.push(TABLE[((n >> 12) & 63) as usize] as char);
        if chunk.len() > 1 {
            out.push(TABLE[((n >> 6) & 63) as usize] as char);
        } else {
            out.push('=');
        }
        if chunk.len() > 2 {
            out.push(TABLE[(n & 63) as usize] as char);
        } else {
            out.push('=');
        }
    }
    out
}

fn url_encode_component(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for &b in s.as_bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else {
            let _ = std::fmt::Write::write_fmt(&mut out, format_args!("%{:02X}", b));
        }
    }
    out
}

fn verify_request_signature(
    norm: &NormalizedGenerate,
    cfg: &AppConfig,
) -> Result<bool, ViqrError> {
    let Some(ref provided_sig) = norm.sig else {
        if cfg.require_signature {
            if cfg.signing_secret.is_none() {
                return Err(ViqrError::bad_request("qr.signing_not_configured", None));
            }
            return Err(ViqrError::new(
                "qr.invalid_signature",
                Some("Thiếu chữ ký bảo mật (sig) theo cấu hình máy chủ.".to_string()),
                StatusCode::FORBIDDEN,
                Some("sig"),
            ));
        }
        return Ok(false);
    };

    let Some(ref master) = cfg.signing_secret else {
        return Err(ViqrError::bad_request(
            "qr.signing_not_configured",
            Some("sig"),
        ));
    };

    if let Some(exp_ts) = norm.exp {
        if exp_ts < now_unix_secs() {
            return Err(ViqrError::new(
                "qr.signature_expired",
                None,
                StatusCode::FORBIDDEN,
                Some("exp"),
            ));
        }
    }

    let derived;
    let effective_secret: &str = if let Some(ref kid) = norm.kid {
        derived = derive_client_secret(master, kid);
        &derived
    } else {
        master.as_str()
    };

    let canonical = build_canonical_signing_payload(
        norm.bank_info.bin,
        &norm.qr_result.clean_account_no,
        norm.qr_result.service_code,
        &norm.qr_result.clean_amount,
        &norm.qr_result.clean_description,
        &norm.qr_result.clean_bill_number,
        &norm.qr_result.clean_reference_label,
        &norm.formatted_account_name,
        &norm.formatted_store,
        norm.exp,
    );
    let expected_sig = sign_payload(effective_secret, &canonical);
    if !constant_time_eq(expected_sig.as_bytes(), provided_sig.as_bytes()) {
        return Err(ViqrError::new(
            "qr.invalid_signature",
            None,
            StatusCode::FORBIDDEN,
            Some("sig"),
        ));
    }
    Ok(true)
}

fn render_escpos_for_norm(norm: &NormalizedGenerate, matrix: &crate::qrcode::QrMatrix) -> Vec<u8> {
    let bank_short = normalize_viet_text(norm.bank_info.short_name);
    let acc_label = if norm.qr_result.service_code == "QRIBFTTC" {
        "So the: "
    } else {
        "So TK: "
    };
    let amount_text = if norm.qr_result.clean_amount.is_empty() {
        String::new()
    } else {
        format!("{} VND", format_vnd_dot(&norm.qr_result.clean_amount))
    };
    let store_ascii = normalize_viet_text(&norm.formatted_store);
    render_qr_escpos(
        matrix,
        norm.paper,
        norm.cut,
        &EscposDetails {
            bank_short: &bank_short,
            account_label: acc_label,
            account_no: &norm.qr_result.clean_account_no,
            account_name: &norm.formatted_account_name,
            amount_text: &amount_text,
            description: &norm.qr_result.clean_description,
            store: &store_ascii,
        },
    )
}

async fn process_inner(
    state: &AppState,
    req: Request<Body>,
    client_ip: &str,
    is_head: bool,
    rate_info: &mut Option<RateDecision>,
    charged_tokens: &mut u32,
) -> Result<Response, ViqrError> {
    let (parts, body) = req.into_parts();
    let effective_method = if is_head {
        Method::GET
    } else {
        parts.method.clone()
    };

    let ua = parts
        .headers
        .get("user-agent")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    if ua.len() > MAX_UA_LENGTH || (!ua.is_empty() && BLOCKED_SCANNER_UA_RE.is_match(ua)) {
        return Err(ViqrError::new(
            "qr.forbidden_client",
            None,
            StatusCode::FORBIDDEN,
            None,
        ));
    }

    if effective_method != Method::GET && effective_method != Method::POST {
        return Err(ViqrError::new(
            "qr.method_not_allowed",
            None,
            StatusCode::METHOD_NOT_ALLOWED,
            None,
        ));
    }

    let origin = resolve_public_origin(&parts.headers);
    let path_and_query = parts
        .uri
        .path_and_query()
        .map(|pq| pq.as_str())
        .unwrap_or("/");
    if origin.len().saturating_add(path_and_query.len()) > MAX_URL_LENGTH {
        return Err(ViqrError::new(
            "qr.payload_too_large",
            Some("Độ dài URL vượt quá giới hạn tối đa 1024 ký tự.".to_string()),
            StatusCode::URI_TOO_LONG,
            None,
        ));
    }

    let raw_path = parts.uri.path();
    let pathname = if raw_path.len() > 1 {
        let trimmed = raw_path.trim_end_matches('/');
        if trimmed.is_empty() { "/" } else { trimmed }
    } else {
        "/"
    };
    let raw_query = parts.uri.query().unwrap_or("");
    let has_query = parts.uri.query().is_some() && !raw_query.is_empty();

    // A. System endpoints (/favicon.ico, /robots.txt, /health)
    if pathname == "/favicon.ico" {
        if effective_method != Method::GET {
            return Err(ViqrError::new(
                "qr.method_not_allowed",
                None,
                StatusCode::METHOD_NOT_ALLOWED,
                None,
            ));
        }
        if has_query {
            let q_entries = parse_query_entries(raw_query)?;
            if !q_entries.is_empty() {
                extract_strict_slots(q_entries, &EMPTY_SCHEMA)?;
            }
        }
        let mut res = Response::new(Body::empty());
        *res.status_mut() = StatusCode::NO_CONTENT;
        apply_base_headers(res.headers_mut());
        res.headers_mut().insert(
            "Cache-Control",
            HeaderValue::from_static("public, max-age=604800"),
        );
        return Ok(res);
    }

    if pathname == "/favicon.svg" {
        if effective_method != Method::GET {
            return Err(ViqrError::new(
                "qr.method_not_allowed",
                None,
                StatusCode::METHOD_NOT_ALLOWED,
                None,
            ));
        }
        if has_query {
            let q_entries = parse_query_entries(raw_query)?;
            if !q_entries.is_empty() {
                extract_strict_slots(q_entries, &EMPTY_SCHEMA)?;
            }
        }
        let mut res = Response::new(Body::from(VIQR_FAVICON_SVG));
        *res.status_mut() = StatusCode::OK;
        apply_base_headers(res.headers_mut());
        res.headers_mut().insert(
            "Content-Type",
            HeaderValue::from_static("image/svg+xml;charset=UTF-8"),
        );
        res.headers_mut().insert(
            "Content-Security-Policy",
            HeaderValue::from_static(IMAGE_CSP),
        );
        res.headers_mut().insert(
            "Cache-Control",
            HeaderValue::from_static("public, max-age=604800"),
        );
        return Ok(finalize_method_response(res, is_head));
    }

    if pathname == "/robots.txt" {
        if effective_method != Method::GET {
            return Err(ViqrError::new(
                "qr.method_not_allowed",
                None,
                StatusCode::METHOD_NOT_ALLOWED,
                None,
            ));
        }
        if has_query {
            let q_entries = parse_query_entries(raw_query)?;
            if !q_entries.is_empty() {
                extract_strict_slots(q_entries, &EMPTY_SCHEMA)?;
            }
        }
        let (_, canonical_origin, _) = resolve_seo_context(
            &origin,
            state.cfg.canonical_origin.as_deref(),
            state.cfg.seo_noindex,
        );
        let body = format!(
            "User-agent: *\nAllow: /\nSitemap: {}/sitemap.xml\n",
            canonical_origin
        );
        let mut res = Response::new(Body::from(body));
        *res.status_mut() = StatusCode::OK;
        apply_base_headers(res.headers_mut());
        res.headers_mut().insert(
            "Content-Type",
            HeaderValue::from_static("text/plain;charset=UTF-8"),
        );
        res.headers_mut().insert(
            "Cache-Control",
            HeaderValue::from_static("public, max-age=86400"),
        );
        return Ok(finalize_method_response(res, is_head));
    }

    if pathname == "/sitemap.xml" {
        if effective_method != Method::GET {
            return Err(ViqrError::new(
                "qr.method_not_allowed",
                None,
                StatusCode::METHOD_NOT_ALLOWED,
                None,
            ));
        }
        if has_query {
            let q_entries = parse_query_entries(raw_query)?;
            if !q_entries.is_empty() {
                extract_strict_slots(q_entries, &EMPTY_SCHEMA)?;
            }
        }
        let (_, canonical_origin, _) = resolve_seo_context(
            &origin,
            state.cfg.canonical_origin.as_deref(),
            state.cfg.seo_noindex,
        );
        let xml = format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<urlset xmlns=\"http://www.sitemaps.org/schemas/sitemap/0.9\">\n  <url>\n    <loc>{}/</loc>\n    <changefreq>weekly</changefreq>\n    <priority>1.0</priority>\n  </url>\n</urlset>\n",
            canonical_origin
        );
        let mut res = Response::new(Body::from(xml));
        *res.status_mut() = StatusCode::OK;
        apply_base_headers(res.headers_mut());
        res.headers_mut().insert(
            "Content-Type",
            HeaderValue::from_static("application/xml;charset=UTF-8"),
        );
        res.headers_mut().insert(
            "Cache-Control",
            HeaderValue::from_static("public, max-age=86400"),
        );
        return Ok(finalize_method_response(res, is_head));
    }

    if pathname == "/health" {
        if effective_method != Method::GET {
            return Err(ViqrError::new(
                "qr.method_not_allowed",
                None,
                StatusCode::METHOD_NOT_ALLOWED,
                None,
            ));
        }
        if has_query {
            let q_entries = parse_query_entries(raw_query)?;
            if !q_entries.is_empty() {
                extract_strict_slots(q_entries, &EMPTY_SCHEMA)?;
            }
        }
        let payload = HealthResponse {
            code: "00",
            status: "ok",
            banks: BANK_LIST.len(),
            transfer_banks: transfer_bank_count(),
        };
        return Ok(finalize_method_response(
            build_json_response(&payload, StatusCode::OK, "no-store", None, None),
            is_head,
        ));
    }

    // B. Bank directory endpoints (/banks & /banks/:binOrCode)
    if pathname == "/banks" || pathname.starts_with("/banks/") {
        if effective_method != Method::GET {
            return Err(ViqrError::new(
                "qr.method_not_allowed",
                Some("Endpoint /banks chỉ hỗ trợ phương thức GET.".to_string()),
                StatusCode::METHOD_NOT_ALLOWED,
                None,
            ));
        }

        if let Some(rest) = pathname.strip_prefix("/banks/") {
            if has_query {
                let q_entries = parse_query_entries(raw_query)?;
                if !q_entries.is_empty() {
                    extract_strict_slots(q_entries, &EMPTY_SCHEMA)?;
                }
            }
            let target_key = decode_path_segment(rest)?;
            if target_key.is_empty() || target_key.contains('/') {
                return Err(ViqrError::new(
                    "qr.route_not_found",
                    None,
                    StatusCode::NOT_FOUND,
                    None,
                ));
            }
            if has_malicious_chars(&target_key) {
                return Err(ViqrError::bad_request_msg(
                    "qr.invalid_param",
                    "Mã ngân hàng chứa ký tự điều khiển không hợp lệ.",
                    Some("bank"),
                ));
            }
            let bank = find_bank(&target_key).ok_or_else(|| {
                ViqrError::new(
                    "qr.bank_not_found",
                    Some(format!(
                        "Không tìm thấy thông tin ngân hàng cho mã '{}'.",
                        target_key
                    )),
                    StatusCode::NOT_FOUND,
                    Some("bank"),
                )
            })?;
            return Ok(finalize_method_response(
                build_json_response(
                    &SingleBankResponse {
                        code: "00",
                        data: bank,
                    },
                    StatusCode::OK,
                    "public, max-age=86400",
                    None,
                    None,
                ),
                is_head,
            ));
        }

        let q_entries = parse_query_entries(raw_query)?;
        let slots = extract_strict_slots(q_entries, &BANKS_SCHEMA)?;
        let transfer_filter = parse_boolean_option(slots.get("transfer"), None)?;
        let mut raw_q = String::new();
        if let Some(q_slot) = slots.get("q") {
            if !matches!(q_slot.value, ParamValue::Null) {
                let ParamValue::Str(ref s) = q_slot.value else {
                    return Err(ViqrError::bad_request_msg(
                        "qr.invalid_param",
                        "Từ khóa tìm kiếm 'q' phải là chuỗi ký tự.",
                        Some("q"),
                    ));
                };
                raw_q = s.trim().to_string();
            }
        }
        if raw_q.chars().count() > 50 {
            return Err(ViqrError::bad_request_msg(
                "qr.invalid_param",
                "Từ khóa tìm kiếm 'q' tối đa 50 ký tự.",
                Some("q"),
            ));
        }

        let q_norm = if raw_q.is_empty() {
            String::new()
        } else {
            normalize_viet_text(&raw_q).to_ascii_uppercase()
        };
        let q_compact: String = q_norm.chars().filter(|c| !c.is_whitespace()).collect();

        let filtered: Vec<&'static BankInfo> = BANK_LIST
            .iter()
            .filter(|b| {
                if let Some(tf) = transfer_filter {
                    if b.transfer_supported != tf {
                        return false;
                    }
                }
                if raw_q.is_empty() {
                    return true;
                }
                if q_norm.is_empty() {
                    return false;
                }
                let idx_str = bank_search_text(b.bin);
                idx_str.contains(&q_norm)
                    || (!q_compact.is_empty() && idx_str.contains(&q_compact))
            })
            .collect();

        let total = filtered.len();
        return Ok(finalize_method_response(
            build_json_response(
                &BankListResponse {
                    code: "00",
                    desc: format!("Total {} banks", total),
                    total,
                    data: filtered,
                },
                StatusCode::OK,
                "public, max-age=86400",
                None,
                None,
            ),
            is_head,
        ));
    }

    // C. EMVCo Parser endpoint (/parse)
    if pathname == "/parse" {
        let slots = if effective_method == Method::POST {
            if has_query {
                return Err(ViqrError::bad_request_msg(
                    "qr.unknown_param",
                    "Khi gọi POST /parse, vui lòng truyền toàn bộ tham số trong JSON body.",
                    None,
                ));
            }
            let entries = read_strict_json_body(&parts.headers, body).await?;
            extract_strict_slots(entries, &PARSE_SCHEMA)?
        } else {
            let entries = parse_query_entries(raw_query)?;
            extract_strict_slots(entries, &PARSE_SCHEMA)?
        };

        let qr_slot = slots.get("qr");
        let qr_key = qr_slot.map(|s| s.key.as_str()).unwrap_or("qr");
        let Some(qr_entry) = qr_slot else {
            return Err(ViqrError::bad_request_msg(
                "qr.missing_param",
                format!("Thiếu tham số bắt buộc: '{}' (chuỗi mã EMVCo).", qr_key),
                Some(qr_key),
            ));
        };
        let qr_str = match &qr_entry.value {
            ParamValue::Null => {
                return Err(ViqrError::bad_request_msg(
                    "qr.missing_param",
                    format!("Thiếu tham số bắt buộc: '{}' (chuỗi mã EMVCo).", qr_key),
                    Some(qr_key),
                ))
            }
            ParamValue::Str(s) if s.is_empty() => {
                return Err(ViqrError::bad_request_msg(
                    "qr.missing_param",
                    format!("Thiếu tham số bắt buộc: '{}' (chuỗi mã EMVCo).", qr_key),
                    Some(qr_key),
                ))
            }
            ParamValue::Str(s) => s.as_str(),
            _ => return Err(ViqrError::bad_request("qr.invalid_payload", Some(qr_key))),
        };

        let strict_crc = parse_boolean_option(slots.get("strictCrc"), Some(true))?.unwrap_or(true);

        let rl = state.limiter.consume(client_ip, 1, None);
        *rate_info = Some(rl);
        if !rl.allowed {
            return Err(ViqrError::new(
                "qr.rate_limited",
                None,
                StatusCode::TOO_MANY_REQUESTS,
                None,
            ));
        }
        *charged_tokens = 1;

        let parsed = parse_viqr_payload(qr_str, strict_crc, 1024)?;
        return Ok(finalize_method_response(
            build_json_response(
                &ParseSuccessResponse {
                    code: "00",
                    data: parsed,
                },
                StatusCode::OK,
                "no-store",
                rate_info.as_ref(),
                None,
            ),
            is_head,
        ));
    }

    // C2. Self-Service Key Derivation (/keys) & URL Signing (/sign)
    if pathname == "/keys" {
        if effective_method != Method::POST {
            return Err(ViqrError::new(
                "qr.method_not_allowed",
                Some("Endpoint /keys chỉ hỗ trợ phương thức POST.".to_string()),
                StatusCode::METHOD_NOT_ALLOWED,
                None,
            ));
        }
        if has_query {
            return Err(ViqrError::bad_request_msg(
                "qr.unknown_param",
                "Endpoint /keys không nhận tham số trên URL.",
                None,
            ));
        }
        let Some(ref master) = state.cfg.signing_secret else {
            return Err(ViqrError::bad_request("qr.signing_not_configured", None));
        };
        let rl = state.limiter.consume(client_ip, 2, None);
        *rate_info = Some(rl);
        if !rl.allowed {
            return Err(ViqrError::new(
                "qr.rate_limited",
                None,
                StatusCode::TOO_MANY_REQUESTS,
                None,
            ));
        }
        *charged_tokens = 2;

        let kid = generate_random_kid();
        let secret = derive_client_secret(master, &kid);
        return Ok(finalize_method_response(
            build_json_response(
                &ParseSuccessResponse {
                    code: "00",
                    data: KeysDataPayload {
                        kid,
                        secret,
                        algorithm: "HMAC-SHA256",
                    },
                },
                StatusCode::OK,
                "no-store",
                Some(&rl),
                None,
            ),
            is_head,
        ));
    }

    if pathname == "/sign" {
        if effective_method != Method::POST {
            return Err(ViqrError::new(
                "qr.method_not_allowed",
                Some("Endpoint /sign chỉ hỗ trợ phương thức POST.".to_string()),
                StatusCode::METHOD_NOT_ALLOWED,
                None,
            ));
        }
        if has_query {
            return Err(ViqrError::bad_request_msg(
                "qr.unknown_param",
                "Khi gọi POST /sign, vui lòng truyền toàn bộ tham số trong JSON body.",
                None,
            ));
        }
        let entries = read_strict_json_body(&parts.headers, body).await?;
        let slots = extract_strict_slots(entries, &SIGN_SCHEMA)?;
        if slots.contains_key("exp") && slots.contains_key("ttl") {
            return Err(ViqrError::bad_request_msg(
                "qr.duplicate_param",
                "Không được truyền đồng thời cả 'exp' và 'ttl'.",
                Some("ttl"),
            ));
        }
        let norm = validate_and_normalize_generate(
            &slots,
            "image",
            state.cfg.max_png_size,
            state.cfg.max_svg_size,
        )?;

        let mut custom_secret: Option<String> = None;
        if let Some(sec_slot) = slots.get("secret") {
            if !matches!(sec_slot.value, ParamValue::Null) {
                let ParamValue::Str(ref s) = sec_slot.value else {
                    return Err(ViqrError::bad_request_msg(
                        "qr.invalid_param",
                        format!("Tham số '{}' phải là chuỗi ký tự.", sec_slot.key),
                        Some(&sec_slot.key),
                    ));
                };
                let raw = s.trim();
                if raw.len() < 16 || raw.len() > 128 {
                    return Err(ViqrError::bad_request_msg(
                        "qr.invalid_param",
                        "Khóa bí mật (secret) phải có độ dài từ 16 đến 128 ký tự.",
                        Some(&sec_slot.key),
                    ));
                }
                custom_secret = Some(raw.to_string());
            }
        }

        let mut final_exp = norm.exp;
        if let Some(ttl_slot) = slots.get("ttl") {
            if !matches!(ttl_slot.value, ParamValue::Null) {
                let ttl_secs = match &ttl_slot.value {
                    ParamValue::Int(i) if *i > 0 && *i <= 315_360_000 => *i as u64,
                    ParamValue::Str(s) => {
                        let raw = s.trim();
                        if raw.is_empty() || !raw.bytes().all(|b| b.is_ascii_digit()) {
                            return Err(ViqrError::bad_request_msg(
                                "qr.invalid_param",
                                "Thời gian sống (ttl) phải là số nguyên dương (giây, tối đa 315360000).",
                                Some(&ttl_slot.key),
                            ));
                        }
                        raw.parse::<u64>()
                            .ok()
                            .filter(|&v| v > 0 && v <= 315_360_000)
                            .ok_or_else(|| {
                                ViqrError::bad_request_msg(
                                    "qr.invalid_param",
                                    "Thời gian sống (ttl) phải là số nguyên dương (giây, tối đa 315360000).",
                                    Some(&ttl_slot.key),
                                )
                            })?
                    }
                    _ => {
                        return Err(ViqrError::bad_request_msg(
                            "qr.invalid_param",
                            "Thời gian sống (ttl) phải là số nguyên dương (giây, tối đa 315360000).",
                            Some(&ttl_slot.key),
                        ))
                    }
                };
                final_exp = Some(now_unix_secs() + ttl_secs);
            }
        }

        let rl = state.limiter.consume(client_ip, 1, None);
        *rate_info = Some(rl);
        if !rl.allowed {
            return Err(ViqrError::new(
                "qr.rate_limited",
                None,
                StatusCode::TOO_MANY_REQUESTS,
                None,
            ));
        }
        *charged_tokens = 1;

        let derived_secret;
        let effective_secret: &str = if let Some(ref cs) = custom_secret {
            cs.as_str()
        } else if let Some(ref master) = state.cfg.signing_secret {
            if let Some(ref kid) = norm.kid {
                derived_secret = derive_client_secret(master, kid);
                &derived_secret
            } else {
                master.as_str()
            }
        } else {
            return Err(ViqrError::bad_request("qr.signing_not_configured", None));
        };

        let canonical = build_canonical_signing_payload(
            norm.bank_info.bin,
            &norm.qr_result.clean_account_no,
            norm.qr_result.service_code,
            &norm.qr_result.clean_amount,
            &norm.qr_result.clean_description,
            &norm.qr_result.clean_bill_number,
            &norm.qr_result.clean_reference_label,
            &norm.formatted_account_name,
            &norm.formatted_store,
            final_exp,
        );
        let sig = sign_payload(effective_secret, &canonical);

        let mut q_parts: Vec<String> = vec![
            format!("bank={}", url_encode_component(norm.bank_info.code)),
            format!("acc={}", url_encode_component(&norm.qr_result.clean_account_no)),
        ];
        if norm.qr_result.service_code == "QRIBFTTC" {
            q_parts.push("service=card".to_string());
        }
        if !norm.qr_result.clean_amount.is_empty() {
            q_parts.push(format!("amount={}", norm.qr_result.clean_amount));
        }
        if !norm.qr_result.clean_description.is_empty() {
            q_parts.push(format!("info={}", url_encode_component(&norm.qr_result.clean_description)));
        }
        if !norm.qr_result.clean_bill_number.is_empty() {
            q_parts.push(format!("bill_no={}", url_encode_component(&norm.qr_result.clean_bill_number)));
        }
        if !norm.qr_result.clean_reference_label.is_empty() {
            q_parts.push(format!("ref={}", url_encode_component(&norm.qr_result.clean_reference_label)));
        }
        if !norm.formatted_account_name.is_empty() {
            q_parts.push(format!("account_name={}", url_encode_component(&norm.formatted_account_name)));
        }
        if !norm.formatted_store.is_empty() {
            q_parts.push(format!("store={}", url_encode_component(&norm.formatted_store)));
        }
        if norm.show_info {
            q_parts.push("show_info=1".to_string());
        }
        if !norm.show_footer {
            q_parts.push("footer=0".to_string());
        }
        if norm.img_type != "svg" {
            q_parts.push(format!("type={}", norm.img_type));
        }
        if norm.img_type == "escpos" {
            if norm.paper != 80 {
                q_parts.push(format!("paper={}", norm.paper));
            }
            if !norm.cut {
                q_parts.push("cut=0".to_string());
            }
        } else if norm.target_size != 360 {
            q_parts.push(format!("size={}", norm.target_size));
        }
        if norm.ecl != 'M' {
            q_parts.push(format!("ecl={}", norm.ecl));
        }
        if let Some(ref kid) = norm.kid {
            q_parts.push(format!("kid={}", url_encode_component(kid)));
        }
        if let Some(exp_val) = final_exp {
            q_parts.push(format!("exp={}", exp_val));
        }
        q_parts.push(format!("sig={}", sig));
        let query = q_parts.join("&");
        let signed_url = format!("{}/?{}", origin, query);

        return Ok(finalize_method_response(
            build_json_response(
                &ParseSuccessResponse {
                    code: "00",
                    data: SignDataPayload {
                        signed_url,
                        query,
                        sig,
                        kid: norm.kid,
                        exp: final_exp,
                    },
                },
                StatusCode::OK,
                "no-store",
                Some(&rl),
                None,
            ),
            is_head,
        ));
    }

    // D. Block unknown paths
    if pathname != "/" {
        return Err(ViqrError::new(
            "qr.route_not_found",
            Some(format!("Endpoint '{}' không tồn tại.", pathname)),
            StatusCode::NOT_FOUND,
            None,
        ));
    }

    // E. Documentation HTML (ONLY when GET / with empty query string)
    if effective_method == Method::GET && parts.uri.query().is_none() {
        let doc_cache_key = format!(
            "docs|{}|{}|{}",
            origin,
            state.cfg.canonical_origin.as_deref().unwrap_or(""),
            u8::from(state.cfg.seo_noindex)
        );
        if let Some(cached) = state.cache.get(&doc_cache_key) {
            return Ok(response_from_cached(&cached, None, is_head));
        }
        let html = Bytes::from(render_docs_html(
            &origin,
            state.cfg.canonical_origin.as_deref(),
            state.cfg.seo_noindex,
        ));
        let entry = CachedEntry {
            body: html,
            content_type: "text/html;charset=UTF-8",
            cache_control: "public, max-age=3600",
            disposition: None,
            etag: None,
            csp: Some(DOCS_CSP),
            x_frame_deny: true,
        };
        state.cache.insert(doc_cache_key, entry.clone());
        return Ok(response_from_cached(&entry, None, is_head));
    }

    // F. Strict ViQR Generate Parameter Validation
    let (slots, default_format) = if effective_method == Method::POST {
        if has_query {
            return Err(ViqrError::bad_request_msg(
                "qr.unknown_param",
                "Khi gọi POST /, vui lòng truyền tham số trong JSON body thay vì trên URL.",
                None,
            ));
        }
        let entries = read_strict_json_body(&parts.headers, body).await?;
        (extract_strict_slots(entries, &GENERATE_SCHEMA)?, "json")
    } else {
        let entries = parse_query_entries(raw_query)?;
        (extract_strict_slots(entries, &GENERATE_SCHEMA)?, "image")
    };

    let norm = validate_and_normalize_generate(
        &slots,
        default_format,
        state.cfg.max_png_size,
        state.cfg.max_svg_size,
    )?;

    let is_signed = verify_request_signature(&norm, &state.cfg)?;
    let has_expiry = norm.exp.is_some();
    let allow_public_cache = effective_method == Method::GET && !has_expiry && !state.cfg.require_signature;

    let bank_slot = get_bank_slot(norm.bank_info.bin);
    let use_footer = norm.show_footer && bank_slot.is_some();
    let info_sig = if norm.show_info || norm.img_type == "escpos" {
        format!(
            "-si{}{}{}{}",
            format_crc_hex(calc_crc16(&norm.formatted_account_name)),
            to_radix36(norm.formatted_account_name.chars().count()),
            format_crc_hex(calc_crc_hex_or_str(&norm.formatted_store)),
            to_radix36(norm.formatted_store.chars().count())
        )
    } else {
        String::new()
    };
    let etag = if norm.format == "image" {
        if norm.img_type == "escpos" {
            Some(format!(
                "\"vqr7-{}-escpos-p{}c{}-{}{}\"",
                norm.qr_result.crc,
                norm.paper,
                u8::from(norm.cut),
                norm.ecl,
                info_sig
            ))
        } else {
            Some(format!(
                "\"vqr7-{}-{}-{}-{}-{}{}\"",
                norm.qr_result.crc,
                norm.img_type,
                norm.target_size,
                norm.ecl,
                if use_footer { "c4" } else { "f0" },
                info_sig
            ))
        }
    } else {
        None
    };

    // G. Early 304 Not Modified (handles Weak ETag W/"..." before Cache/Rate-Limit!)
    if allow_public_cache {
        if let Some(ref et) = etag {
            if matches_if_none_match(parts.headers.get("if-none-match"), et) {
                let mut res = Response::new(Body::empty());
                *res.status_mut() = StatusCode::NOT_MODIFIED;
                apply_base_headers(res.headers_mut());
                if let Ok(v) = HeaderValue::from_str(et) {
                    res.headers_mut().insert("ETag", v);
                }
                res.headers_mut().insert(
                    "Cache-Control",
                    HeaderValue::from_static("public, max-age=31536000, immutable"),
                );
                return Ok(res);
            }
        }
    }

    // H. Zero-Copy Canonical RAM LRU Cache Lookup for GET requests (exempt from Rate Limit!)
    let canonical_key = if allow_public_cache && !is_signed {
        let k = build_canonical_cache_key(&norm);
        if let Some(cached) = state.cache.get(&k) {
            return Ok(response_from_cached(&cached, None, is_head));
        }
        Some(k)
    } else {
        None
    };

    // I. Rate Limit Check (weighted CPU cost + distinct recipient account cap)
    let render_cost = if norm.format == "image" && norm.img_type == "png" {
        if norm.target_size > 800 {
            3
        } else {
            PNG_RENDER_COST
        }
    } else {
        1
    };
    let account_key = format!("{}:{}", norm.bank_info.bin, norm.qr_result.clean_account_no);
    let rl = state
        .limiter
        .consume(client_ip, render_cost, Some(&account_key));
    *rate_info = Some(rl);
    if !rl.allowed {
        let custom_msg = match rl.reason {
            Some(RejectReason::DistinctAccounts) => Some(format!(
                "Mỗi địa chỉ IP chỉ được tạo mã tối đa {} số tài khoản nhận tiền khác nhau trong mỗi phút. Vui lòng thử lại sau.",
                state.limiter.max_distinct_accounts()
            )),
            _ => None,
        };
        return Err(ViqrError::new(
            "qr.rate_limited",
            custom_msg,
            StatusCode::TOO_MANY_REQUESTS,
            None,
        ));
    }
    *charged_tokens = render_cost;

    // J. JSON Response or Singleflight Image Render
    if norm.format == "json" {
        let escpos_base64 = if norm.img_type == "escpos" {
            let matrix = create_qr_matrix(&norm.qr_result.qr_string, norm.ecl);
            Some(b64_standard_encode(&render_escpos_for_norm(&norm, &matrix)))
        } else {
            None
        };
        let payload = ParseSuccessResponse {
            code: "00",
            data: GenerateDataPayload {
                qr_string: &norm.qr_result.qr_string,
                bank_bin: norm.bank_info.bin,
                bank_code: norm.bank_info.code,
                bank_name: norm.bank_info.short_name,
                transfer_supported: norm.bank_info.transfer_supported,
                account_no: &norm.qr_result.clean_account_no,
                account_name: &norm.formatted_account_name,
                amount: if norm.qr_result.clean_amount.is_empty() {
                    None
                } else {
                    norm.qr_result.clean_amount.parse::<u64>().ok()
                },
                info: &norm.qr_result.clean_description,
                qr_type: if norm.qr_result.is_dynamic {
                    "DYNAMIC"
                } else {
                    "STATIC"
                },
                service_code: norm.qr_result.service_code,
                store: if norm.formatted_store.is_empty() {
                    None
                } else {
                    Some(&norm.formatted_store)
                },
                bill_no: if norm.qr_result.clean_bill_number.is_empty() {
                    None
                } else {
                    Some(&norm.qr_result.clean_bill_number)
                },
                reference: if norm.qr_result.clean_reference_label.is_empty() {
                    None
                } else {
                    Some(&norm.qr_result.clean_reference_label)
                },
                escpos_base64,
            },
        };

        let cache_ctrl = if allow_public_cache && !is_signed {
            "public, max-age=86400"
        } else {
            "no-store"
        };
        if let Some(ck) = canonical_key {
            if let Ok(vec_bytes) = serde_json::to_vec(&payload) {
                let entry = CachedEntry {
                    body: Bytes::from(vec_bytes),
                    content_type: "application/json;charset=UTF-8",
                    cache_control: cache_ctrl,
                    disposition: None,
                    etag: None,
                    csp: None,
                    x_frame_deny: false,
                };
                state.cache.insert(ck, entry.clone());
                return Ok(response_from_cached(&entry, rate_info.as_ref(), is_head));
            }
        }
        return Ok(finalize_method_response(
            build_json_response(
                &payload,
                StatusCode::OK,
                cache_ctrl,
                rate_info.as_ref(),
                None,
            ),
            is_head,
        ));
    }

    let safe_file_code: String = norm
        .bank_info
        .code
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-')
        .collect();
    let disposition = if norm.img_type == "escpos" {
        format!(
            "attachment; filename=\"qr-{}-{}-{}mm.bin\"",
            safe_file_code, norm.qr_result.clean_account_no, norm.paper
        )
    } else {
        format!(
            "inline; filename=\"qr-{}-{}.{}\"",
            safe_file_code, norm.qr_result.clean_account_no, norm.img_type
        )
    };

    let sf_key = etag.clone().unwrap_or_default();
    let norm_clone = norm.clone();
    let rendered_bytes = state
        .singleflight
        .run(&sf_key, move || {
            let matrix = create_qr_matrix(&norm_clone.qr_result.qr_string, norm_clone.ecl);
            if norm_clone.img_type == "escpos" {
                return Ok(Bytes::from(render_escpos_for_norm(&norm_clone, &matrix)));
            }
            let info_details = if norm_clone.show_info {
                Some(InfoDetails {
                    account_name: norm_clone.formatted_account_name.clone(),
                    account_label: if norm_clone.qr_result.service_code == "QRIBFTTC" {
                        "Số thẻ: "
                    } else {
                        "Số TK: "
                    },
                    account_value: if norm_clone.formatted_store.is_empty() {
                        norm_clone.qr_result.clean_account_no.clone()
                    } else {
                        format!(
                            "{} - {}",
                            norm_clone.qr_result.clean_account_no, norm_clone.formatted_store
                        )
                    },
                    amount_text: if norm_clone.qr_result.clean_amount.is_empty() {
                        String::new()
                    } else {
                        format!("{} VND", format_vnd_dot(&norm_clone.qr_result.clean_amount))
                    },
                    description: norm_clone.qr_result.clean_description.clone(),
                    bank_full_name: norm_clone.bank_info.name,
                })
            } else {
                None
            };

            let footer_slot = if use_footer { bank_slot } else { None };
            if norm_clone.img_type == "png" {
                Ok(Bytes::from(render_qr_png(
                    &matrix,
                    norm_clone.target_size,
                    footer_slot,
                    info_details.as_ref(),
                )))
            } else {
                Ok(Bytes::from(render_qr_svg(
                    &matrix,
                    norm_clone.target_size,
                    footer_slot,
                    info_details.as_ref(),
                )))
            }
        })
        .await?;

    let content_type = if norm.img_type == "png" {
        "image/png"
    } else if norm.img_type == "escpos" {
        "application/octet-stream"
    } else {
        "image/svg+xml;charset=UTF-8"
    };
    let cache_ctrl = if allow_public_cache && !is_signed {
        "public, max-age=31536000, immutable"
    } else {
        "no-store"
    };

    let entry = CachedEntry {
        body: rendered_bytes,
        content_type,
        cache_control: cache_ctrl,
        disposition: Some(disposition),
        etag: if allow_public_cache {
            etag
        } else {
            None
        },
        csp: if norm.img_type == "escpos" { None } else { Some(IMAGE_CSP) },
        x_frame_deny: false,
    };

    if let Some(ck) = canonical_key {
        state.cache.insert(ck, entry.clone());
    }
    Ok(response_from_cached(&entry, rate_info.as_ref(), is_head))
}

#[inline]
fn calc_crc_hex_or_str(s: &str) -> u16 {
    calc_crc16(s)
}

async fn handle_request(
    State(state): State<Arc<AppState>>,
    connect_info: Option<ConnectInfo<SocketAddr>>,
    req: Request<Body>,
) -> Response {
    if req.method() == Method::OPTIONS {
        let mut res = Response::new(Body::empty());
        *res.status_mut() = StatusCode::NO_CONTENT;
        apply_base_headers(res.headers_mut());
        return res;
    }

    let peer_addr = connect_info.map(|ci| ci.0);
    let client_ip = extract_client_ip(req.headers(), peer_addr, state.cfg.trust_proxy_headers);
    let is_head = req.method() == Method::HEAD;
    let mut rate_info: Option<RateDecision> = None;
    let mut charged_tokens: u32 = 0;

    match process_inner(
        &state,
        req,
        &client_ip,
        is_head,
        &mut rate_info,
        &mut charged_tokens,
    )
    .await
    {
        Ok(res) => res,
        Err(err) => {
            if err.status != StatusCode::TOO_MANY_REQUESTS {
                let extra_penalty = INVALID_REQUEST_PENALTY.saturating_sub(charged_tokens);
                let penalty_rl = state.limiter.consume(&client_ip, extra_penalty, None);
                if !penalty_rl.allowed {
                    let body = ErrorBody {
                        code: "qr.rate_limited",
                        desc: default_error_message("qr.rate_limited"),
                        field: None,
                    };
                    return build_json_response(
                        &body,
                        StatusCode::TOO_MANY_REQUESTS,
                        "no-store",
                        Some(&penalty_rl),
                        Some(penalty_rl.reset_sec),
                    );
                }
                rate_info = Some(penalty_rl);
            }

            let retry_after = if err.status == StatusCode::TOO_MANY_REQUESTS {
                rate_info.as_ref().map(|r| r.reset_sec)
            } else {
                None
            };
            let body = ErrorBody {
                code: err.code,
                desc: &err.message,
                field: err.field.as_deref(),
            };
            build_json_response(
                &body,
                err.status,
                "no-store",
                rate_info.as_ref(),
                retry_after,
            )
        }
    }
}

fn env_parse<T: std::str::FromStr>(key: &str, default: T) -> T {
    env::var(key)
        .ok()
        .and_then(|v| v.trim().parse::<T>().ok())
        .unwrap_or(default)
}

fn run_self_healthcheck(port: u16) -> i32 {
    use std::io::{Read, Write};
    use std::net::TcpStream;
    use std::time::Duration;

    let addr = SocketAddr::from(([127, 0, 0, 1], port));
    let Ok(mut stream) = TcpStream::connect_timeout(&addr, Duration::from_secs(2)) else {
        return 1;
    };
    let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(2)));
    if stream
        .write_all(b"GET /health HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n")
        .is_err()
    {
        return 1;
    }
    let mut resp = String::new();
    if stream.read_to_string(&mut resp).is_err() {
        return 1;
    }
    if resp.starts_with("HTTP/1.1 200") && resp.contains("\"status\":\"ok\"") {
        0
    } else {
        1
    }
}

#[tokio::main]
async fn main() {
    let port: u16 = env_parse("PORT", 8080);
    if env::args().any(|a| a == "--healthcheck") {
        std::process::exit(run_self_healthcheck(port));
    }

    warmup_core_assets();
    let host = env::var("HOST").unwrap_or_else(|_| "0.0.0.0".to_string());
    let cache_max_entries: usize = env_parse("CACHE_MAX_ENTRIES", 4096);
    let cache_max_mb: usize = env_parse("CACHE_MAX_MB", 64);
    let rate_limit_per_min: u32 = env_parse("RATE_LIMIT_PER_MIN", 60);
    let max_distinct_accounts: usize = env_parse("MAX_DISTINCT_ACCOUNTS", 8);
    let max_png_size: u32 = env_parse("MAX_PNG_SIZE", 1200);
    let max_svg_size: u32 = env_parse("MAX_SVG_SIZE", 2000);
    let trust_proxy_headers: bool = env::var("TRUST_PROXY_HEADERS")
        .map(|v| !matches!(v.trim().to_ascii_lowercase().as_str(), "0" | "false"))
        .unwrap_or(true);
    let signing_secret: Option<String> = env::var("QR_SIGNING_SECRET")
        .ok()
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty());
    let require_signature: bool = env::var("REQUIRE_SIGNATURE")
        .map(|v| matches!(v.trim().to_ascii_lowercase().as_str(), "1" | "true"))
        .unwrap_or(false);
    let canonical_origin: Option<String> = env::var("CANONICAL_ORIGIN")
        .ok()
        .map(|v| v.trim().trim_end_matches('/').to_string())
        .filter(|v| !v.is_empty());
    let seo_noindex: bool = env::var("SEO_NOINDEX")
        .map(|v| matches!(v.trim().to_ascii_lowercase().as_str(), "1" | "true"))
        .unwrap_or(false);

    let state = Arc::new(AppState {
        cfg: AppConfig {
            max_png_size,
            max_svg_size,
            trust_proxy_headers,
            signing_secret,
            require_signature,
            canonical_origin,
            seo_noindex,
        },
        limiter: RateLimiter::new(rate_limit_per_min, max_distinct_accounts),
        cache: MemoryLruCache::new(cache_max_entries, cache_max_mb * 1024 * 1024),
        singleflight: Singleflight::new(),
    });

    let app = Router::new()
        .fallback(handle_request)
        .with_state(state);

    let bind_addr: SocketAddr = format!("{}:{}", host, port)
        .parse()
        .expect("Invalid HOST:PORT bind address");

    let listener = tokio::net::TcpListener::bind(bind_addr)
        .await
        .expect("Failed to bind TCP listener");

    println!(
        "[viqr-edge-vps] Listening on http://{} (76 NAPAS banks, RAM LRU={} entries/{}MB, PNG max={}px)",
        bind_addr, cache_max_entries, cache_max_mb, max_png_size
    );

    axum::serve(
        listener,
        app.into_make_service_with_connect_info::<SocketAddr>(),
    )
    .with_graceful_shutdown(shutdown_signal())
    .await
    .expect("Server error");
}

async fn shutdown_signal() {
    let ctrl_c = async {
        let _ = tokio::signal::ctrl_c().await;
    };

    #[cfg(unix)]
    let terminate = async {
        if let Ok(mut sig) =
            tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
        {
            sig.recv().await;
        }
    };

    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        _ = ctrl_c => {},
        _ = terminate => {},
    }
    println!("[viqr-edge-vps] Shutting down gracefully...");
}
