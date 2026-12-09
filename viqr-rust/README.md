# ViQR VPS Server (Rust + Docker `FROM scratch` + Cloudflare Tunnel)

![Language](https://img.shields.io/badge/rust-1.80%2B-orange.svg)
![Container](https://img.shields.io/badge/docker-FROM%20scratch-2496ED.svg)
![License](https://img.shields.io/badge/license-MIT-blue.svg)

Phiên bản **Rust (`Axum` + `Tokio`)** hiệu năng cao và độc lập 100% của **ViQR** dành cho VPS:
- **1 file thực thi tĩnh duy nhất (`viqr-edge-vps`, ~7–8 MB)** biên dịch với `musl` (`crt-static`, LTO), chạy trong container rỗng **`FROM scratch`** (không có shell `/bin/sh`, chạy dưới non-root `USER 65532:65532`, `read_only: true`, `cap_drop: ALL`, giới hạn RAM `128M`).
- **Tốc độ siêu cao & Tiết kiệm RAM:** Dựng sẵn bảng màu 8-bit Indexed + LUT 15-bit + font atlas tiếng Việt khi khởi động, tích hợp **RAM LRU Cache** và **Singleflight** (`~0.6 ms` SVG, `~1.7 ms` PNG, `~0.3 ms` Cache HIT).
- **Tương thích 100% API với bản Edge Worker:** Đầy đủ 76 ngân hàng NAPAS, xuất SVG/PNG/ESC-POS, ký URL bảo mật `HMAC-SHA256`, giải mã `/parse`, chuẩn hóa URL query WHATWG §5.1 (an toàn với ký tự `%` lẻ như `10%`), Rate Limit IPv6 `/64` tập trung toàn tiến trình và Technical SEO đầy đủ.

---

## Triển khai trên VPS cùng Cloudflare Tunnel

### Bước 1: Tạo Tunnel trên Cloudflare Zero Trust
1. Vào **Cloudflare Zero Trust Dashboard** -> **Networks** -> **Tunnels** -> **Create a tunnel** (chọn **Cloudflared**).
2. Sao chép chuỗi **Tunnel Token** (`eyJhIjoi...`).
3. Trong tab **Public Hostname** của Tunnel, trỏ domain của bạn (VD: `qr.your-domain.com`) về service nội bộ trong Docker:
   - **Type**: `HTTP`
   - **URL**: `viqr:8080`
4. *(Khuyên dùng)* Vào **Cloudflare Dashboard -> Caching -> Cache Rules**, thêm 1 rule cho hostname của bạn khi `URI Path` bằng `/` và có `Query String` (không chứa `exp=`): chọn **Eligible for cache** (tôn trọng `Cache-Control` từ origin) để Cloudflare Edge lưu đệm ảnh QR trực tiếp tại biên.

### Bước 2: Cấu hình `.env` & Khởi chạy bằng Docker Compose
Copy thư mục `viqr-rust` lên VPS, sau đó chạy:

```bash
cd viqr-rust
cp .env.example .env
nano .env
docker compose up -d --build
```

> Không cần mở bất kỳ cổng (`80`, `443`, `8080`) nào trên tường lửa VPS — container `viqr-api` và `viqr-cloudflared` giao tiếp nội bộ qua Docker network `tunnel_net`.

### Bước 3: Kiểm tra trạng thái & Dọn rác sau khi build
```bash
docker compose ps
docker compose logs -f --tail=50
```
Khi `viqr-api` báo `(healthy)` và `viqr-cloudflared` báo `Running`, bạn có thể kiểm tra nhanh bằng `/health` hoặc truy cập domain trên trình duyệt. Nếu vừa nâng cấp từ bản cũ, dọn image/cache dư thừa bằng:
```bash
docker image prune -f && docker builder prune -f
```

---

## Biến môi trường (`.env`)

| Biến | Mặc định | Mô tả |
| :--- | :--- | :--- |
| `TUNNEL_TOKEN` | *(Bắt buộc khi dùng Tunnel)* | Token lấy từ Cloudflare Zero Trust Tunnel. |
| `HOST` / `PORT` | `0.0.0.0` / `8080` | Địa chỉ lắng nghe nội bộ của HTTP server. |
| `CACHE_MAX_ENTRIES` | `4096` | Số lượng mục tối đa trong RAM LRU Cache. |
| `CACHE_MAX_MB` | `64` | Dung lượng RAM tối đa cấp cho Cache (MB). |
| `RATE_LIMIT_PER_MIN` | `60` | Số điểm tối đa/phút/IP (trên VPS có thể tăng lên `120`). |
| `MAX_DISTINCT_ACCOUNTS` | `8` | Số tài khoản nhận tiền khác nhau tối đa/phút/IP. |
| `MAX_PNG_SIZE` / `MAX_SVG_SIZE` | `1200` / `2000` | Kích thước ảnh tối đa (px) cho PNG và SVG. |
| `TRUST_PROXY_HEADERS` | `true` | Đọc IP thật từ `CF-Connecting-IP` / `X-Real-IP` / `X-Forwarded-For` khi đứng sau Cloudflare Tunnel. |
| `QR_SIGNING_SECRET` | *(Trống)* | Chuỗi bí mật ngẫu nhiên (VD tạo bằng `openssl rand -hex 32`) để bật `POST /keys`, `POST /sign` và xác thực `sig=`. |
| `REQUIRE_SIGNATURE` | `false` | Đặt `true` nếu muốn bắt buộc mọi yêu cầu tạo QR phải có chữ ký `sig=` hợp lệ. |
| `CANONICAL_ORIGIN` | Tự động theo domain | Ghi đè URL canonical SEO (tùy chọn nếu dùng nhiều domain và muốn dồn về 1 domain chính). |
| `SEO_NOINDEX` | `false` | Đặt `true` nếu chạy mirror chỉ làm API và không muốn index trên Google. |

---

## Tài liệu API & Tính năng

### 1. Tạo ảnh QR qua URL (`GET /`)
```html
<!-- Mặc định type=svg, size=360px -->
<img src="https://domain-cua-ban/?bank=MB&acc=0123456789&amount=50000&des=DON1024" alt="QR" />

<!-- Hiển thị đủ thông tin tài khoản dưới footer dạng PNG 500px -->
<img src="https://domain-cua-ban/?bank=MB&acc=0123456789&amount=50000&des=DON1024&show_info=1&holder=NGUYEN%20VAN%20A&store=Shop%20Q1&type=png&size=500" alt="QR" />
```

### 2. Tạo chuỗi EMVCo qua JSON (`POST /`)
```bash
curl -X POST https://domain-cua-ban/ \
  -H "Content-Type: application/json" \
  -d '{"bank":"MB","account_no":"0123456789","account_name":"NGUYEN VAN A","amount":50000,"info":"Don #1024"}'
```
*(Bắt buộc `Content-Type: application/json`; `account_no` phải là chuỗi `string`; kích thước body tối đa `16 KB`).*

### 3. In bill nhiệt chuẩn ESC/POS (`type=escpos`)
- Hỗ trợ khổ giấy **`paper=58`** (`384 dots`, 32 cột) và **`paper=80`** (`576 dots`, 48 cột, mặc định), tự cắt giấy `GS V 66 0` (`cut=1|0`).
- **Tải binary `.bin` (`GET`):** `/?bank=MB&acc=0123456789&amount=50000&type=escpos&paper=80&cut=1`
- **Lấy `escpos_base64` (`POST` hoặc `&format=json`):** dùng trực tiếp cho WebUSB / WebSerial / Bluetooth POS.

### 4. Ký URL bảo mật `HMAC-SHA256` (`POST /keys` & `POST /sign`)
```bash
# Bước 1: Tự cấp cặp khóa (kid, secret) dẫn xuất từ QR_SIGNING_SECRET
curl -X POST https://domain-cua-ban/keys

# Bước 2: Ký URL thanh toán (hỗ trợ ttl giây hoặc exp Unix timestamp)
curl -X POST https://domain-cua-ban/sign \
  -H "Content-Type: application/json" \
  -d '{"bank":"MB","acc":"0123456789","amount":50000,"info":"Don 1024","kid":"...","ttl":900}'
```
Hoặc tự ký offline tại Backend của bạn (không tốn request mạng):
```text
canonical = "b=<BIN>&a=<ACC>&s=<QRIBFTTA|QRIBFTTC>&m=<AMOUNT>&d=<INFO>&bl=<BILL>&rf=<REF>&an=<NAME>&st=<STORE>&exp=<EXP>"
sig       = Base64URL_NoPadding(HMAC_SHA256(secret, canonical))
```
Khi tham số trên URL bị sửa đổi, server trả ngay `403 qr.invalid_signature`; khi hết hạn `exp`, server trả `403 qr.signature_expired`.

### 5. Tra cứu ngân hàng, Giải mã & SEO Endpoints
- `GET /banks` | `GET /banks?transfer=1` (48 ngân hàng 24/7) | `GET /banks?transfer=0` (28 ngân hàng còn lại) | `GET /banks?q=vtb` | `GET /banks/MB`
- `GET /parse?qr=000201...` hoặc `POST /parse` với `{"qr":"000201...","strict_crc":true}`
- `GET /health`, `GET /robots.txt`, `GET /sitemap.xml`, `GET /favicon.svg`

---

## Cấu trúc mã nguồn (`src/`)

- `main.rs` — Axum HTTP Server, Security Headers/CSP, Strict Request Reader, Signature Verification, Canonical Cache, Singleflight & Routing.
- `schema.rs` — Strict Schema Whitelist (`GENERATE_SCHEMA`, `SIGN_SCHEMA`, `BANKS_SCHEMA`, `PARSE_SCHEMA`), chống trùng bí danh/key JSON, chống link lừa đảo 2 lớp.
- `emvco.rs` — Dựng & giải mã chuỗi TLV EMVCo/NAPAS 247, chuẩn hóa tiếng Việt (`đ/Đ -> d/D`, NFD), CRC16-CCITT.
- `qrcode.rs` & `qr_tables.rs` — Bộ mã hóa ma trận QR, kết xuất Vector SVG, PNG (1-bit / 8-bit Indexed SDF + font tiếng Việt) và ESC/POS (`GS v 0`).
- `signing.rs` — Cài đặt thuần Rust SHA-256, HMAC-SHA256, Base64URL và so sánh constant-time (0 dependency ngoài).
- `banks.rs` & `banks_data.rs` — Danh mục 76 ngân hàng chuẩn NAPAS & chỉ mục tìm kiếm bí danh.
- `assets.rs` & `assets_data.rs` — Tài sản nhúng logo 2x Retina & bộ chữ tiếng Việt nén Zlib.
- `ratelimit.rs` & `cache.rs` — Bộ giới hạn tần suất IPv6 `/64`, Zero-Copy RAM LRU Cache & Singleflight.
- `docs.rs` & `error.rs` — Trang Web Studio + Docs + SEO HTML/JSON-LD và hệ thống lỗi chuẩn hóa `ViqrError`.

---

## Biên dịch thủ công không cần Docker (Tùy chọn)
```bash
cargo build --release
./target/release/viqr-edge-vps
```
*(Hỗ trợ sẵn cờ `--healthcheck` dùng cho Docker `HEALTHCHECK` ở chế độ `FROM scratch`).*

---

## Liên hệ & Giấy phép

- **Email mặc định trên giao diện Web:** `info@<domain-cua-ban>`
- **Giấy phép:** MIT License
