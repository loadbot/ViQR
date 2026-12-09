# ViQR Worker — Cloudflare Edge QR Payment Service

![Runtime](https://img.shields.io/badge/runtime-Cloudflare%20Workers%20%7C%20Node%20%3E%3D%2020-F38020.svg)
![Dependencies](https://img.shields.io/badge/dependencies-0-brightgreen.svg)
![License](https://img.shields.io/badge/license-MIT-blue.svg)

Phiên bản **Cloudflare Workers** thuần JavaScript ESM (0 dependencies ngoài) của **ViQR** — tạo & giải mã QR chuyển khoản nhanh 24/7 chuẩn **EMVCo / NAPAS**, kết xuất ảnh **SVG / PNG** có khung & logo ngân hàng, xuất **bill nhiệt ESC/POS**, và **ký URL HMAC-SHA256** ngay tại Edge.

---

## Tính năng nổi bật

- **100% Zero External Dependencies:** Không gọi `fetch()` ra API/CDN ngoài, không dùng native addon (`canvas`, `sharp`, `Buffer`). Sử dụng hoàn toàn Web Standard APIs (`CompressionStream`, `DecompressionStream`, `crypto.subtle`, `caches.default`).
- **Tài sản nhúng sẵn Offline:** Bao gồm danh mục 76 ngân hàng (`BANK_SEARCH_INDEX` + lọc 3 trạng thái `?transfer=1|0`), logo `napas 247` + 76 logo ngân hàng 2x Retina và bộ font tiếng Việt nén Zlib 4-bit alpha (`UI_FONT_ATLAS`).
- **Hiệu năng đạt chuẩn Cloudflare Free (`< 10ms` CPU):**
  - Ảnh QR mặc định `360px` (`SVG` ~0.3 ms, `PNG` ~0.7 ms cho QR thuần, ~4 ms cho PNG `show_info=1` với bảng màu 8-bit Indexed + LUT 15-bit + SDF anti-aliasing).
  - Tích hợp **Singleflight** (gộp các yêu cầu vẽ ảnh trùng nhau đồng thời) và **Canonical Edge Cache** (`ETag` + hỗ trợ `Weak ETag` `304 Not Modified`).
- **In bill nhiệt ESC/POS (`type=escpos`):** Tạo luồng lệnh `ESC @` + `GS v 0` (58mm/80mm) + thông tin ASCII + `GS V 66 0` (`cut=1|0`), trả về file binary `.bin` hoặc `escpos_base64` trong JSON.
- **Ký URL bảo mật `HMAC-SHA256` (`POST /keys`, `POST /sign`):** Ngăn chỉnh sửa `acc` / `bank` / `amount` / `info` trên đường dẫn thanh toán bằng chữ ký Web Crypto + kiểm tra thời hạn `exp`.
- **Anti-Spam & Bảo vệ cộng đồng:** Strict Schema Whitelist, chặn phishing 2 lớp, cắt luồng stream `POST` tại `16 KB` (`413`), Rate Limit chuẩn hóa IPv6 `/64` (`60` điểm/phút/IP, tối đa `8` STK khác nhau/phút, phạt `3đ` cho lỗi `4xx`, miễn điểm cho `Cache HIT` & `304`).
- **Web Studio & Technical SEO:** Giao diện tạo nhanh QR (preview SVG, tải/chép ngầm PNG), nút `Copy Prompt cho AI`, cùng `/robots.txt`, `/sitemap.xml`, `/favicon.svg`, Open Graph, Twitter Card và JSON-LD (`WebApplication` + `FAQPage`).

---

## Thành phần mã nguồn

- `worker.js` — HTTP Router, Strict Schema Validator, `ViqrError`, EMVCo Builder/Parser, Web Crypto HMAC Signing, Rate Limiter, Canonical Edge Cache & Web Studio HTML.
- `qrcode.js` — Bộ mã hóa QR (ISO/IEC 18004 đa phân đoạn Numeric/Alphanumeric/UTF-8 Byte) và kết xuất SVG, PNG (1-bit & 8-bit Indexed SDF), ESC/POS (`GS v 0`).
- `logos.js` — Dữ liệu nhúng offline logo `napas 247`, 76 logo ngân hàng thành viên và font tiếng Việt tiếng Việt Regular/Bold.

---

## Triển khai lên Cloudflare Workers

### Cách 1: Dùng Wrangler CLI
```bash
# Tạo file wrangler.toml (hoặc cấu hình trong project Cloudflare) trỏ main = "worker.js"
npx wrangler deploy worker.js --name viqr-worker

# (Tùy chọn) Bật tính năng ký URL bảo mật /keys, /sign, sig=
openssl rand -hex 32
npx wrangler secret put QR_SIGNING_SECRET
```

### Cách 2: Upload trực tiếp trên Cloudflare Dashboard
1. Tạo Worker mới trên Cloudflare Dashboard.
2. Upload cả 3 file `worker.js`, `qrcode.js`, `logos.js` vào Worker (chọn `worker.js` làm entry module).
3. *(Tùy chọn)* Trong **Settings -> Variables and Secrets**, thêm Secret `QR_SIGNING_SECRET`.

### Biến môi trường hỗ trợ (tất cả đều tùy chọn)

| Biến | Mặc định | Mô tả |
| :--- | :--- | :--- |
| `QR_SIGNING_SECRET` | *(Trống)* | Chuỗi bí mật (khuyến nghị 64 ký tự hex) để kích hoạt `POST /keys`, `POST /sign` và xác thực `sig=`. |
| `REQUIRE_SIGNATURE` | `false` | Đặt `true` nếu muốn **bắt buộc** mọi yêu cầu tạo QR đều phải có chữ ký `sig=` hợp lệ. |
| `CANONICAL_ORIGIN` | Tự động theo domain | Ghi đè URL canonical SEO (tùy chọn khi bạn chạy nhiều domain và muốn dồn về 1 domain chính). |
| `SEO_NOINDEX` | Tự động | Đặt `true` để gắn `noindex, follow` (mặc định `true` trên `*.workers.dev`, `false` trên domain riêng). |

---

## Tài liệu API nhanh

### 1. Tạo ảnh QR qua URL (`GET /`)
```html
<img src="https://domain-cua-ban/?bank=MB&acc=0123456789&amount=50000&des=DON1024" alt="QR" />
```
- **Các tham số chính:** `bank` (hoặc `bin`), `account_no` (`acc`), `amount`, `info` (`addInfo`, `des`), `service` (`account` \| `card`), `bill_no`, `ref`, `show_info` (`1`\|`0`), `holder` (`account_name`), `store` (`shop`), `footer` (`1`\|`0`), `type` (`svg` \| `png` \| `escpos`), `size` (mặc định `360`; `100..2000` SVG, `100..1200` PNG), `ecl` (`L`\|`M`\|`Q`\|`H`), `paper` (`58`\|`80`), `cut` (`1`\|`0`), `sig`, `kid`, `exp`, `format` (`image` \| `json`).

### 2. Tạo chuỗi EMVCo qua JSON (`POST /`)
```bash
curl -X POST https://domain-cua-ban/ \
  -H "Content-Type: application/json" \
  -d '{"bank":"MB","account_no":"0123456789","account_name":"NGUYEN VAN A","amount":50000,"info":"Don #1024"}'
```
*(Lưu ý: `account_no` bắt buộc truyền kiểu `string`).*

### 3. In bill nhiệt ESC/POS (`type=escpos`)
```bash
# Tải binary .bin (application/octet-stream) cho máy in 80mm, tự cắt giấy
curl -o bill.bin "https://domain-cua-ban/?bank=MB&acc=0123456789&amount=50000&info=Don%201024&type=escpos&paper=80&cut=1"

# Hoặc lấy Base64 qua JSON cho máy in Bluetooth/WebUSB 58mm
curl -X POST https://domain-cua-ban/ -H "Content-Type: application/json" \
  -d '{"bank":"MB","acc":"0123456789","amount":50000,"type":"escpos","paper":58,"cut":0}'
```

### 4. Ký URL bảo mật `HMAC-SHA256` (`/keys` & `/sign`)
```bash
# 1. Lấy cặp khóa riêng phi trạng thái (tùy chọn)
curl -X POST https://domain-cua-ban/keys

# 2. Ký sẵn URL thanh toán chống sửa đổi (hết hạn sau 900 giây)
curl -X POST https://domain-cua-ban/sign \
  -H "Content-Type: application/json" \
  -d '{"bank":"MB","acc":"0123456789","amount":50000,"info":"Don 1024","kid":"...","ttl":900}'
```
Công thức tự ký offline:
```text
canonical = "b=<BIN>&a=<ACC>&s=<QRIBFTTA|QRIBFTTC>&m=<AMOUNT>&d=<INFO>&bl=<BILL>&rf=<REF>&an=<NAME>&st=<STORE>&exp=<EXP>"
sig       = Base64URL_NoPadding(HMAC_SHA256(secret, canonical))
```

### 5. Tiện ích khác
- `GET /banks?transfer=1` (lọc 48 ngân hàng 24/7) | `?transfer=0` (28 ngân hàng còn lại) | `?q=vtb` (tìm kiếm) | `GET /banks/MB`
- `GET /parse?qr=000201...` hoặc `POST /parse` với `{"qr":"000201...","strict_crc":true}`
- `GET /health`, `GET /robots.txt`, `GET /sitemap.xml`, `GET /favicon.svg`

---

## Mã lỗi chuẩn (Fail-Closed JSON)

| HTTP | Code | Ý nghĩa |
| :---: | :--- | :--- |
| `400` | `qr.missing_param` / `qr.unknown_param` / `qr.duplicate_param` | Thiếu tham số bắt buộc, sai tên tham số (kèm gợi ý) hoặc trùng bí danh. |
| `400` | `qr.invalid_bin` / `qr.bank_not_found` | Mã BIN khác 6 số hoặc ngân hàng không tồn tại trong danh mục NAPAS. |
| `400` | `qr.invalid_account` / `qr.invalid_amount` / `qr.invalid_description` | Sai định dạng STK/thẻ, số tiền hoặc nội dung quá dài/chứa liên kết cấm. |
| `400` | `qr.signing_not_configured` | Gọi `/keys`, `/sign` hoặc truyền `sig=` khi chưa cấu hình `QR_SIGNING_SECRET`. |
| `403` | `qr.invalid_signature` / `qr.signature_expired` | Chữ ký URL không hợp lệ (tham số bị sửa) hoặc link đã quá hạn `exp`. |
| `403` | `qr.forbidden_client` | `User-Agent` nằm trong danh sách chặn scanner bảo mật hoặc quá dài. |
| `413` | `qr.payload_too_large` | Body `POST` vượt quá `16 KB` (ngắt stream ngay). |
| `429` | `qr.rate_limited` | Vượt quá hạn mức điểm/phút hoặc quá `8` STK khác nhau/phút/IP (kèm header `Retry-After`). |

---

## Liên hệ & Giấy phép

- **Email mặc định trên giao diện Web:** `info@<domain-cua-ban>`
- **Giấy phép:** MIT License
