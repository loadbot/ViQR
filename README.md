# ViQR — Hệ thống tạo & giải mã QR chuyển khoản 24/7 (100% Độc lập)

![License](https://img.shields.io/badge/license-MIT-blue.svg)
![Zero External Dependencies](https://img.shields.io/badge/external%20API-0%20calls-brightgreen.svg)
![Banks](https://img.shields.io/badge/NAPAS%20banks-76%20(48%2024%2F7)-005994.svg)

**ViQR** là nền tảng tạo ảnh QR, chuỗi EMVCo/NAPAS 247, luồng in bill nhiệt ESC/POS và giải mã QR hai chiều chạy **100% độc lập (Zero External Dependencies)** — không gọi bất kỳ API, CDN hay thư viện dựng ảnh bên ngoài nào.

Dự án cung cấp **2 phiên bản tương đương 100% về nghiệp vụ, giao diện và API**:
- **`viqr-worker`**: Chạy trên **Cloudflare Workers** (`V8 Isolate` & `Node.js >= 20 ESM`), không cần `npm install`.
- **`viqr-rust`**: Chạy trên **VPS bằng Rust (`Axum` + `Tokio`)**, đóng gói container **`FROM scratch` (~7–8 MB)** đi kèm `cloudflared`.

---

## Tính năng nổi bật

- **100% Độc lập & Zero-Logging:** Toàn bộ quá trình tạo chuỗi EMVCo, tính `CRC16-CCITT`, dựng ma trận QR (ISO/IEC 18004 đa phân đoạn) và kết xuất ảnh đều xử lý tức thời trong bộ nhớ — không lưu thông tin tài khoản hay lịch sử giao dịch.
- **Tích hợp sẵn 76 ngân hàng & ví điện tử:** Hỗ trợ tìm kiếm theo mã, tên ngắn, bí danh (`?q=VTB`, `AGR`, tiếng Việt có dấu) và lọc 3 trạng thái chuyển nhanh 24/7 (`?transfer=1|0`).
- **Hỗ trợ cả Số Tài khoản & Số Thẻ ATM:** Tự động sinh `QRIBFTTA` (`service=account`) hoặc `QRIBFTTC` (`service=card`, 15–19 chữ số), cùng đầy đủ Tag `62` (`bill_no`, `ref`, `info`).
- **Kết xuất SVG & PNG chất lượng cao 100% Offline:**
  - Giao diện mặc định `size=360` tối ưu sẵn cho Mobile, Mobile App và khung chat (tùy chọn `100..2000px` cho SVG, `100..1200px` cho PNG).
  - Nhúng sẵn logo `napas 247`, 76 logo ngân hàng 2x Retina và bộ chữ tiếng Việt nén Zlib khử răng cưa SDF — bật hiển thị Tên chủ TK (`holder`), Số TK + Điểm thu (`store`), Số tiền, Nội dung CK bằng `show_info=1`.
- **In bill nhiệt chuẩn ESC/POS (`type=escpos`):**
  - Xuất trực tiếp luồng binary (`application/octet-stream`) hoặc chuỗi `escpos_base64` trong JSON dùng lệnh **Raster Bit Image `GS v 0`**, hỗ trợ khổ `58mm` (`384 dots` / 32 cột) và `80mm` (`576 dots` / 48 cột), kèm lệnh cắt giấy `GS V 66 0` (`cut=1|0`).
- **Ký URL bảo mật `HMAC-SHA256` chống sửa tài khoản (`/keys`, `/sign`):**
  - Hỗ trợ mô hình cộng đồng tự phục vụ phi trạng thái (không cần Database): tự lấy cặp `(kid, secret)` qua `POST /keys`, ký sẵn URL qua `POST /sign` (hoặc tự ký offline ở Backend) kèm thời hạn `ttl`/`exp`.
  - Xác thực chữ ký trước khi đọc Cache; chặn sửa đổi tham số (`403 qr.invalid_signature`) và link hết hạn (`403 qr.signature_expired`).
- **Bảo mật & Chống lạm dụng cộng đồng:** Strict Schema Whitelist (chặn param lạ/trùng bí danh kèm gợi ý Levenshtein), chặn phishing 2 lớp, giới hạn `POST` stream `16 KB` (`413`), chuẩn hóa Rate Limit theo IPv6 `/64` với trọng số CPU (`SVG`/`JSON`/`ESC/POS`=1đ, `PNG`=2–3đ, lỗi `4xx`=3đ), giới hạn tối đa `8` STK nhận tiền khác nhau/phút/IP, Singleflight & Canonical Cache (`ETag` / `304`).
- **Web Studio & Technical SEO:** Trang chủ tích hợp công cụ tạo nhanh link QR (xem trước SVG sắc nét, tải/chép PNG), nút `Copy Prompt cho AI`, cùng `robots.txt`, `sitemap.xml`, `favicon.svg`, Open Graph, Twitter Card và JSON-LD (`WebApplication` + `FAQPage`).

---

## Cấu trúc thư mục

```text
.
├── viqr-worker/          # Phiên bản Cloudflare Workers (Pure JS ESM, 0 dependencies)
│   ├── worker.js         # Router, Validator, EMVCo, Signing, Rate Limiter, Cache, Web Docs
│   ├── qrcode.js         # Tạo ma trận QR & Render SVG / PNG (1-bit & 8-bit SDF) / ESC/POS
│   ├── logos.js          # Dữ liệu nhúng 76 logo ngân hàng, napas 247 & bộ font tiếng Việt
│   └── README.md
├── viqr-rust/            # Phiên bản Rust VPS (Axum + Tokio + FROM scratch + cloudflared)
│   ├── src/              # Toàn bộ mã nguồn Rust tương đương 100%
│   ├── Cargo.toml
│   ├── Dockerfile
│   ├── docker-compose.yml
│   ├── .env.example
│   └── README.md
```

---

## Tài liệu tích hợp API nhanh

### 1. Tạo ảnh QR trực tiếp (`GET /`)
```html
<!-- Mặc định trả về SVG 360px -->
<img src="https://domain-cua-ban/?bank=MB&acc=0123456789&amount=50000&des=DON1024" alt="QR" />

<!-- Đầy đủ thông tin tài khoản dưới footer dạng PNG 500px -->
<img src="https://domain-cua-ban/?bank=MB&acc=0123456789&amount=50000&des=DON1024&show_info=1&holder=NGUYEN%20VAN%20A&store=Shop%20Q1&type=png&size=500" alt="QR" />
```

| Tham số | Bí danh | Bắt buộc | Mô tả |
| :--- | :--- | :---: | :--- |
| `bank` | `bank_bin`, `bankBin`, `bin` | **Có** | Mã ngân hàng (`MB`, `VCB`...), tên ngắn hoặc BIN 6 số. |
| `account_no` | `account`, `accountNo`, `acc` | **Có** | Số tài khoản (3–25 ký tự) hoặc số thẻ ATM (15–19 số khi `service=card`). |
| `amount` | — | Không | Số tiền VNĐ nguyên dương (1–13 chữ số). Bỏ trống để tạo QR Tĩnh. |
| `info` | `addInfo`, `description`, `des` | Không | Nội dung chuyển khoản (mặc định tối đa `50` ký tự chuẩn hóa, tới `95` qua `max_info_len`). |
| `service` | `service_type`, `serviceType` | Không | `account` (mặc định) hoặc `card` (chuyển qua số thẻ ATM). |
| `bill_no` | `billNumber` | Không | Số hóa đơn (Tag 62-01, tối đa 25 ký tự). |
| `ref` | `referenceLabel` | Không | Mã tham chiếu (Tag 62-05, tối đa 25 ký tự). |
| `account_name` | `accountName`, `holder` | Không | Tên chủ tài khoản (hiển thị khi `show_info=1` & trả về JSON). |
| `store` | `shop`, `store_label`, `storeLabel` | Không | Tên cửa hàng / điểm thu (tối đa 30 ký tự, hiển thị cùng Số TK khi `show_info=1`). |
| `show_info` | `showinfo`, `showInfo` | Không | `1` / `true` để hiện khối thông tin tài khoản bên dưới footer (mặc định `0`). |
| `footer` | — | Không | `1` (mặc định: khung 4 góc + logo) hoặc `0` (chỉ ma trận QR thuần). |
| `type` | `img_type` | Không | `svg` (mặc định), `png`, hoặc `escpos` (bill in nhiệt). |
| `size` | — | Không | Chiều rộng pixel: mặc định `360` (`100..2000` cho SVG, `100..1200` cho PNG). |
| `ecl` | — | Không | Mức sửa lỗi QR: `L`, `M` (mặc định), `Q`, `H`. |
| `paper` / `cut` | `paper_width` / `auto_cut` | Không | Khi `type=escpos`: khổ giấy `58` \| `80` mm (mặc định `80`), tự cắt giấy `1` \| `0` (mặc định `1`). |
| `sig` / `kid` / `exp` | `signature` / `key_id` / `expires` | Không | Chữ ký HMAC-SHA256 xác thực URL, khóa định danh và Unix timestamp hết hạn. |
| `format` | — | Không | `image` (mặc định `GET`) hoặc `json` (mặc định `POST`). |

### 2. Tạo chuỗi EMVCo qua JSON (`POST /`)
> **Lưu ý:** Trường `account_no` bắt buộc phải là chuỗi (`string`) để bảo toàn số `0` ở đầu và tránh sai số với số thẻ 16–19 chữ số.

```bash
curl -X POST https://domain-cua-ban/ \
  -H "Content-Type: application/json" \
  -d '{
    "bank": "MB",
    "account_no": "0123456789",
    "account_name": "NGUYEN VAN A",
    "amount": 50000,
    "info": "Don #1024"
  }'
```

### 3. In bill nhiệt chuẩn ESC/POS (`type=escpos`)
- **Luồng binary (`.bin`) cho máy in LAN/USB:**
  ```text
  GET https://domain-cua-ban/?bank=MB&acc=0123456789&amount=50000&info=Don%201024&store=Shop%20Q1&type=escpos&paper=80&cut=1
  ```
- **Lấy Base64 qua JSON cho WebUSB / WebSerial / Bluetooth POS:**
  ```bash
  curl -X POST https://domain-cua-ban/ \
    -H "Content-Type: application/json" \
    -d '{"bank":"MB","acc":"0123456789","amount":50000,"type":"escpos","paper":58,"cut":0}'
  # Trả về data.escpos_base64
  ```

### 4. Ký URL bảo mật `HMAC-SHA256` (`POST /keys` & `POST /sign`)
```bash
# Bước 1 (tùy chọn): Tự cấp cặp khóa (kid, secret) phi trạng thái
curl -X POST https://domain-cua-ban/keys

# Bước 2: Ký URL thanh toán (hỗ trợ ttl tính bằng giây hoặc exp Unix timestamp)
curl -X POST https://domain-cua-ban/sign \
  -H "Content-Type: application/json" \
  -d '{"bank":"MB","acc":"0123456789","amount":50000,"info":"Don 1024","kid":"...","ttl":900}'
```
Hoặc tự ký trực tiếp tại Backend của bạn (không cần gọi `/sign` mỗi đơn):
```text
canonical = "b=<BIN>&a=<ACC>&s=<QRIBFTTA|QRIBFTTC>&m=<AMOUNT>&d=<INFO>&bl=<BILL>&rf=<REF>&an=<NAME>&st=<STORE>&exp=<EXP>"
sig       = Base64URL_NoPadding(HMAC_SHA256(secret, canonical))
```

### 5. Tra cứu ngân hàng & Giải mã 2 chiều
- `GET /banks` — Toàn bộ 76 ngân hàng (`?transfer=1` lọc 48 ngân hàng 24/7; `?transfer=0` lọc 28 ngân hàng còn lại; `?q=từ_khóa`).
- `GET /banks/MB` — Chi tiết 1 ngân hàng theo mã hoặc BIN.
- `GET /parse?qr=...` hoặc `POST /parse` với `{"qr":"000201...","strict_crc":true}` — Giải mã chuỗi EMVCo TLV và kiểm tra CRC16.
- `GET /health` — Kiểm tra trạng thái hệ thống.

---

## Triển khai nhanh

- **Cloudflare Workers:** Xem chi tiết trong [viqr-worker/README.md](./viqr-worker/README.md).
- **VPS Rust (Docker + Cloudflare Tunnel):** Xem chi tiết trong [viqr-rust/README.md](./viqr-rust/README.md).

---

## Liên hệ & Giấy phép

- **Email mặc định trên giao diện Web:** `info@<domain-cua-ban>`
- **Giấy phép:** MIT License
