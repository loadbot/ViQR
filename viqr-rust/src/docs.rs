use crate::banks::{BANK_LIST, transfer_bank_count};

pub const VIQR_FAVICON_SVG: &str = r###"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 36 36"><defs><linearGradient id="g" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="#005994"/><stop offset="1" stop-color="#0284c7"/></linearGradient></defs><rect width="36" height="36" rx="9" fill="url(#g)"/><path d="M7 12V8.5A1.5 1.5 0 0 1 8.5 7H12M24 7h3.5A1.5 1.5 0 0 1 29 8.5V12M7 24v3.5A1.5 1.5 0 0 0 8.5 29H12M24 29h3.5a1.5 1.5 0 0 0 1.5-1.5V24" fill="none" stroke="#ffffff" stroke-opacity=".55" stroke-width="2" stroke-linecap="round"/><path d="M13.5 13a4.2 4.5 0 1 0 0 9 4.2 4.5 0 1 0 0-9zm1.2 6.5l2.5 2.7M20.5 22v-9h3.2a2.5 2.5 0 0 1 0 5h-3.2m2.5 0l2.7 4" fill="none" stroke="#ffffff" stroke-width="2.3" stroke-linecap="round" stroke-linejoin="round"/></svg>"###;

pub fn resolve_seo_context(
    domain: &str,
    canonical_override: Option<&str>,
    seo_noindex: bool,
) -> (String, String, &'static str) {
    let clean_domain = domain.trim_end_matches('/');
    let host_only = clean_domain
        .trim_start_matches("https://")
        .trim_start_matches("http://")
        .split('/')
        .next()
        .unwrap_or("localhost")
        .split(':')
        .next()
        .unwrap_or("localhost")
        .to_ascii_lowercase();
    let is_workers_dev = host_only.ends_with(".workers.dev");
    let canonical_origin = if let Some(ov) = canonical_override {
        ov.trim_end_matches('/').to_string()
    } else {
        clean_domain.to_string()
    };
    let robots_content = if seo_noindex || (is_workers_dev && canonical_override.is_none()) {
        "noindex, follow"
    } else {
        "index, follow"
    };
    (host_only, canonical_origin, robots_content)
}

pub fn render_docs_html(
    domain: &str,
    canonical_override: Option<&str>,
    seo_noindex: bool,
) -> String {
    let popular_banks = [
        "MB", "VCB", "TCB", "ACB", "VPB", "ICB", "BIDV", "VBA", "AGR", "TPB", "STB", "VIB", "MSB",
        "SHB", "OCB", "HDB", "LPB", "SEAB", "EIB", "VCCB", "CAKE", "TIMO", "MOMO", "ZALOPAY",
    ];
    let bank_tags_html = popular_banks
        .iter()
        .map(|c| format!("<code>{}</code>", c))
        .collect::<Vec<_>>()
        .join(" ");
    let transfer_cnt = transfer_bank_count();
    let (host_only, canonical_origin, robots_content) =
        resolve_seo_context(domain, canonical_override, seo_noindex);
    let contact_email = format!("info@{}", host_only);
    let canonical_home = format!("{}/", canonical_origin);
    let og_image_raw = format!(
        "{}/?bank=MB&acc=0123456789&amount=50000&addInfo=ViQR%20Demo&show_info=1&holder=VIQR%20247&store=NAPAS%20EMVCo&type=png&size=600",
        canonical_origin
    );
    let og_image_escaped = og_image_raw.replace('&', "&amp;");
    let seo_title = "ViQR — Tạo mã QR chuyển khoản ngân hàng 24/7 miễn phí (EMVCo / NAPAS)";
    let seo_desc = "Công cụ và API miễn phí tạo & giải mã mã QR chuyển khoản nhanh 24/7 chuẩn EMVCo / NAPAS cho 76 ngân hàng Việt Nam. Hỗ trợ SVG, PNG, in bill nhiệt ESC/POS, ký URL HMAC-SHA256 và Zero-Logging.";
    let json_ld = serde_json::json!({
        "@context": "https://schema.org",
        "@graph": [
            {
                "@type": "WebApplication",
                "name": "ViQR",
                "url": canonical_home,
                "applicationCategory": "FinanceApplication",
                "operatingSystem": "All",
                "inLanguage": "vi",
                "description": seo_desc,
                "offers": { "@type": "Offer", "price": "0", "priceCurrency": "VND" }
            },
            {
                "@type": "FAQPage",
                "mainEntity": [
                    {
                        "@type": "Question",
                        "name": "ViQR hỗ trợ những ngân hàng và ví điện tử nào?",
                        "acceptedAnswer": {
                            "@type": "Answer",
                            "text": format!("ViQR hỗ trợ đầy đủ 76 ngân hàng và ví điện tử tại Việt Nam theo danh mục mã BIN chuẩn NAPAS (trong đó có {} đơn vị hỗ trợ chuyển khoản nhanh 24/7), kèm API tra cứu /banks.", transfer_cnt)
                        }
                    },
                    {
                        "@type": "Question",
                        "name": "Tạo mã QR trên ViQR có mất phí hoặc lưu trữ thông tin tài khoản không?",
                        "acceptedAnswer": {
                            "@type": "Answer",
                            "text": "ViQR hoàn toàn miễn phí và vận hành theo nguyên tắc Zero-Logging: mọi dữ liệu tạo QR đều được xử lý tức thời trong bộ nhớ và không lưu vào cơ sở dữ liệu."
                        }
                    },
                    {
                        "@type": "Question",
                        "name": "Làm sao chống kẻ gian tự ý sửa số tài khoản hoặc số tiền trên link QR?",
                        "acceptedAnswer": {
                            "@type": "Answer",
                            "text": "Bạn có thể dùng API POST /keys để nhận cặp khóa riêng và POST /sign để ký URL bằng HMAC-SHA256 kèm thời hạn (ttl/exp). Khi tham số bị chỉnh sửa, máy chủ chặn ngay với mã lỗi 403."
                        }
                    },
                    {
                        "@type": "Question",
                        "name": "ViQR có hỗ trợ máy in hóa đơn nhiệt POS không?",
                        "acceptedAnswer": {
                            "@type": "Answer",
                            "text": "Có. Chỉ cần thêm tham số type=escpos (tùy chọn khổ giấy paper=58 hoặc 80mm, cut=1|0), hệ thống xuất thẳng luồng lệnh raster GS v 0 hoặc chuỗi escpos_base64 trong JSON."
                        }
                    }
                ]
            }
        ]
    })
    .to_string()
    .replace("</", "<\\/");

    let mut banks_json = String::with_capacity(8192);
    banks_json.push('[');
    for (idx, b) in BANK_LIST.iter().enumerate() {
        if idx > 0 {
            banks_json.push(',');
        }
        banks_json.push_str(&format!(
            "{{\"c\":{},\"s\":{},\"n\":{},\"b\":{},\"t\":{}}}",
            serde_json::to_string(b.code).unwrap_or_else(|_| "\"\"".to_string()),
            serde_json::to_string(b.short_name).unwrap_or_else(|_| "\"\"".to_string()),
            serde_json::to_string(b.name).unwrap_or_else(|_| "\"\"".to_string()),
            serde_json::to_string(b.bin).unwrap_or_else(|_| "\"\"".to_string()),
            u8::from(b.transfer_supported)
        ));
    }
    banks_json.push(']');

    format!(
        r###"<!DOCTYPE html>
<html lang="vi">
<head>
    <meta charset="UTF-8">
    <meta name="viewport" content="width=device-width, initial-scale=1.0">
    <title>{seo_title}</title>
    <meta name="description" content="{seo_desc}">
    <meta name="robots" content="{robots_content}">
    <link rel="canonical" href="{canonical_home}">
    <link rel="icon" type="image/svg+xml" href="/favicon.svg" />
    <meta property="og:type" content="website">
    <meta property="og:locale" content="vi_VN">
    <meta property="og:site_name" content="ViQR">
    <meta property="og:url" content="{canonical_home}">
    <meta property="og:title" content="{seo_title}">
    <meta property="og:description" content="{seo_desc}">
    <meta property="og:image" content="{og_image_escaped}">
    <meta property="og:image:type" content="image/png">
    <meta property="og:image:alt" content="Mã QR chuyển khoản ngân hàng ViQR chuẩn EMVCo NAPAS 24/7">
    <meta name="twitter:card" content="summary_large_image">
    <meta name="twitter:title" content="{seo_title}">
    <meta name="twitter:description" content="{seo_desc}">
    <meta name="twitter:image" content="{og_image_escaped}">
    <script type="application/ld+json">{json_ld}</script>
    <style>
        * {{ box-sizing: border-box; }}
        body {{ font-family: -apple-system, BlinkMacSystemFont, "Segoe UI", Inter, Roboto, sans-serif; max-width: 920px; margin: 0 auto; padding: 28px 16px 48px; color: #0f172a; line-height: 1.55; background: #f1f5f9; -webkit-font-smoothing: antialiased; }}
        .shell {{ background: #ffffff; padding: 28px; border-radius: 18px; box-shadow: 0 10px 30px rgba(15,23,42,0.06), 0 1px 3px rgba(15,23,42,0.04); }}
        @media (max-width: 600px) {{ .shell {{ padding: 20px 16px; border-radius: 14px; }} }}
        .topbar {{ display: flex; align-items: center; justify-content: space-between; gap: 12px; flex-wrap: wrap; padding-bottom: 20px; border-bottom: 1px solid #f1f5f9; }}
        .brand {{ display: flex; align-items: center; gap: 10px; }}
        .brand-logo {{ width: 36px; height: 36px; flex-shrink: 0; display: inline-flex; align-items: center; justify-content: center; }}
        .brand-title {{ font-size: 21px; font-weight: 800; color: #0f172a; letter-spacing: -0.4px; margin: 0; }}
        .brand-sub {{ font-size: 12px; color: #64748b; margin: 2px 0 0; }}
        .seo-grid {{ display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 12px; margin-top: 22px; }}
        @media (max-width: 600px) {{ .seo-grid {{ grid-template-columns: minmax(0, 1fr); }} }}
        .seo-card {{ background: #f8fafc; border: 1px solid #e2e8f0; border-radius: 12px; padding: 13px 15px; }}
        .seo-card h3 {{ font-size: 13.5px; font-weight: 700; color: #0f172a; margin: 0 0 4px; }}
        .seo-card p {{ font-size: 12.5px; color: #475569; margin: 0; line-height: 1.55; }}
        .faq-box {{ margin-top: 20px; padding-top: 18px; border-top: 1px solid #f1f5f9; }}
        .faq-box h2 {{ font-size: 15px; font-weight: 700; color: #0f172a; margin: 0 0 10px; }}
        .faq-item {{ margin-bottom: 10px; }}
        .faq-item h3 {{ font-size: 13px; font-weight: 700; color: #1e293b; margin: 0 0 3px; }}
        .faq-item p {{ font-size: 12.5px; color: #475569; margin: 0; line-height: 1.55; }}
        .badge-247 {{ font-size: 11px; font-weight: 700; color: #0369a1; background: #e0f2fe; padding: 2px 8px; border-radius: 999px; }}
        .studio {{ display: grid; grid-template-columns: minmax(0, 1fr) 280px; gap: 26px; margin-top: 22px; align-items: start; }}
        .studio > * {{ min-width: 0; }}
        @media (max-width: 760px) {{ .studio {{ grid-template-columns: minmax(0, 1fr); }} }}
        .form-grid {{ display: grid; grid-template-columns: minmax(0, 1fr) minmax(0, 1fr); gap: 14px; }}
        .form-grid > * {{ min-width: 0; }}
        @media (max-width: 540px) {{ .form-grid {{ grid-template-columns: minmax(0, 1fr); }} }}
        .field {{ display: flex; flex-direction: column; gap: 5px; }}
        .field.full {{ grid-column: 1 / -1; }}
        .lbl {{ font-size: 12.5px; font-weight: 600; color: #334155; display: flex; justify-content: space-between; align-items: center; gap: 6px; }}
        .hint {{ font-weight: 500; color: #64748b; font-size: 11.5px; }}
        .ctrl {{ width: 100%; height: 38px; padding: 0 11px; border: 1px solid #cbd5e1; border-radius: 9px; font-size: 13.5px; color: #0f172a; background: #fff; font-family: inherit; transition: border-color 0.15s, box-shadow 0.15s; }}
        .ctrl:focus {{ outline: none; border-color: #005994; box-shadow: 0 0 0 3px rgba(0,89,148,0.12); }}
        .seg-inline {{ border: 1px solid #cbd5e1; border-radius: 6px; font-size: 11.5px; padding: 1px 6px; height: 22px; background: #f8fafc; color: #334155; font-weight: 600; cursor: pointer; }}
        .bank-box {{ display: flex; gap: 6px; }}
        .bank-search {{ width: 92px; flex-shrink: 0; }}
        .chips {{ display: flex; flex-wrap: wrap; gap: 6px; margin-top: 2px; min-height: 0; }}
        .chip {{ border: 1px solid #e2e8f0; background: #f8fafc; color: #0f172a; font-size: 11.5px; font-weight: 600; padding: 3px 9px; border-radius: 999px; cursor: pointer; transition: all 0.12s; }}
        .chip:hover {{ background: #e0f2fe; border-color: #7dd3fc; color: #0369a1; }}
        .toggles {{ grid-column: 1 / -1; display: flex; flex-wrap: wrap; gap: 12px 18px; align-items: center; padding: 4px 0 2px; font-size: 13px; font-weight: 600; color: #334155; }}
        .toggles label {{ display: inline-flex; align-items: center; gap: 7px; cursor: pointer; user-select: none; }}
        .toggles input[type="checkbox"] {{ width: 16px; height: 16px; accent-color: #005994; cursor: pointer; margin: 0; }}
        .fmt-group {{ margin-left: auto; display: inline-flex; align-items: center; gap: 6px; }}
        @media (max-width: 540px) {{ .fmt-group {{ margin-left: 0; width: 100%; }} }}
        .drawer {{ grid-column: 1 / -1; display: none; grid-template-columns: minmax(0, 1fr) minmax(0, 1fr); gap: 12px; background: #f8fafc; border: 1px solid #e2e8f0; padding: 13px; border-radius: 10px; }}
        .drawer.open {{ display: grid; }}
        @media (max-width: 540px) {{ .drawer.open {{ grid-template-columns: minmax(0, 1fr); }} }}
        .link-bar {{ margin-top: 16px; display: flex; flex-wrap: wrap; gap: 8px; align-items: center; background: #f8fafc; border: 1px solid #e2e8f0; padding: 6px 6px 6px 12px; border-radius: 10px; }}
        .link-input {{ flex: 1 1 200px; min-width: 0; border: none; background: transparent; font-family: ui-monospace, SFMono-Regular, Consolas, monospace; font-size: 12px; color: #334155; outline: none; }}
        .link-btns {{ display: inline-flex; gap: 6px; margin-left: auto; }}
        .preview-pane {{ background: #f8fafc; border: 1px solid #e2e8f0; border-radius: 14px; padding: 16px; text-align: center; position: sticky; top: 16px; }}
        .qr-frame {{ background: #fff; border-radius: 12px; padding: 10px; box-shadow: 0 2px 10px rgba(15,23,42,0.05); min-height: 240px; display: flex; align-items: center; justify-content: center; }}
        .qr-frame img {{ display: block; width: 100%; max-width: 240px; height: auto; border-radius: 6px; transition: opacity 0.18s; }}
        .qr-frame img.loading {{ opacity: 0.45; }}
        .qr-actions {{ display: grid; grid-template-columns: 1fr 1fr; gap: 8px; margin-top: 12px; }}
        .btn {{ border: none; height: 36px; padding: 0 13px; border-radius: 8px; font-size: 13px; font-weight: 600; cursor: pointer; display: inline-flex; align-items: center; justify-content: center; gap: 6px; transition: background 0.15s, transform 0.08s; text-decoration: none; white-space: nowrap; font-family: inherit; }}
        .btn:active {{ transform: scale(0.98); }}
        .btn-primary {{ background: #005994; color: #fff; }}
        .btn-primary:hover {{ background: #004777; }}
        .btn-soft {{ background: #fff; color: #0f172a; border: 1px solid #cbd5e1; }}
        .btn-soft:hover {{ background: #f1f5f9; }}
        .btn-sm {{ height: 30px; padding: 0 10px; font-size: 12px; border-radius: 7px; }}
        .btn-ai {{ background: #0f172a; color: #fff; height: 34px; font-size: 12.5px; }}
        .btn-ai:hover {{ background: #1e293b; }}
        .err-box {{ display: none; margin-top: 10px; padding: 8px 10px; border-radius: 8px; background: #fef2f2; border: 1px solid #fecaca; color: #b91c1c; font-size: 12px; text-align: left; }}
        details.dev-docs {{ margin-top: 26px; border-top: 1px solid #f1f5f9; padding-top: 18px; }}
        details.dev-docs > summary {{ list-style: none; cursor: pointer; font-size: 14.5px; font-weight: 700; color: #334155; display: flex; align-items: center; justify-content: space-between; padding: 8px 12px; border-radius: 9px; background: #f8fafc; border: 1px solid #e2e8f0; user-select: none; }}
        details.dev-docs > summary::-webkit-details-marker {{ display: none; }}
        details.dev-docs > summary::after {{ content: "▾"; font-size: 14px; color: #64748b; transition: transform 0.2s; }}
        details.dev-docs[open] > summary::after {{ transform: rotate(180deg); }}
        .docs-body {{ padding-top: 14px; font-size: 13.5px; color: #334155; min-width: 0; }}
        .docs-body h3 {{ font-size: 15px; color: #0f172a; margin: 20px 0 8px; }}
        pre {{ background: #0f172a; color: #e2e8f0; padding: 14px; border-radius: 9px; overflow-x: auto; max-width: 100%; font-size: 12.5px; margin: 8px 0; }}
        code {{ font-family: ui-monospace, SFMono-Regular, Consolas, monospace; color: #0369a1; background: #f1f5f9; padding: 1px 5px; border-radius: 4px; font-size: 12.5px; }}
        pre code {{ color: #e2e8f0; background: transparent; padding: 0; }}
        .table-wrap {{ width: 100%; overflow-x: auto; -webkit-overflow-scrolling: touch; margin-top: 8px; border-radius: 8px; border: 1px solid #e2e8f0; }}
        table {{ width: 100%; border-collapse: collapse; font-size: 13px; }}
        th, td {{ border-bottom: 1px solid #e2e8f0; border-right: 1px solid #e2e8f0; padding: 8px 11px; text-align: left; }}
        th:last-child, td:last-child {{ border-right: none; }}
        tr:last-child td {{ border-bottom: none; }}
        th {{ background: #f8fafc; color: #0f172a; font-weight: 600; }}
        .pname {{ font-weight: 700; color: #005994; font-family: ui-monospace, SFMono-Regular, Consolas, monospace; white-space: nowrap; }}
        @media (max-width: 540px) {{ .pname {{ white-space: normal; word-break: break-word; }} }}
        .bank-tags code {{ display: inline-block; margin: 0 5px 5px 0; }}
        .site-footer {{ margin-top: 24px; padding-top: 18px; border-top: 1px solid #e2e8f0; display: flex; flex-wrap: wrap; gap: 10px 20px; align-items: center; justify-content: space-between; font-size: 12.5px; color: #64748b; }}
        .footer-links {{ display: flex; flex-wrap: wrap; gap: 14px; align-items: center; }}
        .footer-links a {{ color: #005994; text-decoration: none; font-weight: 600; }}
        .footer-links a:hover {{ text-decoration: underline; }}
        details.terms-box {{ margin-top: 12px; }}
        details.terms-box > summary {{ list-style: none; cursor: pointer; font-size: 12.5px; font-weight: 600; color: #475569; display: inline-flex; align-items: center; gap: 5px; user-select: none; }}
        details.terms-box > summary::-webkit-details-marker {{ display: none; }}
        details.terms-box > summary:hover {{ color: #005994; }}
        .terms-body {{ margin-top: 10px; padding: 14px 16px; background: #f8fafc; border: 1px solid #e2e8f0; border-radius: 10px; font-size: 12.5px; color: #475569; line-height: 1.6; }}
        .terms-body ul {{ margin: 0; padding-left: 0; list-style: none; }}
        .terms-body li {{ margin-bottom: 6px; }}
        .terms-body li:last-child {{ margin-bottom: 0; }}
    </style>
</head>
<body>
    <div class="shell">
        <header class="topbar">
            <div class="brand">
                <span class="brand-logo" aria-hidden="true">
                    <svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 36 36" width="36" height="36">
                        <defs><linearGradient id="vq-g" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="#005994"/><stop offset="1" stop-color="#0284c7"/></linearGradient></defs>
                        <rect width="36" height="36" rx="9" fill="url(#vq-g)"/>
                        <path d="M7 12V8.5A1.5 1.5 0 0 1 8.5 7H12M24 7h3.5A1.5 1.5 0 0 1 29 8.5V12M7 24v3.5A1.5 1.5 0 0 0 8.5 29H12M24 29h3.5a1.5 1.5 0 0 0 1.5-1.5V24" fill="none" stroke="#ffffff" stroke-opacity="0.55" stroke-width="2" stroke-linecap="round"/>
                        <path d="M13.5 13a4.2 4.5 0 1 0 0 9 4.2 4.5 0 1 0 0-9zm1.2 6.5l2.5 2.7M20.5 22v-9h3.2a2.5 2.5 0 0 1 0 5h-3.2m2.5 0l2.7 4" fill="none" stroke="#ffffff" stroke-width="2.3" stroke-linecap="round" stroke-linejoin="round"/>
                    </svg>
                </span>
                <div>
                    <div style="display:flex;align-items:center;gap:8px;flex-wrap:wrap;">
                        <h1 class="brand-title">ViQR</h1>
                        <span class="badge-247">NAPAS 24/7</span>
                    </div>
                    <p class="brand-sub">Tạo mã QR chuyển khoản ngân hàng chuẩn EMVCo · 76 ngân hàng Việt Nam · Miễn phí &amp; Zero-Logging</p>
                </div>
            </div>
            <button id="ai-copy-btn" class="btn btn-ai" type="button">🤖 Copy Prompt cho AI</button>
        </header>

        <main>
        <div class="studio">
            <div>
                <div class="form-grid">
                    <div class="field full">
                        <div class="lbl">
                            <label for="qb-bank">Ngân hàng thụ hưởng</label>
                            <label class="hint" style="cursor:pointer;display:inline-flex;align-items:center;gap:4px;">
                                <input type="checkbox" id="qb-only-247" checked style="accent-color:#005994;" /> Chuyển nhanh 24/7 ({transfer_cnt})
                            </label>
                        </div>
                        <div class="bank-box">
                            <input id="qb-filter" class="ctrl bank-search" type="text" placeholder="Tìm nhanh..." autocomplete="off" />
                            <select id="qb-bank" class="ctrl" style="flex:1;"></select>
                        </div>
                    </div>

                    <div class="field">
                        <div class="lbl">
                            <label for="qb-acc" id="qb-acc-lbl">Số tài khoản</label>
                            <select id="qb-svc" class="seg-inline">
                                <option value="account">Số TK</option>
                                <option value="card">Số thẻ</option>
                            </select>
                        </div>
                        <input id="qb-acc" class="ctrl" type="text" value="0123456789" placeholder="Nhập số tài khoản..." autocomplete="off" />
                    </div>

                    <div class="field">
                        <div class="lbl">
                            <label for="qb-amt">Số tiền (VNĐ)</label>
                            <span class="hint">Để trống = QR Tĩnh</span>
                        </div>
                        <input id="qb-amt" class="ctrl" type="text" inputmode="numeric" value="50.000" placeholder="0" autocomplete="off" />
                        <div id="qb-amt-chips" class="chips"></div>
                    </div>

                    <div class="field full">
                        <div class="lbl">
                            <label for="qb-info">Nội dung chuyển khoản</label>
                            <span id="qb-info-cnt" class="hint">9/50</span>
                        </div>
                        <input id="qb-info" class="ctrl" type="text" value="SAMPLE123" placeholder="Không bắt buộc" autocomplete="off" />
                    </div>

                    <div class="toggles">
                        <label><input type="checkbox" id="qb-showinfo" /> Hiện thông tin TK dưới mã</label>
                        <label><input type="checkbox" id="qb-footer" checked /> Khung &amp; Logo</label>
                        <div class="fmt-group">
                            <select id="qb-type" class="seg-inline" style="height:28px;padding:0 8px;font-size:12px;">
                                <option value="svg" selected>SVG</option>
                                <option value="png">PNG</option>
                            </select>
                            <select id="qb-size" class="seg-inline" style="height:28px;padding:0 8px;font-size:12px;" title="Kích thước ảnh">
                                <option value="360" selected>360px</option>
                                <option value="400">400px</option>
                                <option value="500">500px</option>
                                <option value="700">700px</option>
                                <option value="1000">1000px</option>
                            </select>
                        </div>
                    </div>

                    <div id="qb-drawer" class="drawer">
                        <div class="field">
                            <label class="lbl" for="qb-holder">Tên chủ tài khoản</label>
                            <input id="qb-holder" class="ctrl" type="text" placeholder="VD: NGUYEN VAN A" autocomplete="off" />
                        </div>
                        <div class="field">
                            <label class="lbl" for="qb-store">Cửa hàng / Ghi chú phụ</label>
                            <input id="qb-store" class="ctrl" type="text" placeholder="VD: Cửa hàng Quận 1" autocomplete="off" />
                        </div>
                    </div>
                </div>

                <div class="link-bar">
                    <input id="qb-url" class="link-input" type="text" readonly title="Link ảnh QR trực tiếp" />
                    <div class="link-btns">
                        <button id="qb-btn-copy" class="btn btn-soft btn-sm" type="button">Copy Link</button>
                        <button id="qb-btn-copy-imgtag" class="btn btn-soft btn-sm" type="button">&lt;img&gt;</button>
                    </div>
                </div>
            </div>

            <div class="preview-pane">
                <div class="qr-frame">
                    <img id="qb-preview-img" src="{domain}/?bank=MB&amp;account_no=0123456789&amp;amount=50000&amp;addInfo=SAMPLE123" alt="Mã QR chuyển khoản ngân hàng chuẩn EMVCo NAPAS 24/7 từ ViQR" />
                </div>
                <div id="qb-err" class="err-box"></div>
                <div class="qr-actions">
                    <button id="qb-btn-download" class="btn btn-primary" type="button">⬇ Tải ảnh</button>
                    <button id="qb-btn-copy-pic" class="btn btn-soft" type="button">📋 Chép ảnh</button>
                </div>
            </div>
        </div>

        <section class="seo-grid" aria-label="Ưu điểm nổi bật của ViQR">
            <div class="seo-card">
                <h3>🏦 76 Ngân hàng &amp; Ví chuẩn EMVCo / NAPAS</h3>
                <p>Hỗ trợ Vietcombank, MBBank, Techcombank, BIDV, VietinBank, Agribank, ACB, VPBank, MoMo… kèm QR Tĩnh và QR Động có sẵn số tiền.</p>
            </div>
            <div class="seo-card">
                <h3>🖨️ Xuất SVG, PNG &amp; Bill nhiệt ESC/POS</h3>
                <p>Hiển thị SVG sắc nét, tải PNG chất lượng cao cho mobile/chat và xuất thẳng luồng in nhiệt <code>GS v 0</code> khổ 58mm / 80mm cho máy POS.</p>
            </div>
            <div class="seo-card">
                <h3>🔐 Ký URL HMAC-SHA256 chống giả mạo</h3>
                <p>Cấp khóa tự phục vụ qua <code>/keys</code> và ký sẵn link thanh toán qua <code>/sign</code> (<code>sig=</code>, <code>exp=</code>) để ngăn chỉnh sửa số tài khoản.</p>
            </div>
            <div class="seo-card">
                <h3>⚡ Tốc độ Edge &amp; Zero-Logging</h3>
                <p>Xử lý 100% tức thời trong bộ nhớ, không gọi API ngoài và không lưu trữ thông tin tài khoản hay lịch sử giao dịch người dùng.</p>
            </div>
        </section>

        <section class="faq-box" aria-label="Câu hỏi thường gặp">
            <h2>Câu hỏi thường gặp về ViQR</h2>
            <article class="faq-item">
                <h3>ViQR hỗ trợ những ngân hàng và ví điện tử nào?</h3>
                <p>ViQR hỗ trợ đầy đủ 76 ngân hàng và ví điện tử tại Việt Nam theo danh mục mã BIN chuẩn NAPAS (trong đó có {transfer_cnt} đơn vị hỗ trợ chuyển khoản nhanh 24/7), kèm API tra cứu <code>/banks</code>.</p>
            </article>
            <article class="faq-item">
                <h3>Tạo mã QR trên ViQR có mất phí hoặc lưu trữ thông tin tài khoản không?</h3>
                <p>ViQR hoàn toàn miễn phí và vận hành theo nguyên tắc Zero-Logging: mọi dữ liệu tạo QR đều được xử lý tức thời trong bộ nhớ và không lưu vào cơ sở dữ liệu.</p>
            </article>
            <article class="faq-item">
                <h3>Làm sao chống kẻ gian tự ý sửa số tài khoản hoặc số tiền trên link QR?</h3>
                <p>Bạn có thể dùng API <code>POST /keys</code> để nhận cặp khóa riêng và <code>POST /sign</code> để ký URL bằng HMAC-SHA256 kèm thời hạn (<code>ttl</code>/<code>exp</code>). Khi tham số bị chỉnh sửa, máy chủ chặn ngay với mã lỗi <code>403</code>.</p>
            </article>
            <article class="faq-item">
                <h3>ViQR có hỗ trợ máy in hóa đơn nhiệt POS không?</h3>
                <p>Có. Chỉ cần thêm tham số <code>type=escpos</code> (tùy chọn khổ giấy <code>paper=58</code> hoặc <code>80</code> mm, <code>cut=1|0</code>), hệ thống xuất thẳng luồng lệnh raster <code>GS v 0</code> hoặc chuỗi <code>escpos_base64</code> trong JSON.</p>
            </article>
        </section>
        </main>

        <details class="dev-docs">
            <summary>🛠️ Tài liệu tích hợp API cho Lập trình viên (GET · POST · ESC/POS · Ký URL · /banks · /parse)</summary>
            <div class="docs-body">
                <h3>1. Nhúng ảnh QR trực tiếp qua URL (GET)</h3>
                <pre><code>&lt;img src="{domain}/?bank=MB&amp;acc=0123456789&amp;amount=50000&amp;des=DON1024&amp;type=svg" alt="QR" /&gt;</code></pre>
                <p style="font-size:12.5px;color:#64748b;">Lưu ý: Mặc định API trả về <code>type=svg</code> (<code>size=360</code>). Khi ghép chuỗi động trong code, bọc các giá trị văn bản qua <code>encodeURIComponent()</code> để bảo toàn ký tự <code>#</code>, <code>&amp;</code>, <code>+</code>.</p>

                <div class="table-wrap">
                <table>
                    <tr><th>Tham số</th><th>Bắt buộc</th><th>Mô tả</th></tr>
                    <tr><td class="pname">bank / bin</td><td><b>Có</b></td><td>Mã ngân hàng (<code>MB</code>, <code>VCB</code>, <code>ACB</code>...), tên ngắn hoặc mã BIN 6 số.</td></tr>
                    <tr><td class="pname">account_no / acc</td><td><b>Có</b></td><td>Số tài khoản (3–25 ký tự) hoặc số thẻ ATM (15–19 chữ số khi <code>service=card</code>).</td></tr>
                    <tr><td class="pname">amount</td><td>Không</td><td>Số tiền VNĐ nguyên dương (1–13 chữ số). Bỏ trống để tạo QR Tĩnh.</td></tr>
                    <tr><td class="pname">info / addInfo / des</td><td>Không</td><td>Nội dung chuyển khoản (tối đa <code>50</code> ký tự chuẩn hóa, mở rộng tới <code>95</code> qua <code>max_info_len</code>).</td></tr>
                    <tr><td class="pname">bill_no / ref / service</td><td>Không</td><td><code>bill_no</code>, <code>ref</code> (tối đa 25 ký tự) và <code>service</code>: <code>account</code> (mặc định) | <code>card</code>.</td></tr>
                    <tr><td class="pname">show_info / holder / store</td><td>Không</td><td>Bật <code>show_info=1</code> để in Tên chủ TK (<code>account_name</code>/<code>holder</code>) &amp; điểm thu (<code>store</code>/<code>shop</code>) dưới footer.</td></tr>
                    <tr><td class="pname">type / size / ecl / footer</td><td>Không</td><td><code>type</code>: <code>svg</code> | <code>png</code> | <code>escpos</code>. <code>size</code>: <code>360</code> mặc định (<code>100..1200</code> PNG / <code>2000</code> SVG). <code>ecl</code>: <code>L|M|Q|H</code>. <code>footer</code>: <code>1|0</code>.</td></tr>
                    <tr><td class="pname">paper / cut</td><td>Không</td><td>Dùng khi <code>type=escpos</code>: khổ giấy <code>58</code> | <code>80</code> mm (mặc định <code>80</code>), <code>cut</code>: <code>1</code> | <code>0</code> tự cắt giấy (mặc định <code>1</code>).</td></tr>
                    <tr><td class="pname">sig / kid / exp</td><td>Không</td><td>Chữ ký HMAC-SHA256 chống sửa tham số thanh toán trên URL (<code>kid</code> định danh khóa, <code>exp</code> Unix timestamp hết hạn).</td></tr>
                    <tr><td class="pname">format</td><td>Không</td><td><code>image</code> (mặc định GET; trả binary <code>.bin</code> nếu <code>type=escpos</code>) hoặc <code>json</code> (mặc định POST; kèm <code>escpos_base64</code> nếu <code>type=escpos</code>).</td></tr>
                </table>
                </div>

                <h3>2. Tạo chuỗi dữ liệu EMVCo qua JSON (<code>POST /</code>)</h3>
                <p style="font-size:12.5px;color:#64748b;">Yêu cầu header <code>Content-Type: application/json</code>. <b>Lưu ý:</b> trường <code>account_no</code> / <code>acc</code> bắt buộc phải là chuỗi (<code>string</code>) để không mất số <code>0</code> đầu hoặc sai số thẻ dài.</p>
                <pre><code>POST {domain}/
Content-Type: application/json

{{
  "bank": "MB",
  "account_no": "0123456789",
  "account_name": "NGUYEN VAN A",
  "amount": 50000,
  "info": "Don #1024"
}}

// Phản hồi 200 OK:
{{
  "code": "00",
  "data": {{
    "qr_string": "00020101021238540010A000000727...",
    "bank_bin": "970422",
    "bank_code": "MB",
    "bank_name": "MBBank",
    "transfer_supported": true,
    "account_no": "0123456789",
    "account_name": "NGUYEN VAN A",
    "amount": 50000,
    "info": "Don #1024",
    "qr_type": "DYNAMIC",
    "service_code": "QRIBFTTA"
  }}
}}</code></pre>

                <h3>3. Xuất dữ liệu in bill nhiệt chuẩn ESC/POS (<code>type=escpos</code>)</h3>
                <p style="font-size:12.5px;color:#64748b;">Tạo sẵn luồng lệnh <code>ESC @</code> + <code>GS v 0</code> (Raster Bit Image căn giữa) + thông tin ASCII không dấu + lệnh cắt giấy <code>GS V 66 0</code> cho khổ <code>58mm</code> (384 dots / 32 cột) hoặc <code>80mm</code> (576 dots / 48 cột).</p>
                <pre><code>// Cách A: Tải thẳng luồng binary (.bin, application/octet-stream) đẩy ra máy in LAN/USB
GET {domain}/?bank=MB&amp;acc=0123456789&amp;amount=50000&amp;info=Don%201024&amp;store=Shop%20Q1&amp;type=escpos&amp;paper=80&amp;cut=1

// Cách B: Lấy chuỗi Base64 trong JSON cho WebUSB / WebSerial / Bluetooth POS
POST {domain}/
{{ "bank": "MB", "acc": "0123456789", "amount": 50000, "info": "Don 1024", "type": "escpos", "paper": 58, "cut": 0 }}
// -&gt; Trả thêm trường "escpos_base64": "G0AbYQ..." trong data</code></pre>

                <h3>4. Ký URL bảo mật HMAC-SHA256 chống sửa tài khoản (<code>/keys</code> &amp; <code>/sign</code>)</h3>
                <p style="font-size:12.5px;color:#64748b;">Dùng khi bạn muốn nhúng link/ảnh QR ra phía client mà vẫn đảm bảo khách hàng không thể sửa <code>acc</code>, <code>bank</code>, <code>amount</code> hay <code>info</code>. Khi tham số bị sửa, server chặn ngay với <code>403 qr.invalid_signature</code>; nếu quá hạn <code>exp</code> trả về <code>403 qr.signature_expired</code>.</p>
                <pre><code>// Bước 1 (tùy chọn nếu dùng chung server): Tự cấp cặp khóa riêng phi trạng thái
POST {domain}/keys
// -&gt; {{ "code": "00", "data": {{ "kid": "viqr_...", "secret": "...", "algorithm": "HMAC-SHA256" }} }}

// Bước 2: Ký URL thanh toán (hỗ trợ ttl tính bằng giây hoặc exp Unix timestamp, hoặc truyền secret riêng)
POST {domain}/sign
Content-Type: application/json

{{
  "bank": "MB",
  "acc": "0123456789",
  "amount": 50000,
  "info": "Don 1024",
  "kid": "viqr_...",
  "ttl": 900
}}

// -&gt; Phản hồi 200 OK:
{{
  "code": "00",
  "data": {{
    "signed_url": "{domain}/?bank=MB&amp;acc=0123456789&amp;amount=50000&amp;info=Don%201024&amp;kid=viqr_...&amp;exp=1796900000&amp;sig=...",
    "query": "bank=MB&amp;acc=0123456789&amp;...",
    "sig": "...",
    "kid": "viqr_...",
    "exp": 1796900000
  }}
}}

// Cách tự ký offline tại Backend của bạn (không cần gọi POST /sign mỗi đơn):
// canonical = "b=&lt;BIN&gt;&amp;a=&lt;ACC&gt;&amp;s=&lt;QRIBFTTA|QRIBFTTC&gt;&amp;m=&lt;AMOUNT&gt;&amp;d=&lt;INFO&gt;&amp;bl=&lt;BILL&gt;&amp;rf=&lt;REF&gt;&amp;an=&lt;NAME&gt;&amp;st=&lt;STORE&gt;&amp;exp=&lt;EXP&gt;"
// sig = Base64URL_NoPadding(HMAC_SHA256(secret, canonical))</code></pre>

                <h3>5. Tra cứu 76 ngân hàng (<code>/banks</code>) &amp; Giải mã 2 chiều (<code>/parse</code>)</h3>
                <pre><code>// Lọc 48 ngân hàng chuyển nhanh 24/7 hoặc tìm theo bí danh (VTB, AGR, OceanBank...)
GET {domain}/banks?transfer=1
GET {domain}/banks?q=techcombank
GET {domain}/banks/MB

// Giải mã &amp; kiểm tra chữ ký CRC16 của chuỗi EMVCo bất kỳ (hỗ trợ GET &amp; POST)
POST {domain}/parse
{{ "qr": "00020101021238540010A000000727...", "strict_crc": true }}
// -&gt; {{ "code": "00", "data": {{ "valid": true, "bank_bin": "970422", "bank_code": "MB", "account_no": "0123456789", "amount": 50000, ... }} }}</code></pre>

                <div class="bank-tags" style="margin-top:10px;">
                    {bank_tags_html}
                    <a href="{domain}/banks" style="font-size:12.5px;color:#005994;font-weight:600;margin-left:6px;">Xem JSON 76 ngân hàng &rarr;</a>
                </div>
            </div>
        </details>

        <footer class="site-footer">
            <div>
                <span>© ViQR · Hỗ trợ miễn phí chuẩn chuyển khoản nhanh 24/7</span>
            </div>
            <div class="footer-links">
                <a href="mailto:{contact_email}">✉ {contact_email}</a>
            </div>
        </footer>

        <details class="terms-box">
            <summary>📜 Điều khoản sử dụng &amp; Chính sách bảo mật</summary>
            <div class="terms-body">
                <ul>
                    <li><strong>1. Miễn trừ trách nhiệm:</strong> ViQR là công cụ kỹ thuật hỗ trợ tạo và giải mã hình ảnh QR theo chuẩn EMVCo/NAPAS 247, <strong>không phải</strong> ngân hàng hay tổ chức trung gian thanh toán. Người dùng có trách nhiệm tự kiểm tra lại chính xác tên ngân hàng, số tài khoản, số tiền và nội dung trên ứng dụng ngân hàng trước khi xác nhận chuyển tiền.</li>
                    <li><strong>2. Quyền riêng tư (Zero-Logging):</strong> Toàn bộ quá trình tạo mã QR được xử lý trực tiếp trong bộ nhớ tức thời; hệ thống không lưu trữ thông tin tài khoản ngân hàng, số tiền hay lịch sử giao dịch của người dùng vào cơ sở dữ liệu.</li>
                    <li><strong>3. Sử dụng hợp pháp &amp; Chống lạm dụng:</strong> Nghiêm cấm sử dụng dịch vụ vào mục đích lừa đảo, giả mạo, phát tán liên kết độc hại hoặc spam lưu lượng tự động. Hệ thống áp dụng giới hạn tần suất (Rate Limit) để bảo vệ tài nguyên chung cho cộng đồng.</li>
                    <li><strong>4. Liên hệ &amp; Báo lỗi:</strong> Mọi góp ý, báo lỗi hoặc yêu cầu hỗ trợ kỹ thuật vui lòng liên hệ qua Email <a href="mailto:{contact_email}" style="color:#005994;">{contact_email}</a>.</li>
                </ul>
            </div>
        </details>
    </div>

    <script>
        const DOMAIN = {domain_json};
        const BANKS = {banks_json};

        const $ = (id) => document.getElementById(id);
        const elFilter = $('qb-filter');
        const elBank = $('qb-bank');
        const elOnly247 = $('qb-only-247');
        const elSvc = $('qb-svc');
        const elAccLbl = $('qb-acc-lbl');
        const elAcc = $('qb-acc');
        const elAmt = $('qb-amt');
        const elChips = $('qb-amt-chips');
        const elInfo = $('qb-info');
        const elInfoCnt = $('qb-info-cnt');
        const elShowInfo = $('qb-showinfo');
        const elFooter = $('qb-footer');
        const elType = $('qb-type');
        const elSize = $('qb-size');
        const elDrawer = $('qb-drawer');
        const elHolder = $('qb-holder');
        const elStore = $('qb-store');
        const elUrl = $('qb-url');
        const elImg = $('qb-preview-img');
        const elErr = $('qb-err');

        function stripViet(s) {{
            return (s || '').replace(/đ/g, 'd').replace(/Đ/g, 'D')
                .normalize('NFD').replace(/[\u0300-\u036f]/g, '');
        }}

        function normEmvLen(s) {{
            return stripViet(s).replace(/[^\x20-\x7E]/g, '').replace(/\s+/g, ' ').trim().length;
        }}

        function rawDigits(s) {{
            return (s || '').replace(/\D+/g, '').replace(/^0+/, '');
        }}

        function fmtDots(digits) {{
            return digits.replace(/\B(?=(\d{{3}})+(?!\d))/g, '.');
        }}

        function renderAmountChips(digits) {{
            elChips.innerHTML = '';
            const n = Number(digits || '0');
            let list = [];
            if (digits.length >= 1 && digits.length <= 4 && n > 0) {{
                for (const mul of [1000, 10000, 100000]) {{
                    const val = String(n * mul);
                    if (val.length <= 10) list.push(val);
                }}
            }}
            for (const val of list) {{
                const b = document.createElement('button');
                b.type = 'button';
                b.className = 'chip';
                b.textContent = fmtDots(val) + ' đ';
                b.addEventListener('click', () => {{
                    elAmt.value = fmtDots(val);
                    elChips.innerHTML = '';
                    sync(true);
                }});
                elChips.appendChild(b);
            }}
        }}

        function populateBanks() {{
            const prev = elBank.value || 'MB';
            const only247 = elOnly247.checked;
            const kw = stripViet(elFilter.value).toUpperCase().trim();
            elBank.innerHTML = '';
            let matchedPrev = false;
            for (const b of BANKS) {{
                if (only247 && !b.t) continue;
                if (kw) {{
                    const hay = (b.c + ' ' + b.s + ' ' + b.b + ' ' + stripViet(b.n)).toUpperCase();
                    if (!hay.includes(kw)) continue;
                }}
                const opt = document.createElement('option');
                opt.value = b.c;
                opt.textContent = b.c + ' — ' + b.s;
                if (b.c === prev) {{ opt.selected = true; matchedPrev = true; }}
                elBank.appendChild(opt);
            }}
            if (!matchedPrev && elBank.options.length > 0) elBank.selectedIndex = 0;
        }}

        function buildUrl(forceType) {{
            const p = [];
            const add = (k, v) => {{
                if (v !== undefined && v !== null && String(v).trim() !== '') {{
                    p.push(k + '=' + encodeURIComponent(String(v).trim()));
                }}
            }};
            add('bank', elBank.value);
            add('acc', elAcc.value);
            if (elSvc.value === 'card') add('service', 'card');
            const amt = rawDigits(elAmt.value);
            if (amt) add('amount', amt);
            add('des', elInfo.value);
            const tp = forceType || elType.value;
            if (tp === 'png') add('type', 'png');
            if (elSize.value !== '360') add('size', elSize.value);
            if (!elFooter.checked) add('footer', '0');
            if (elShowInfo.checked) {{
                add('show_info', '1');
                add('holder', elHolder.value);
                add('store', elStore.value);
            }}
            return DOMAIN + '/?' + p.join('&');
        }}

        let timer = null;
        let currentValid = true;

        function sync(immediate) {{
            elDrawer.classList.toggle('open', elShowInfo.checked);
            elAccLbl.textContent = elSvc.value === 'card' ? 'Số thẻ ATM (15–19 số)' : 'Số tài khoản';

            const len = normEmvLen(elInfo.value);
            elInfoCnt.textContent = len + '/50';
            elInfoCnt.style.color = len > 50 ? '#dc2626' : '#64748b';

            const url = buildUrl();
            elUrl.value = url;

            clearTimeout(timer);
            if (!elAcc.value.trim() || !elBank.value) return;
            if (immediate) refreshPreview(url);
            else timer = setTimeout(() => refreshPreview(url), 320);
        }}

        function refreshPreview(url) {{
            if (elImg.getAttribute('data-src') === url) return;
            elImg.setAttribute('data-src', url);
            elImg.classList.add('loading');
            elErr.style.display = 'none';
            elImg.src = url;
        }}

        elImg.addEventListener('load', () => {{
            currentValid = true;
            elImg.classList.remove('loading');
            elErr.style.display = 'none';
        }});

        elImg.addEventListener('error', async () => {{
            currentValid = false;
            elImg.classList.remove('loading');
            try {{
                const r = await fetch(elUrl.value);
                const j = await r.json();
                elErr.textContent = j.desc || 'Thông tin chưa hợp lệ.';
            }} catch {{
                elErr.textContent = 'Thông tin nhập chưa hợp lệ.';
            }}
            elErr.style.display = 'block';
        }});

        function flashBtn(btn, label) {{
            const orig = btn.getAttribute('data-orig') || btn.textContent;
            btn.setAttribute('data-orig', orig);
            btn.textContent = label;
            setTimeout(() => {{ btn.textContent = orig; }}, 1600);
        }}

        async function copyString(str, btn, okLabel) {{
            try {{
                await navigator.clipboard.writeText(str);
                flashBtn(btn, okLabel);
            }} catch {{
                const ta = document.createElement('textarea');
                ta.value = str;
                ta.style.position = 'fixed';
                ta.style.opacity = '0';
                document.body.appendChild(ta);
                ta.select();
                document.execCommand('copy');
                document.body.removeChild(ta);
                flashBtn(btn, okLabel);
            }}
        }}

        $('qb-btn-download').addEventListener('click', async (e) => {{
            const btn = e.currentTarget;
            if (!elAcc.value.trim() || !currentValid) return;
            const tp = 'png';
            const url = buildUrl(tp);
            const bankCode = (elBank.value || 'QR').replace(/[^A-Za-z0-9_-]/g, '');
            const accClean = elAcc.value.trim().replace(/[^A-Za-z0-9]/g, '');
            const fname = 'qr-' + bankCode + '-' + accClean + '.' + tp;
            try {{
                btn.textContent = '⏳ Đang tải...';
                const res = await fetch(url);
                if (!res.ok) throw new Error('bad');
                const blob = await res.blob();
                const objUrl = URL.createObjectURL(blob);
                const a = document.createElement('a');
                a.href = objUrl;
                a.download = fname;
                document.body.appendChild(a);
                a.click();
                document.body.removeChild(a);
                setTimeout(() => URL.revokeObjectURL(objUrl), 5000);
                flashBtn(btn, '✓ Đã tải về');
            }} catch {{
                flashBtn(btn, '⚠ Lỗi tải');
            }}
        }});

        $('qb-btn-copy-pic').addEventListener('click', async (e) => {{
            const btn = e.currentTarget;
            if (!elAcc.value.trim() || !currentValid) return;
            try {{
                if (!navigator.clipboard || !window.ClipboardItem) throw new Error('unsupported');
                const pngUrl = buildUrl('png');
                const res = await fetch(pngUrl);
                if (!res.ok) throw new Error('bad');
                const blob = await res.blob();
                await navigator.clipboard.write([new ClipboardItem({{ 'image/png': blob }})]);
                flashBtn(btn, '✓ Đã chép ảnh');
            }} catch {{
                await copyString(elUrl.value, btn, '✓ Đã chép Link');
            }}
        }});

        $('qb-btn-copy').addEventListener('click', (e) => copyString(elUrl.value, e.currentTarget, '✓ Đã chép'));
        $('qb-btn-copy-imgtag').addEventListener('click', (e) => {{
            const esc = elUrl.value.replace(/&/g, '&amp;').replace(/"/g, '&quot;');
            copyString('<img src="' + esc + '" alt="QR" />', e.currentTarget, '✓ Đã chép');
        }});

        elAmt.addEventListener('input', () => {{
            const digits = rawDigits(elAmt.value).slice(0, 13);
            elAmt.value = digits ? fmtDots(digits) : '';
            renderAmountChips(digits);
            sync(false);
        }});

        elFilter.addEventListener('input', () => {{ populateBanks(); sync(true); }});
        elOnly247.addEventListener('change', () => {{ populateBanks(); sync(true); }});
        for (const el of [elBank, elSvc, elShowInfo, elFooter, elType, elSize]) {{
            el.addEventListener('change', () => sync(true));
        }}
        for (const el of [elAcc, elInfo, elHolder, elStore]) {{
            el.addEventListener('input', () => sync(false));
        }}

        $('ai-copy-btn').addEventListener('click', (e) => {{
            const promptText = `Tôi đang sử dụng ViQR API tự chủ 100% tại địa chỉ: ${{DOMAIN}}
API tạo và giải mã QR chuyển khoản nhanh 24/7 chuẩn EMVCo (76 ngân hàng Việt Nam, kết xuất SVG, 8-bit PNG & in bill nhiệt ESC/POS trực tiếp, hỗ trợ ký URL HMAC-SHA256, kiểm tra tham số nghiêm ngặt).

1. GET ảnh QR trực tiếp (luôn dùng encodeURIComponent cho các giá trị văn bản):
   - URL: ${{DOMAIN}}/?bank=MB&acc=SO_TK&amount=SO_TIEN&des=${{encodeURIComponent('Đơn #1024')}}&type=svg
   - Định dạng ảnh: type=svg (mặc định) | type=png (size 100..1200) | footer=1|0
   - Hiện chi tiết tài khoản dưới footer: thêm &show_info=1&holder=TEN_CHU_TK&store=TEN_CUA_HANG
   - Chuyển qua thẻ ATM: thêm &service=card | Lấy JSON thay ảnh: thêm &format=json

2. In bill nhiệt ESC/POS (đẩy thẳng ra máy in hóa đơn 58mm / 80mm):
   - Binary (.bin, GS v 0): GET ${{DOMAIN}}/?bank=MB&acc=SO_TK&amount=SO_TIEN&type=escpos&paper=80&cut=1 (paper=58|80, cut=1|0)
   - Lấy Base64 trong JSON (cho WebUSB / WebSerial / Bluetooth POS): thêm &format=json (trả về data.escpos_base64)

3. Ký URL bảo mật HMAC-SHA256 (chống sửa số tài khoản / số tiền trên URL):
   - Bước 1 (tùy chọn, lấy cặp khóa riêng): POST ${{DOMAIN}}/keys -> trả về {{ kid, secret }}
   - Bước 2 (tạo URL đã ký): POST ${{DOMAIN}}/sign với JSON {{ "bank": "MB", "acc": "SO_TK", "amount": 50000, "info": "Don 1024", "kid": "...", "ttl": 900 }} -> trả về data.signed_url (gắn sẵn &kid=...&exp=...&sig=...)
   - Khi khách mở URL đã ký, server tự xác thực trước khi trả ảnh (sửa tham số -> 403 qr.invalid_signature; hết hạn -> 403 qr.signature_expired).

4. POST tạo chuỗi EMVCo JSON (Content-Type: application/json, account_no bắt buộc là string):
   - URL: ${{DOMAIN}}/
   - Body: {{ "bank": "MB", "account_no": "0123456789", "amount": 50000, "info": "Đơn #1024 & ship 10%" }}

5. Tiện ích:
   - Danh sách ngân hàng: GET ${{DOMAIN}}/banks?transfer=1 (lọc {transfer_cnt} ngân hàng chuyển nhanh 24/7; tìm kiếm &q=...)
   - Giải mã chuỗi QR: GET ${{DOMAIN}}/parse?qr=CHUOI_EMVCO`;
            copyString(promptText, e.currentTarget, '✓ Đã chép Prompt');
        }});

        populateBanks();
        sync(false);
    </script>
</body>
</html>"###,
        domain = domain,
        contact_email = contact_email,
        transfer_cnt = transfer_cnt,
        bank_tags_html = bank_tags_html,
        seo_title = seo_title,
        seo_desc = seo_desc,
        robots_content = robots_content,
        canonical_home = canonical_home,
        og_image_escaped = og_image_escaped,
        json_ld = json_ld,
        domain_json = serde_json::to_string(domain).unwrap_or_else(|_| "\"\"".to_string()),
        banks_json = banks_json,
    )
}
