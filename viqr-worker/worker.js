// @ts-nocheck
import { createQrMatrix, renderQrSvg, renderQrPng, renderQrEscpos } from "./qrcode.js";
import { NAPAS_LOGO, BANK_LOGOS } from "./logos.js";

// ============================================================================
// 1. HỆ THỐNG LỖI ĐỊNH DANH CHUẨN HÓA
// ============================================================================
export const ERROR_MESSAGES = Object.freeze({
  "qr.missing_param": "Thiếu tham số bắt buộc (bank, account_no).",
  "qr.unknown_param": "Tham số không tồn tại trong danh mục cho phép.",
  "qr.duplicate_param": "Tham số bị truyền trùng lặp hoặc xung đột tên bí danh.",
  "qr.invalid_param": "Giá trị hoặc kiểu dữ liệu của tham số không hợp lệ.",
  "qr.invalid_bin": "Mã BIN sai định dạng (bắt buộc đúng 6 chữ số).",
  "qr.bank_not_found": "Không tìm thấy thông tin ngân hàng trong danh mục NAPAS.",
  "qr.invalid_account": "Số tài khoản hoặc số thẻ không hợp lệ theo chuẩn NAPAS.",
  "qr.invalid_amount": "Số tiền không hợp lệ (phải là số nguyên dương từ 1 đến 13 chữ số).",
  "qr.invalid_description": "Nội dung chuyển khoản không hợp lệ hoặc vượt quá độ dài tối đa cho phép.",
  "qr.invalid_service": "Loại dịch vụ (service) không hợp lệ (chỉ chấp nhận 'account' hoặc 'card').",
  "qr.invalid_format": "Định dạng phản hồi (format) không hợp lệ (chỉ chấp nhận 'image' hoặc 'json').",
  "qr.invalid_image_type": "Định dạng ảnh (type) không hợp lệ (chỉ chấp nhận 'svg' hoặc 'png').",
  "qr.invalid_render_size": "Kích thước render (size) phải là số nguyên từ 100 đến 2000 (ảnh PNG tối đa 1200).",
  "qr.invalid_ecl": "Mức sửa lỗi QR (ecl) không hợp lệ (chỉ chấp nhận 'L', 'M', 'Q' hoặc 'H').",
  "qr.invalid_payload": "Chuỗi mã QR không đúng định dạng EMVCo TLV hoặc vượt quá độ dài cho phép.",
  "qr.invalid_crc": "Mã kiểm tra CRC16 (Tag 63) không khớp với nội dung dữ liệu mã QR.",
  "qr.not_viqr": "Mã QR không phải định dạng chuyển khoản nhanh 24/7 hợp lệ (thiếu Tag 38 hoặc AID A000000727).",
  "qr.payload_too_large": "Kích thước dữ liệu yêu cầu vượt quá giới hạn an toàn cho phép.",
  "qr.invalid_json": "Body JSON không đúng cú pháp hoặc không phải đối tượng hợp lệ.",
  "qr.unsupported_media_type": "Header Content-Type bắt buộc phải là 'application/json' đối với phương thức POST.",
  "qr.forbidden_client": "Yêu cầu bị từ chối do trình khách (User-Agent) không hợp lệ hoặc nằm trong danh sách chặn bảo mật.",
  "qr.route_not_found": "Đường dẫn (endpoint) không tồn tại.",
  "qr.method_not_allowed": "Phương thức HTTP không được hỗ trợ cho endpoint này.",
  "qr.rate_limited": "Quá nhiều yêu cầu từ địa chỉ IP này. Vui lòng thử lại sau ít phút.",
  "qr.signing_not_configured": "Tính năng ký URL chưa được cấu hình trên máy chủ (thiếu QR_SIGNING_SECRET).",
  "qr.invalid_signature": "Chữ ký bảo mật (sig) không hợp lệ hoặc tham số thanh toán đã bị thay đổi.",
  "qr.signature_expired": "Đường dẫn thanh toán đã hết hạn (exp).",
  "qr.system_error": "Lỗi xử lý hệ thống."
});

export class ViqrError extends Error {
  constructor(code, customMessage, status = 400, field = undefined) {
    super(customMessage || ERROR_MESSAGES[code] || ERROR_MESSAGES["qr.system_error"]);
    this.name = "ViqrError";
    this.code = code;
    this.status = status;
    this.field = field;
  }
}

// ============================================================================
// 2. DANH MỤC 76 NGÂN HÀNG & VÍ ĐIỆN TỬ NHÚNG SẴN (CHUẨN NAPAS)
// ============================================================================
const RAW_BANKS = [
  ["970415", "ICB", "VietinBank", "Ngân hàng TMCP Công thương Việt Nam", 1],
  ["970436", "VCB", "Vietcombank", "Ngân hàng TMCP Ngoại Thương Việt Nam", 1],
  ["970418", "BIDV", "BIDV", "Ngân hàng TMCP Đầu tư và Phát triển Việt Nam", 1],
  ["970405", "VBA", "Agribank", "Ngân hàng Nông nghiệp và Phát triển Nông thôn Việt Nam", 1],
  ["970448", "OCB", "OCB", "Ngân hàng TMCP Phương Đông", 1],
  ["970422", "MB", "MBBank", "Ngân hàng TMCP Quân đội", 1],
  ["970407", "TCB", "Techcombank", "Ngân hàng TMCP Kỹ thương Việt Nam", 1],
  ["970416", "ACB", "ACB", "Ngân hàng TMCP Á Châu", 1],
  ["970432", "VPB", "VPBank", "Ngân hàng TMCP Việt Nam Thịnh Vượng", 1],
  ["970423", "TPB", "TPBank", "Ngân hàng TMCP Tiên Phong", 1],
  ["970403", "STB", "Sacombank", "Ngân hàng TMCP Sài Gòn Thương Tín", 1],
  ["970437", "HDB", "HDBank", "Ngân hàng TMCP Phát triển Thành phố Hồ Chí Minh", 1],
  ["970454", "VCCB", "VietCapitalBank", "Ngân hàng TMCP Bản Việt", 1],
  ["970429", "SCB", "SCB", "Ngân hàng TMCP Sài Gòn", 1],
  ["970441", "VIB", "VIB", "Ngân hàng TMCP Quốc tế Việt Nam", 1],
  ["970443", "SHB", "SHB", "Ngân hàng TMCP Sài Gòn - Hà Nội", 1],
  ["970431", "EIB", "Eximbank", "Ngân hàng TMCP Xuất Nhập khẩu Việt Nam", 1],
  ["970426", "MSB", "MSB", "Ngân hàng TMCP Hàng Hải", 1],
  ["546034", "CAKE", "CAKE", "Ngân hàng số CAKE by VPBank", 1],
  ["546035", "Ubank", "Ubank", "Ngân hàng số Ubank by VPBank", 1],
  ["963388", "TIMO", "Timo", "Ngân hàng số Timo by Ban Viet Bank", 1],
  ["971005", "VTLMONEY", "ViettelMoney", "Viettel Money", 0],
  ["971011", "VNPTMONEY", "VNPTMoney", "VNPT Money", 0],
  ["970400", "SGICB", "SaigonBank", "Ngân hàng TMCP Sài Gòn Công Thương", 1],
  ["970409", "BAB", "BacABank", "Ngân hàng TMCP Bắc Á", 1],
  ["971133", "PVDB", "PVcomBank Pay", "Ngân hàng số PVcomBank", 1],
  ["971025", "MOMO", "MoMo", "Ví điện tử MoMo", 1],
  ["970412", "PVCB", "PVcomBank", "Ngân hàng TMCP Đại Chúng Việt Nam", 1],
  ["970414", "MBV", "MBV", "Ngân hàng TNHH MTV Việt Nam Hiện Đại", 1],
  ["970419", "NCB", "NCB", "Ngân hàng TMCP Quốc Dân", 1],
  ["970424", "SHBVN", "ShinhanBank", "Ngân hàng TNHH MTV Shinhan Việt Nam", 1],
  ["970425", "ABB", "ABBANK", "Ngân hàng TMCP An Bình", 1],
  ["970427", "VAB", "VietABank", "Ngân hàng TMCP Việt Á", 1],
  ["970428", "NAB", "NamABank", "Ngân hàng TMCP Nam Á", 1],
  ["970430", "PGB", "PGBank", "Ngân hàng TMCP Thịnh vượng và Phát triển", 1],
  ["970433", "VIETBANK", "VietBank", "Ngân hàng TMCP Việt Nam Thương Tín", 1],
  ["970438", "BVB", "BaoVietBank", "Ngân hàng TMCP Bảo Việt", 1],
  ["970440", "SEAB", "SeABank", "Ngân hàng TMCP Đông Nam Á", 1],
  ["970446", "COOPBANK", "COOPBANK", "Ngân hàng Hợp tác xã Việt Nam", 1],
  ["970449", "LPB", "LPBank", "Ngân hàng TMCP Lộc Phát Việt Nam", 1],
  ["970452", "KLB", "KienLongBank", "Ngân hàng TMCP Kiên Long", 1],
  ["668888", "KBANK", "KBank", "Ngân hàng Đại chúng TNHH Kasikornbank", 1],
  ["970466", "KEBHANAHCM", "KEBHanaHCM", "Ngân hàng KEB Hana - Chi nhánh TP.HCM", 0],
  ["970467", "KEBHANAHN", "KEBHANAHN", "Ngân hàng KEB Hana - Chi nhánh Hà Nội", 0],
  ["977777", "MAFC", "MAFC", "Công ty Tài chính TNHH MTV Mirae Asset Việt Nam", 0],
  ["999888", "VBSP", "VBSP", "Ngân hàng Chính sách Xã hội", 0],
  ["963668", "BNP HN", "BNP HN", "Ngân hàng BNP Paribas - Chi nhánh Hà Nội", 0],
  ["555666", "BIDC", "BIDC", "Ngân hàng Đầu Tư Và Phát Triển Campuchia", 0],
  ["963666", "BNP HCM", "BNP HCM", "Ngân hàng BNP Paribas - Chi nhánh TP.HCM", 0],
  ["971101", "ZALOPAY", "ZaloPay", "Ví điện tử ZaloPay", 1],
  ["963688", "BOCHK", "BOCHK", "Bank of China (Hong Kong) - Chi nhánh TP.HCM", 0],
  ["970465", "BSP", "BSP", "Ngân hàng SinoPac - Chi nhánh TP.HCM", 0],
  ["168999", "CUBHCM", "CUBHCM", "Cathay United Bank - Chi nhánh TP.HCM", 0],
  ["963686", "ESUN", "ESUN", "Ngân hàng E.SUN - Chi nhánh Đồng Nai", 0],
  ["963669", "ICBC", "ICBC", "Ngân hàng Công thương Trung Quốc - Chi nhánh Hà Nội", 0],
  ["971032", "MVAS", "MVAS", "Mobifone Money (MVAS)", 1],
  ["963326", "TNEX", "TNEX", "Ngân hàng thuần số TNEX by MSB", 0],
  ["458761", "HSBC", "HSBC", "Ngân hàng TNHH MTV HSBC Việt Nam", 0],
  ["970442", "HLBVN", "HongLeong", "Ngân hàng TNHH MTV Hong Leong Việt Nam", 0],
  ["970455", "IBK - HN", "IBKHN", "Ngân hàng Công nghiệp Hàn Quốc - Chi nhánh Hà Nội", 0],
  ["970456", "IBK - HCM", "IBKHCM", "Ngân hàng Công nghiệp Hàn Quốc - Chi nhánh TP.HCM", 0],
  ["970434", "IVB", "IndovinaBank", "Ngân hàng TNHH Indovina", 1],
  ["970406", "VIKKI", "Vikki", "Ngân hàng TNHH MTV Số Vikki (DongA)", 0],
  ["801011", "NHB HN", "Nonghyup", "Ngân hàng Nonghyup - Chi nhánh Hà Nội", 0],
  ["796500", "DBS", "DBSBank", "DBS Bank Ltd - Chi nhánh TP.HCM", 0],
  ["970439", "PBVN", "PublicBank", "Ngân hàng TNHH MTV Public Việt Nam", 0],
  ["970410", "SCVN", "StandardChartered", "Ngân hàng Standard Chartered Việt Nam", 0],
  ["533948", "CITIBANK", "Citibank", "Ngân hàng Citibank Việt Nam", 0],
  ["422589", "CIMB", "CIMB", "Ngân hàng TNHH MTV CIMB Việt Nam", 1],
  ["970458", "UOB", "UnitedOverseas", "Ngân hàng United Overseas Việt Nam", 0],
  ["970444", "CBB", "CBBank", "Ngân hàng Ngoại thương Công nghệ số (VCBNeo)", 1],
  ["970408", "GPB", "GPBank", "Ngân hàng Thương mại TNHH MTV Dầu Khí Toàn Cầu", 0],
  ["970421", "VRB", "VRB", "Ngân hàng Liên doanh Việt - Nga", 0],
  ["970457", "WVN", "Woori", "Ngân hàng TNHH MTV Woori Việt Nam", 1],
  ["970462", "KBHN", "KookminHN", "Ngân hàng Kookmin - Chi nhánh Hà Nội", 1],
  ["970463", "KBHCM", "KookminHCM", "Ngân hàng Kookmin - Chi nhánh TP.HCM", 1]
];

const BANK_LIST = [];
const BANK_LOOKUP = new Map();

for (const [bin, code, shortName, name, transferSupported] of RAW_BANKS) {
  const bankObj = Object.freeze({ bin, code, shortName, name, transferSupported: Boolean(transferSupported) });
  BANK_LIST.push(bankObj);
  BANK_LOOKUP.set(bin, bankObj);
  BANK_LOOKUP.set(code.toUpperCase(), bankObj);
  BANK_LOOKUP.set(code.toUpperCase().replace(/\s+/g, ""), bankObj);
  BANK_LOOKUP.set(shortName.toUpperCase(), bankObj);
  BANK_LOOKUP.set(shortName.toUpperCase().replace(/\s+/g, ""), bankObj);
}
const TRANSFER_BANK_COUNT = BANK_LIST.filter((b) => b.transferSupported).length;

const BANK_ALIASES = {
  AGR: "970405",
  VTB: "970415",
  CTG: "970415",
  VIETIN: "970415",
  LVB: "970449",
  LIENVIETPOSTBANK: "970449",
  BVBANK: "970454",
  BANVIET: "970454",
  BAOVIET: "970438",
  KIENLONG: "970452",
  SHINHAN: "970424",
  INDOVINA: "970434",
  DAB: "970406",
  DONGA: "970406",
  DONGABANK: "970406",
  OCEANBANK: "970414",
  VCBNEO: "970444",
  WOORIBANK: "970457",
  VIETTELPAY: "971005",
  VNPTPAY: "971011"
};
const BANK_ALIAS_BY_BIN = new Map();
for (const [alias, bin] of Object.entries(BANK_ALIASES)) {
  const target = BANK_LOOKUP.get(bin);
  if (target) {
    BANK_LOOKUP.set(alias, target);
    const list = BANK_ALIAS_BY_BIN.get(bin) || [];
    list.push(alias);
    BANK_ALIAS_BY_BIN.set(bin, list);
  }
}

// Chỉ mục tìm kiếm nhanh cho /banks?q=... (bao gồm BIN, mã, tên ngắn, tên đầy đủ không dấu và toàn bộ bí danh)
const BANK_SEARCH_INDEX = new Map(
  BANK_LIST.map((b) => [
    b.bin,
    [
      b.bin,
      b.code.toUpperCase(),
      b.code.toUpperCase().replace(/\s+/g, ""),
      b.shortName.toUpperCase(),
      b.shortName.toUpperCase().replace(/\s+/g, ""),
      normalizeVietText(b.name).toUpperCase(),
      ...(BANK_ALIAS_BY_BIN.get(b.bin) || [])
    ].join(" | ")
  ])
);

export function findBank(binOrCode) {
  if (typeof binOrCode !== "string") return null;
  const trimmed = binOrCode.trim();
  if (!trimmed) return null;
  const key = trimmed.toUpperCase();
  return BANK_LOOKUP.get(key) || BANK_LOOKUP.get(key.replace(/\s+/g, "")) || null;
}

/**
 * Kiểm tra nghiêm ngặt ngân hàng trong danh mục 76 ngân hàng NAPAS (chặn BIN ảo / sai định dạng).
 */
export function resolveBankStrict(input, fieldName = "bank") {
  if (typeof input === "boolean") {
    throw new ViqrError("qr.invalid_param", `Tham số '${fieldName}' không chấp nhận kiểu boolean.`, 400, fieldName);
  }
  if (input === undefined || input === null || String(input).trim() === "") {
    throw new ViqrError("qr.missing_param", "Thiếu tham số bắt buộc: 'bank' (hoặc 'bank_bin').", 400, fieldName);
  }
  const raw = String(input).trim();
  // Nếu chỉ nhập toàn chữ số -> kiểm tra chuẩn mã BIN 6 số trước
  if (/^\d+$/.test(raw)) {
    if (raw.length !== 6) {
      throw new ViqrError(
        "qr.invalid_bin",
        `Mã BIN '${raw}' sai định dạng (bắt buộc đúng 6 chữ số).`,
        400,
        fieldName
      );
    }
    const byBin = BANK_LOOKUP.get(raw);
    if (!byBin) {
      throw new ViqrError(
        "qr.bank_not_found",
        `Không tìm thấy ngân hàng nào trong danh mục NAPAS ứng với mã BIN '${raw}'.`,
        400,
        fieldName
      );
    }
    return byBin;
  }

  const found = findBank(raw);
  if (!found) {
    throw new ViqrError(
      "qr.bank_not_found",
      `Không tìm thấy ngân hàng '${raw}' trong danh mục 76 ngân hàng NAPAS (tra cứu tại /banks).`,
      400,
      fieldName
    );
  }
  return found;
}

// ============================================================================
// 3. BỘ KIỂM TRA SCHEMA THAM SỐ NGHIÊM NGẶT & GỢI Ý LỖI GÕ NHẦM (TYPO HINT)
// ============================================================================
function levenshteinDistance(a, b) {
  const s = a.toLowerCase();
  const t = b.toLowerCase();
  if (s === t) return 0;
  const m = s.length, n = t.length;
  if (Math.abs(m - n) > 4) return 99;
  const dp = new Uint8Array(n + 1);
  for (let j = 0; j <= n; j++) dp[j] = j;
  for (let i = 1; i <= m; i++) {
    let prev = dp[0];
    dp[0] = i;
    for (let j = 1; j <= n; j++) {
      const temp = dp[j];
      const cost = s.charCodeAt(i - 1) === t.charCodeAt(j - 1) ? 0 : 1;
      dp[j] = Math.min(dp[j] + 1, dp[j - 1] + 1, prev + cost);
      prev = temp;
    }
  }
  return dp[n];
}

function buildSchemaLookup(schemaGroups) {
  const keyToSlot = new Map();
  const allKeys = [];
  for (const [slot, aliases] of Object.entries(schemaGroups)) {
    for (const key of aliases) {
      keyToSlot.set(key, slot);
      allKeys.push(key);
    }
  }
  return { keyToSlot, allKeys };
}

const GENERATE_SCHEMA = buildSchemaLookup({
  bank: ["bank", "bank_bin", "bankBin", "bin"],
  accountNo: ["account_no", "account", "accountNo", "acc"],
  accountName: ["account_name", "accountName", "holder"],
  amount: ["amount"],
  description: ["info", "addInfo", "description", "des"],
  serviceType: ["service", "service_type", "serviceType"],
  billNumber: ["bill_no", "billNumber"],
  referenceLabel: ["ref", "referenceLabel"],
  format: ["format"],
  imgType: ["type", "img_type"],
  size: ["size"],
  ecl: ["ecl"],
  footer: ["footer"],
  showInfo: ["show_info", "showinfo", "showInfo"],
  store: ["store", "shop", "store_label", "storeLabel"],
  maxInfoLen: ["max_info_len", "additionalDataMaxLength"],
  paper: ["paper", "paper_width"],
  cut: ["cut", "auto_cut"],
  sig: ["sig", "signature"],
  kid: ["kid", "key_id"],
  exp: ["exp", "expires"]
});

const SIGN_SCHEMA = buildSchemaLookup({
  bank: ["bank", "bank_bin", "bankBin", "bin"],
  accountNo: ["account_no", "account", "accountNo", "acc"],
  accountName: ["account_name", "accountName", "holder"],
  amount: ["amount"],
  description: ["info", "addInfo", "description", "des"],
  serviceType: ["service", "service_type", "serviceType"],
  billNumber: ["bill_no", "billNumber"],
  referenceLabel: ["ref", "referenceLabel"],
  format: ["format"],
  imgType: ["type", "img_type"],
  size: ["size"],
  ecl: ["ecl"],
  footer: ["footer"],
  showInfo: ["show_info", "showinfo", "showInfo"],
  store: ["store", "shop", "store_label", "storeLabel"],
  maxInfoLen: ["max_info_len", "additionalDataMaxLength"],
  paper: ["paper", "paper_width"],
  cut: ["cut", "auto_cut"],
  kid: ["kid", "key_id"],
  secret: ["secret", "signing_secret"],
  exp: ["exp", "expires"],
  ttl: ["ttl", "expires_in"]
});

const BANKS_SCHEMA = buildSchemaLookup({
  q: ["q"],
  transfer: ["transfer"]
});

const PARSE_SCHEMA = buildSchemaLookup({
  qr: ["qr", "qr_string", "qrCode"],
  strictCrc: ["strict_crc", "strictCrc"]
});

function suggestClosestParam(unknownKey, allKeys) {
  let best = null;
  let bestDist = 3; // Gợi ý khi sai khác tối đa 3 ký tự
  for (const candidate of allKeys) {
    const d = levenshteinDistance(unknownKey, candidate);
    if (d < bestDist) {
      bestDist = d;
      best = candidate;
    }
  }
  return best;
}

/**
 * Đọc và kiểm tra chặt chẽ toàn bộ tham số từ Query (GET) hoặc Body (POST):
 * - Chặn 100% tham số lạ / viết sai chính tả (qr.unknown_param + gợi ý tên đúng).
 * - Chặn truyền trùng tham số hoặc truyền 2 bí danh xung đột nhau (qr.duplicate_param).
 * - Chặn kiểu dữ liệu bất thường (object/array lồng nhau trong JSON).
 */
// Chặn ký tự điều khiển độc hại (Null byte, control chars) và Unicode Bidi-Override giả mạo hiển thị
const MALICIOUS_CHARS_RE = /[\x00-\x08\x0B\x0C\x0E-\x1F\x7F\u202A-\u202E\u2066-\u2069]/;

function extractStrictSlots(source, isQuery, schema) {
  const entries = isQuery ? Array.from(source.entries()) : Object.entries(source);
  if (entries.length > 22) {
    throw new ViqrError("qr.invalid_param", "Số lượng tham số vượt quá giới hạn cho phép (tối đa 22 tham số).", 400);
  }

  const slots = Object.create(null);
  const usedSlotKey = Object.create(null);

  for (const [rawKey, rawVal] of entries) {
    const slot = schema.keyToSlot.get(rawKey);
    if (!slot) {
      const suggestion = suggestClosestParam(rawKey, schema.allKeys);
      const hint = suggestion ? ` Có phải bạn muốn dùng '${suggestion}'?` : "";
      throw new ViqrError(
        "qr.unknown_param",
        `Tham số '${rawKey}' không hợp lệ.${hint}`,
        400,
        rawKey
      );
    }

    if (usedSlotKey[slot] !== undefined) {
      const prevKey = usedSlotKey[slot];
      const msg =
        prevKey === rawKey
          ? `Tham số '${rawKey}' bị truyền trùng lặp nhiều lần.`
          : `Không được truyền đồng thời cả '${prevKey}' và '${rawKey}'.`;
      throw new ViqrError("qr.duplicate_param", msg, 400, rawKey);
    }

    if (rawVal !== null && rawVal !== undefined) {
      const t = typeof rawVal;
      if (t !== "string" && t !== "number" && t !== "boolean") {
        throw new ViqrError(
          "qr.invalid_param",
          `Tham số '${rawKey}' có kiểu dữ liệu không hợp lệ (chỉ chấp nhận chuỗi, số hoặc boolean).`,
          400,
          rawKey
        );
      }
      if (t === "string" && MALICIOUS_CHARS_RE.test(rawVal)) {
        throw new ViqrError(
          "qr.invalid_param",
          `Tham số '${rawKey}' chứa ký tự điều khiển hoặc mã định hướng Unicode không an toàn.`,
          400,
          rawKey
        );
      }
    }

    usedSlotKey[slot] = rawKey;
    slots[slot] = { key: rawKey, value: rawVal };
  }

  return slots;
}

// ============================================================================
// 4. VIQR CORE ENGINE (CHUẨN HÓA EMVCo & NAPAS247)
// ============================================================================
const TWO_DIGIT = Array.from({ length: 100 }, (_, i) => (i < 10 ? "0" + i : String(i)));

const CRC16_TABLE = new Uint16Array([
  0x0000, 0x1021, 0x2042, 0x3063, 0x4084, 0x50a5, 0x60c6, 0x70e7,
  0x8108, 0x9129, 0xa14a, 0xb16b, 0xc18c, 0xd1ad, 0xe1ce, 0xf1ef,
  0x1231, 0x0210, 0x3273, 0x2252, 0x52b5, 0x4294, 0x72f7, 0x62d6,
  0x9339, 0x8318, 0xb37b, 0xa35a, 0xd3bd, 0xc39c, 0xf3ff, 0xe3de,
  0x2462, 0x3443, 0x0420, 0x1401, 0x64e6, 0x74c7, 0x44a4, 0x5485,
  0xa56a, 0xb54b, 0x8528, 0x9509, 0xe5ee, 0xf5cf, 0xc5ac, 0xd58d,
  0x3653, 0x2672, 0x1611, 0x0630, 0x76d7, 0x66f6, 0x5695, 0x46b4,
  0xb75b, 0xa77a, 0x9719, 0x8738, 0xf7df, 0xe7fe, 0xd79d, 0xc7bc,
  0x48c4, 0x58e5, 0x6886, 0x78a7, 0x0840, 0x1861, 0x2802, 0x3823,
  0xc9cc, 0xd9ed, 0xe98e, 0xf9af, 0x8948, 0x9969, 0xa90a, 0xb92b,
  0x5af5, 0x4ad4, 0x7ab7, 0x6a96, 0x1a71, 0x0a50, 0x3a33, 0x2a12,
  0xdbfd, 0xcbdc, 0xfbbf, 0xeb9e, 0x9b79, 0x8b58, 0xbb3b, 0xab1a,
  0x6ca6, 0x7c87, 0x4ce4, 0x5cc5, 0x2c22, 0x3c03, 0x0c60, 0x1c41,
  0xedae, 0xfd8f, 0xcdec, 0xddcd, 0xad2a, 0xbd0b, 0x8d68, 0x9d49,
  0x7e97, 0x6eb6, 0x5ed5, 0x4ef4, 0x3e13, 0x2e32, 0x1e51, 0x0e70,
  0xff9f, 0xefbe, 0xdfdd, 0xcffc, 0xbf1b, 0xaf3a, 0x9f59, 0x8f78,
  0x9188, 0x81a9, 0xb1ca, 0xa1eb, 0xd10c, 0xc12d, 0xf14e, 0xe16f,
  0x1080, 0x00a1, 0x30c2, 0x20e3, 0x5004, 0x4025, 0x7046, 0x6067,
  0x83b9, 0x9398, 0xa3fb, 0xb3da, 0xc33d, 0xd31c, 0xe37f, 0xf35e,
  0x02b1, 0x1290, 0x22f3, 0x32d2, 0x4235, 0x5214, 0x6277, 0x7256,
  0xb5ea, 0xa5cb, 0x95a8, 0x8589, 0xf56e, 0xe54f, 0xd52c, 0xc50d,
  0x34e2, 0x24c3, 0x14a0, 0x0481, 0x7466, 0x6447, 0x5424, 0x4405,
  0xa7db, 0xb7fa, 0x8799, 0x97b8, 0xe75f, 0xf77e, 0xc71d, 0xd73c,
  0x26d3, 0x36f2, 0x0691, 0x16b0, 0x6657, 0x7676, 0x4615, 0x5634,
  0xd94c, 0xc96d, 0xf90e, 0xe92f, 0x99c8, 0x89e9, 0xb98a, 0xa9ab,
  0x5844, 0x4865, 0x7806, 0x6827, 0x18c0, 0x08e1, 0x3882, 0x28a3,
  0xcb7d, 0xdb5c, 0xeb3f, 0xfb1e, 0x8bf9, 0x9bd8, 0xabbb, 0xbb9a,
  0x4a75, 0x5a54, 0x6a37, 0x7a16, 0x0af1, 0x1ad0, 0x2ab3, 0x3a92,
  0xfd2e, 0xed0f, 0xdd6c, 0xcd4d, 0xbdaa, 0xad8b, 0x9de8, 0x8dc9,
  0x7c26, 0x6c07, 0x5c64, 0x4c45, 0x3ca2, 0x2c83, 0x1ce0, 0x0cc1,
  0xef1f, 0xff3e, 0xcf5d, 0xdf7c, 0xaf9b, 0xbfba, 0x8fd9, 0x9ff8,
  0x6e17, 0x7e36, 0x4e55, 0x5e74, 0x2e93, 0x3eb2, 0x0ed1, 0x1ef0
]);

const utf8Encoder = new TextEncoder();
const utf8Decoder = new TextDecoder();

export function calcCrc16(str) {
  let crc = 0xffff;
  let isAscii = true;
  for (let i = 0; i < str.length; i++) {
    if (str.charCodeAt(i) > 0x7f) {
      isAscii = false;
      break;
    }
  }
  if (isAscii) {
    for (let i = 0; i < str.length; i++) {
      crc = (CRC16_TABLE[((crc >>> 8) ^ str.charCodeAt(i)) & 0xff] ^ (crc << 8)) & 0xffff;
    }
    return crc;
  }
  const bytes = utf8Encoder.encode(str);
  for (let i = 0; i < bytes.length; i++) {
    crc = (CRC16_TABLE[((crc >>> 8) ^ bytes[i]) & 0xff] ^ (crc << 8)) & 0xffff;
  }
  return crc;
}

export function formatCrcHex(crc) {
  return crc.toString(16).toUpperCase().padStart(4, "0");
}

export function verifyViqrCrc(qrString) {
  if (typeof qrString !== "string" || qrString.length < 8) return false;
  if (qrString.slice(-8, -4) !== "6304") return false;
  const crcTail = qrString.slice(-4);
  if (!/^[0-9a-fA-F]{4}$/.test(crcTail)) return false;
  const expected = formatCrcHex(calcCrc16(qrString.slice(0, -4)));
  return crcTail.toUpperCase() === expected;
}

export function normalizeVietText(text) {
  if (text === null || text === undefined) return "";
  const raw = String(text).trim();
  if (!raw) return "";

  let isPurePrintableAscii = true;
  for (let i = 0; i < raw.length; i++) {
    const c = raw.charCodeAt(i);
    if (c < 32 || c > 126) {
      isPurePrintableAscii = false;
      break;
    }
  }
  if (isPurePrintableAscii) {
    return raw.replace(/\s+/g, " ");
  }

  return raw
    .replace(/đ/g, "d")
    .replace(/Đ/g, "D")
    .normalize("NFD")
    .replace(/[\u0300-\u036f]/g, "")
    .replace(/[^\x20-\x7E]/g, "")
    .replace(/\s+/g, " ")
    .trim();
}

function tlv(id, val) {
  if (!val) return "";
  if (val.length > 99) {
    throw new ViqrError("qr.invalid_payload", `Độ dài trường TLV ${id} (${val.length}) vượt quá 99 ký tự chuẩn EMVCo.`);
  }
  return id + TWO_DIGIT[val.length] + val;
}

// Chặn nhúng link lừa đảo (URL, tên miền rút gọn, link chat, TLD rác) và thẻ đánh dấu HTML/Script vào nội dung QR
const UNSAFE_PAYMENT_TEXT_RE =
  /[<>]|(?:https?|ftp):\/\/|(?:javascript|vbscript)\s*:|data:(?:text|image|application)\/|\bwww\.[a-z0-9-]+\.[a-z]{2,}|\b(?:bit\.ly|tinyurl\.com|t\.me|zalo\.me|fb\.com|fb\.me|cutt\.ly|rebrand\.ly|shorturl\.at|is\.gd|v\.gd|goo\.gl|s\.id)\b|\b[a-z0-9-]{2,}\.(?:xyz|top|click|win|bet|buzz|icu)\b|\b[a-z0-9-]{2,}\.(?:com|vn|net|org|io|co|info|me|cc|vip|online|shop|site|link|app)\/[a-z0-9_?=&%#./-]*/i;

function assertSafePaymentText(rawText, fieldLabel, errCode = "qr.invalid_param") {
  if (UNSAFE_PAYMENT_TEXT_RE.test(rawText)) {
    throw new ViqrError(
      errCode,
      `Trường '${fieldLabel}' không được chứa đường dẫn website, liên kết rút gọn hoặc thẻ HTML.`,
      400,
      fieldLabel
    );
  }
}

/**
 * Tạo chuỗi payload ViQR chuẩn EMVCo / NAPAS247 với kiểm tra dữ liệu nghiêm ngặt.
 */
export function buildViqrPayload({
  bankBin,
  accountNo,
  amount = undefined,
  description = undefined,
  billNumber = undefined,
  referenceLabel = undefined,
  serviceType = "account",
  maxPurposeLength = 50,
  fieldNames = {}
}) {
  const bankField = fieldNames.bank || "bank";
  const accField = fieldNames.accountNo || "account_no";
  const amtField = fieldNames.amount || "amount";
  const descField = fieldNames.description || "info";
  const billField = fieldNames.billNumber || "bill_no";
  const refField = fieldNames.referenceLabel || "ref";
  const svcField = fieldNames.serviceType || "service";
  const maxLenField = fieldNames.maxInfoLen || "max_info_len";

  const cleanBin = String(bankBin ?? "").trim();
  if (!/^\d{6}$/.test(cleanBin)) {
    throw new ViqrError("qr.invalid_bin", undefined, 400, bankField);
  }

  if (serviceType !== undefined && serviceType !== null && typeof serviceType !== "string") {
    throw new ViqrError("qr.invalid_service", undefined, 400, svcField);
  }
  const stNorm = String(serviceType ?? "account").trim().toUpperCase();
  let resolvedService;
  if (stNorm === "ACCOUNT" || stNorm === "QRIBFTTA") {
    resolvedService = "QRIBFTTA";
  } else if (stNorm === "CARD" || stNorm === "QRIBFTTC") {
    resolvedService = "QRIBFTTC";
  } else {
    throw new ViqrError("qr.invalid_service", undefined, 400, svcField);
  }

  if (accountNo === undefined || accountNo === null || (typeof accountNo === "string" && accountNo.trim() === "")) {
    throw new ViqrError("qr.missing_param", `Thiếu tham số bắt buộc: '${accField}'.`, 400, accField);
  }
  if (typeof accountNo !== "string") {
    throw new ViqrError(
      "qr.invalid_account",
      `Tham số '${accField}' bắt buộc phải truyền dưới dạng chuỗi ký tự (string) để bảo toàn số 0 ở đầu và độ chính xác của số thẻ.`,
      400,
      accField
    );
  }
  const cleanAcc = accountNo.trim();
  if (/^0+$/.test(cleanAcc)) {
    throw new ViqrError(
      "qr.invalid_account",
      "Số tài khoản hoặc số thẻ không hợp lệ (không được chỉ gồm toàn chữ số 0).",
      400,
      accField
    );
  }
  if (resolvedService === "QRIBFTTC") {
    if (!/^\d{15,19}$/.test(cleanAcc)) {
      throw new ViqrError(
        "qr.invalid_account",
        "Số thẻ NAPAS (service='card') phải chỉ gồm chữ số và dài từ 15 đến 19 ký tự.",
        400,
        accField
      );
    }
  } else {
    if (!/^[A-Za-z0-9]{3,25}$/.test(cleanAcc)) {
      throw new ViqrError(
        "qr.invalid_account",
        "Số tài khoản phải gồm từ 3 đến 25 ký tự chữ hoặc số viết liền (không chứa khoảng trắng hay ký tự đặc biệt).",
        400,
        accField
      );
    }
  }

  let cleanAmount = "";
  if (amount !== undefined && amount !== null) {
    if (typeof amount === "boolean" || (typeof amount === "number" && !Number.isInteger(amount))) {
      throw new ViqrError("qr.invalid_amount", undefined, 400, amtField);
    }
    const amtRaw = String(amount).trim();
    if (!/^[1-9]\d{0,12}$/.test(amtRaw)) {
      throw new ViqrError("qr.invalid_amount", undefined, 400, amtField);
    }
    cleanAmount = amtRaw;
  }

  if (!Number.isInteger(maxPurposeLength) || maxPurposeLength < 1 || maxPurposeLength > 95) {
    throw new ViqrError("qr.invalid_param", "Giới hạn độ dài nội dung (max_info_len) phải là số nguyên từ 1 đến 95.", 400, maxLenField);
  }

  let inner62 = "";
  const appendSub62 = (subId, rawVal, maxLen, fieldLabel, errCode = "qr.invalid_param") => {
    if (rawVal === undefined || rawVal === null) return "";
    if (typeof rawVal !== "string") {
      throw new ViqrError(errCode, `Tham số '${fieldLabel}' phải là chuỗi ký tự (string).`, 400, fieldLabel);
    }
    const trimmedInput = rawVal.trim();
    if (!trimmedInput) return "";
    // Cho phép chuỗi tổ hợp Unicode NFD trước chuẩn hóa tối đa 300 code units, kiểm tra độ dài chuẩn sau normalizeVietText
    if (trimmedInput.length > 300) {
      throw new ViqrError(errCode, `Trường '${fieldLabel}' vượt quá độ dài cho phép.`, 400, fieldLabel);
    }
    assertSafePaymentText(trimmedInput, fieldLabel, errCode);
    const clean = normalizeVietText(trimmedInput);
    if (!clean) {
      throw new ViqrError(
        errCode,
        `Trường '${fieldLabel}' không chứa ký tự hợp lệ sau khi chuẩn hóa chuẩn EMVCo.`,
        400,
        fieldLabel
      );
    }
    // Kiểm tra lại sau chuẩn hóa để chặn kỹ thuật chèn dấu tiếng Việt / ký tự ẩn vào giữa link rút gọn (VD: bít.ly/...)
    assertSafePaymentText(clean, fieldLabel, errCode);

    if (clean.length > maxLen) {
      const hint = subId === "08" && maxLen < 95 ? " (có thể mở rộng qua 'max_info_len' tối đa 95)" : "";
      throw new ViqrError(
        errCode,
        `Trường '${fieldLabel}' (${clean.length} ký tự) vượt quá giới hạn tối đa ${maxLen} ký tự${hint}.`,
        400,
        fieldLabel
      );
    }
    const remaining = 99 - inner62.length - 4;
    if (clean.length > remaining) {
      throw new ViqrError(
        errCode,
        `Tổng độ dài dữ liệu bổ sung Tag 62 (bill_no + ref + info) vượt quá giới hạn 99 ký tự chuẩn EMVCo (còn trống tối đa ${Math.max(0, remaining)} ký tự cho '${fieldLabel}').`,
        400,
        fieldLabel
      );
    }
    inner62 += tlv(subId, clean);
    return clean;
  };

  const cleanBill = appendSub62("01", billNumber, 25, billField);
  const cleanRef = appendSub62("05", referenceLabel, 25, refField);
  const cleanDesc = appendSub62("08", description, maxPurposeLength, descField, "qr.invalid_description");

  const isDynamic = Boolean(cleanAmount || cleanBill || cleanRef);
  const benOrg = tlv("00", cleanBin) + tlv("01", cleanAcc);
  const tag38 = tlv("38", "0010A000000727" + tlv("01", benOrg) + "0208" + resolvedService);
  const tag62 = inner62 ? tlv("62", inner62) : "";

  const bodyWithoutCrc =
    "000201" +
    (isDynamic ? "010212" : "010211") +
    tag38 +
    "5303704" +
    (cleanAmount ? tlv("54", cleanAmount) : "") +
    "5802VN" +
    tag62 +
    "6304";

  const crcHex = formatCrcHex(calcCrc16(bodyWithoutCrc));
  return {
    qrString: bodyWithoutCrc + crcHex,
    crc: crcHex,
    isDynamic,
    serviceCode: resolvedService,
    cleanAccountNo: cleanAcc,
    cleanAmount,
    cleanDescription: cleanDesc,
    cleanBillNumber: cleanBill,
    cleanReferenceLabel: cleanRef
  };
}

// ============================================================================
// 5. BỘ GIẢI MÃ 2 CHIỀU VIQR PARSER
// ============================================================================
function tryParseTlvBytes(bytes) {
  const map = {};
  let idx = 0;
  while (idx < bytes.length) {
    if (bytes.length - idx < 4) return null;
    const t0 = bytes[idx], t1 = bytes[idx + 1], l0 = bytes[idx + 2], l1 = bytes[idx + 3];
    if (t0 < 48 || t0 > 57 || t1 < 48 || t1 > 57 || l0 < 48 || l0 > 57 || l1 < 48 || l1 > 57) {
      return null;
    }
    const len = (l0 - 48) * 10 + (l1 - 48);
    if (idx + 4 + len > bytes.length) return null;
    const tag = String.fromCharCode(t0, t1);
    map[tag] = utf8Decoder.decode(bytes.subarray(idx + 4, idx + 4 + len));
    idx += 4 + len;
  }
  return map;
}

export function parseViqrPayload(qrString, options = {}) {
  const strictCrc = options.strictCrc !== undefined ? Boolean(options.strictCrc) : true;
  const maxPayloadLength = options.maxPayloadLength ?? 1024;

  if (typeof qrString !== "string" || !qrString.trim() || qrString.length > maxPayloadLength) {
    throw new ViqrError("qr.invalid_payload");
  }

  const isValidCrc = verifyViqrCrc(qrString);
  if (strictCrc && !isValidCrc) {
    throw new ViqrError("qr.invalid_crc");
  }

  const root = tryParseTlvBytes(utf8Encoder.encode(qrString));
  if (!root) {
    throw new ViqrError("qr.invalid_payload");
  }
  if (root["38"] === undefined) {
    throw new ViqrError("qr.not_viqr");
  }

  const tag38 = tryParseTlvBytes(utf8Encoder.encode(root["38"]));
  if (!tag38) {
    throw new ViqrError("qr.invalid_payload");
  }
  const aid = String(tag38["00"] || "").replace(/[a-z]/g, (c) => c.toUpperCase());
  if (aid !== "A000000727" || tag38["01"] === undefined) {
    throw new ViqrError("qr.not_viqr");
  }

  const benOrg = tryParseTlvBytes(utf8Encoder.encode(tag38["01"]));
  if (!benOrg) {
    throw new ViqrError("qr.invalid_payload");
  }
  const bankBin = String(benOrg["00"] || "").trim();
  if (!bankBin) {
    throw new ViqrError("qr.not_viqr");
  }

  const accountNo = String(benOrg["01"] || "").trim();
  const serviceCode = String(tag38["02"] || "QRIBFTTA").replace(/[a-z]/g, (c) => c.toUpperCase());
  const bankInfo = findBank(bankBin);

  let billNumber = null;
  let referenceLabel = null;
  let description = null;
  if (root["62"] !== undefined) {
    const add = tryParseTlvBytes(utf8Encoder.encode(root["62"]));
    if (add) {
      if (add["01"] !== undefined) billNumber = add["01"].trim();
      if (add["05"] !== undefined) referenceLabel = add["05"].trim();
      if (add["08"] !== undefined) description = add["08"].trim();
    }
  }

  return {
    valid: isValidCrc,
    isValidCrc,
    qrType: String(root["01"] || "").trim() === "12" ? "DYNAMIC" : "STATIC",
    serviceCode: serviceCode === "QRIBFTTC" ? "QRIBFTTC" : "QRIBFTTA",
    serviceType: serviceCode === "QRIBFTTC" ? "CARD" : "ACCOUNT",
    bankBin,
    bankCode: bankInfo ? bankInfo.code : null,
    bankShortName: bankInfo ? bankInfo.shortName : null,
    bankName: bankInfo ? bankInfo.name : null,
    transferSupported: bankInfo ? bankInfo.transferSupported : null,
    accountNo,
    amount:
      root["54"] !== undefined && /^\d+(?:\.\d+)?$/.test(root["54"].trim())
        ? Number(root["54"].trim())
        : null,
    currency: root["53"] !== undefined ? root["53"].trim() : null,
    countryCode: root["58"] !== undefined ? root["58"].trim() : null,
    merchantName: root["59"] !== undefined ? root["59"].trim() : null,
    merchantCity: root["60"] !== undefined ? root["60"].trim() : null,
    billNumber,
    referenceLabel,
    description,
    crc: root["63"] !== undefined ? root["63"].trim() : null
  };
}

// ============================================================================
// 6. ANTI-SPAM & COMMUNITY SHIELD (SUBNET IPv6 /64 + DISTINCT ACCOUNT CAP + 3X PENALTY)
// ============================================================================
const ipMap = new Map();
const inflightRenders = new Map();             // Singleflight gộp các request trùng nhau đồng thời (chống Thundering Herd)
const RATE_LIMIT_WINDOW = 60_000;              // 60 giây
const MAX_TOKENS_PER_WINDOW = 60;              // 60 điểm / phút (SVG/JSON = 1đ, PNG = 2-3đ, Request lỗi/spam = 3đ)
const MAX_DISTINCT_ACCOUNTS_PER_WINDOW = 8;    // Tối đa 8 số tài khoản nhận tiền khác nhau / phút / IP (chống bot/web khác xài chùa)
const PNG_RENDER_COST = 2;                     // Render ảnh PNG tính trọng số CPU cao hơn SVG/JSON
const INVALID_REQUEST_PENALTY = 3;             // Phạt gấp 3 lần nếu bắn tham số rác/sai chuẩn
const MAX_IP_MAP_SIZE = 5_000;
const MAX_URL_LENGTH = 1_024;
const MAX_POST_BODY_BYTES = 16_384;            // Tối đa 16 KB JSON
const MAX_UA_LENGTH = 512;
const MAX_PNG_RENDER_SIZE = 1_200;             // PNG 8-bit Indexed tối đa 1200px (< 10ms CPU Cloudflare Free)
const MAX_SVG_RENDER_SIZE = 2_000;             // Vector SVG hỗ trợ tới 2000px
const EMPTY_SCHEMA = { keyToSlot: new Map(), allKeys: [] };
const BLOCKED_SCANNER_UA_RE =
  /(?:sqlmap|nikto|nuclei|masscan|zgrab|gobuster|dirbuster|ffuf|wfuzz|acunetix|nessus|havij|appscan)/i;

/**
 * Chuẩn hóa IP máy khách: gộp dải IPv6 theo prefix /64 để chống tấn công xoay vòng hàng tỷ IPv6 miễn phí.
 */
export function normalizeClientIp(rawIp) {
  if (!rawIp || typeof rawIp !== "string") return "unknown";
  const ip = rawIp.trim().split("%")[0];
  if (!ip.includes(":")) return ip;
  const v4Mapped = ip.match(/^::ffff:(\d+\.\d+\.\d+\.\d+)$/i);
  if (v4Mapped) return v4Mapped[1];

  const parts = ip.split("::");
  if (parts.length > 2) return ip.toLowerCase();
  const left = parts[0] ? parts[0].split(":") : [];
  const right = parts.length === 2 && parts[1] ? parts[1].split(":") : [];
  const missing = Math.max(0, 8 - left.length - right.length);
  const full = [...left, ...Array(missing).fill("0000"), ...right];
  if (full.length < 4) return ip.toLowerCase();
  return full.slice(0, 4).map((h) => h.toLowerCase().padStart(4, "0")).join(":") + "::/64";
}

function consumeRateLimit(ip, cost = 1, accountKey = null) {
  const now = Date.now();
  let record = ipMap.get(ip);

  if (!record || now - record.startTime >= RATE_LIMIT_WINDOW) {
    if (ipMap.size >= MAX_IP_MAP_SIZE) {
      for (const [k, v] of ipMap) {
        if (now - v.startTime >= RATE_LIMIT_WINDOW) ipMap.delete(k);
      }
      if (ipMap.size >= MAX_IP_MAP_SIZE) {
        const oldestKey = ipMap.keys().next().value;
        if (oldestKey !== undefined) ipMap.delete(oldestKey);
      }
    }
    record = { used: 0, startTime: now, accounts: new Set() };
    ipMap.set(ip, record);
  }

  const resetSec = Math.max(1, Math.ceil((record.startTime + RATE_LIMIT_WINDOW - now) / 1000));
  if (accountKey && !record.accounts.has(accountKey) && record.accounts.size >= MAX_DISTINCT_ACCOUNTS_PER_WINDOW) {
    record.used = MAX_TOKENS_PER_WINDOW;
    return { allowed: false, remaining: 0, resetSec, reason: "distinct_accounts" };
  }

  if (record.used + cost > MAX_TOKENS_PER_WINDOW) {
    record.used = MAX_TOKENS_PER_WINDOW;
    return { allowed: false, remaining: 0, resetSec, reason: "tokens" };
  }

  record.used += cost;
  if (accountKey) record.accounts.add(accountKey);
  return {
    allowed: true,
    remaining: Math.max(0, MAX_TOKENS_PER_WINDOW - record.used),
    resetSec,
    reason: null
  };
}

function getRateLimitHeaders(rl) {
  if (!rl) return {};
  return {
    "X-RateLimit-Limit": String(MAX_TOKENS_PER_WINDOW),
    "X-RateLimit-Remaining": String(rl.remaining),
    "X-RateLimit-Reset": String(rl.resetSec)
  };
}

// ============================================================================
// 7. CÁC HÀM PARSE GIÁ TRỊ THAM SỐ NGHIÊM NGẶT (KHÔNG CLAMP / KHÔNG FALLBACK NGẦM)
// ============================================================================
function parseBooleanOption(slotEntry, defaultVal) {
  if (!slotEntry || slotEntry.value === undefined || slotEntry.value === null) return defaultVal;
  const v = slotEntry.value;
  if (typeof v === "boolean") return v;
  const s = String(v).trim().toLowerCase();
  if (s === "1" || s === "true") return true;
  if (s === "0" || s === "false") return false;
  throw new ViqrError(
    "qr.invalid_param",
    `Tham số '${slotEntry.key}' chỉ chấp nhận '1', '0', 'true' hoặc 'false'.`,
    400,
    slotEntry.key
  );
}

function parseStrictRenderSize(slotEntry, defaultSize = 360, maxSize = MAX_SVG_RENDER_SIZE) {
  if (!slotEntry || slotEntry.value === undefined || slotEntry.value === null) return defaultSize;
  const v = slotEntry.value;
  if (typeof v === "boolean" || (typeof v === "number" && !Number.isInteger(v))) {
    throw new ViqrError("qr.invalid_render_size", undefined, 400, slotEntry.key);
  }
  const raw = String(v).trim();
  if (!/^\d+$/.test(raw)) {
    throw new ViqrError("qr.invalid_render_size", undefined, 400, slotEntry.key);
  }
  const n = Number(raw);
  if (!Number.isInteger(n) || n < 100 || n > maxSize) {
    const customMsg =
      maxSize === MAX_PNG_RENDER_SIZE
        ? `Kích thước ảnh PNG (size) phải là số nguyên từ 100 đến ${MAX_PNG_RENDER_SIZE} (ảnh vector SVG hỗ trợ tới ${MAX_SVG_RENDER_SIZE}).`
        : undefined;
    throw new ViqrError("qr.invalid_render_size", customMsg, 400, slotEntry.key);
  }
  return n;
}

const SAFE_STORE_LABEL_RE =
  /^[A-Za-z0-9ÀÁÂÃÈÉÊÌÍÒÓÔÕÙÚÝàáâãèéêìíòóôõùúýĂăĐđĨĩŨũƠơƯưẠạẢảẤấẦầẨẩẪẫẬậẮắẰằẲẳẴẵẶặẸẹẺẻẼẽẾếỀềỂểỄễỆệỈỉỊịỌọỎỏỐốỒồỔổỖỗỘộỚớỜờỞởỠỡỢợỤụỦủỨứỪừỬửỮữỰựỲỳỴỵỶỷỸỹ .,'&()+%#\/_-]+$/;

function formatVndDot(amountStr) {
  return String(amountStr).replace(/\B(?=(\d{3})+(?!\d))/g, ".");
}

function validateAndNormalizeGenerateSlots(slots, defaultFormat) {
  // 1. Bắt buộc phải có cả bank và account_no
  const missing = [];
  if (
    !slots.bank ||
    slots.bank.value === undefined ||
    slots.bank.value === null ||
    (typeof slots.bank.value === "string" && slots.bank.value.trim() === "")
  ) {
    missing.push(slots.bank ? slots.bank.key : "bank");
  }
  if (
    !slots.accountNo ||
    slots.accountNo.value === undefined ||
    slots.accountNo.value === null ||
    (typeof slots.accountNo.value === "string" && slots.accountNo.value.trim() === "")
  ) {
    missing.push(slots.accountNo ? slots.accountNo.key : "account_no");
  }
  if (missing.length > 0) {
    throw new ViqrError(
      "qr.missing_param",
      `Thiếu tham số bắt buộc: ${missing.join(", ")}.`,
      400,
      missing[0]
    );
  }

  // 2. Kiểm tra ngân hàng trong danh mục 76 ngân hàng chuẩn NAPAS
  const bankInfo = resolveBankStrict(slots.bank.value, slots.bank.key);

  // 3. Kiểm tra format ('image' | 'json')
  let format = defaultFormat;
  if (slots.format && slots.format.value !== undefined && slots.format.value !== null) {
    if (typeof slots.format.value !== "string") {
      throw new ViqrError("qr.invalid_format", undefined, 400, slots.format.key);
    }
    const f = slots.format.value.trim().toLowerCase();
    if (f !== "image" && f !== "json") {
      throw new ViqrError("qr.invalid_format", undefined, 400, slots.format.key);
    }
    format = f;
  }

  // 4. Kiểm tra type ('svg' | 'png' | 'escpos')
  let imgType = "svg";
  if (slots.imgType && slots.imgType.value !== undefined && slots.imgType.value !== null) {
    if (typeof slots.imgType.value !== "string") {
      throw new ViqrError("qr.invalid_image_type", undefined, 400, slots.imgType.key);
    }
    const tp = slots.imgType.value.trim().toLowerCase();
    if (tp !== "svg" && tp !== "png" && tp !== "escpos") {
      throw new ViqrError(
        "qr.invalid_image_type",
        "Định dạng ảnh (type) chỉ chấp nhận 'svg', 'png' hoặc 'escpos'.",
        400,
        slots.imgType.key
      );
    }
    imgType = tp;
  }

  // 5. Kiểm tra size (PNG: 100..1200, SVG/JSON: 100..2000), ecl (L|M|Q|H), footer (boolean)
  const maxAllowedSize = format === "image" && imgType === "png" ? MAX_PNG_RENDER_SIZE : MAX_SVG_RENDER_SIZE;
  const targetSize = parseStrictRenderSize(slots.size, 360, maxAllowedSize);

  let ecl = "M";
  if (slots.ecl && slots.ecl.value !== undefined && slots.ecl.value !== null) {
    if (typeof slots.ecl.value !== "string") {
      throw new ViqrError("qr.invalid_ecl", undefined, 400, slots.ecl.key);
    }
    const e = slots.ecl.value.trim().toUpperCase();
    if (e !== "L" && e !== "M" && e !== "Q" && e !== "H") {
      throw new ViqrError("qr.invalid_ecl", undefined, 400, slots.ecl.key);
    }
    ecl = e;
  }

  const showFooter = parseBooleanOption(slots.footer, true);
  const showInfo = parseBooleanOption(slots.showInfo, false);

  // 6. Kiểm tra account_name, store & max_info_len (hỗ trợ cả chuỗi NFD trên macOS/iOS và chống nhúng link lạ)
  let formattedAccountName = "";
  if (slots.accountName && slots.accountName.value !== undefined && slots.accountName.value !== null) {
    if (typeof slots.accountName.value !== "string") {
      throw new ViqrError("qr.invalid_param", `Tham số '${slots.accountName.key}' phải là chuỗi ký tự.`, 400, slots.accountName.key);
    }
    const rawName = slots.accountName.value.trim();
    if (rawName.length > 150) {
      throw new ViqrError("qr.invalid_param", "Tên chủ tài khoản tối đa 50 ký tự.", 400, slots.accountName.key);
    }
    if (rawName) {
      assertSafePaymentText(rawName, slots.accountName.key, "qr.invalid_param");
      formattedAccountName = normalizeVietText(rawName).toUpperCase();
      if (!formattedAccountName || !/^[A-Z0-9 .,'&()+/ -]+$/.test(formattedAccountName)) {
        throw new ViqrError(
          "qr.invalid_param",
          "Tên chủ tài khoản chứa ký tự đặc biệt không hợp lệ theo chuẩn ngân hàng.",
          400,
          slots.accountName.key
        );
      }
      assertSafePaymentText(formattedAccountName, slots.accountName.key, "qr.invalid_param");
      if (formattedAccountName.length > 50) {
        throw new ViqrError("qr.invalid_param", "Tên chủ tài khoản tối đa 50 ký tự.", 400, slots.accountName.key);
      }
    }
  }

  let formattedStore = "";
  if (slots.store && slots.store.value !== undefined && slots.store.value !== null) {
    if (typeof slots.store.value !== "string") {
      throw new ViqrError("qr.invalid_param", `Tham số '${slots.store.key}' phải là chuỗi ký tự.`, 400, slots.store.key);
    }
    const rawStore = slots.store.value.trim();
    if (rawStore.length > 150) {
      throw new ViqrError("qr.invalid_param", "Tên cửa hàng / điểm thu (store) tối đa 50 ký tự.", 400, slots.store.key);
    }
    if (rawStore) {
      assertSafePaymentText(rawStore, slots.store.key, "qr.invalid_param");
      const asciiCheck = normalizeVietText(rawStore);
      assertSafePaymentText(asciiCheck, slots.store.key, "qr.invalid_param");
      formattedStore = rawStore.normalize("NFC").replace(/\s+/g, " ").trim();
      if (!formattedStore || !SAFE_STORE_LABEL_RE.test(formattedStore)) {
        throw new ViqrError(
          "qr.invalid_param",
          "Tên cửa hàng / điểm thu (store) chứa ký tự đặc biệt không hợp lệ.",
          400,
          slots.store.key
        );
      }
      if (formattedStore.length > 50) {
        throw new ViqrError("qr.invalid_param", "Tên cửa hàng / điểm thu (store) tối đa 50 ký tự.", 400, slots.store.key);
      }
    }
  }

  let maxInfoLen = 50;
  if (slots.maxInfoLen && slots.maxInfoLen.value !== undefined && slots.maxInfoLen.value !== null) {
    const mv = slots.maxInfoLen.value;
    if (typeof mv === "boolean" || (typeof mv === "number" && !Number.isInteger(mv))) {
      throw new ViqrError("qr.invalid_param", "Giới hạn max_info_len phải là số nguyên từ 1 đến 95.", 400, slots.maxInfoLen.key);
    }
    const rawMax = String(mv).trim();
    if (!/^\d+$/.test(rawMax)) {
      throw new ViqrError("qr.invalid_param", "Giới hạn max_info_len phải là số nguyên từ 1 đến 95.", 400, slots.maxInfoLen.key);
    }
    maxInfoLen = Number(rawMax);
    if (maxInfoLen < 1 || maxInfoLen > 95) {
      throw new ViqrError("qr.invalid_param", "Giới hạn max_info_len phải là số nguyên từ 1 đến 95.", 400, slots.maxInfoLen.key);
    }
  }

  // 7. Xây dựng & kiểm tra nghiêm ngặt chuỗi EMVCo / NAPAS247
  const qrResult = buildViqrPayload({
    bankBin: bankInfo.bin,
    accountNo: slots.accountNo.value,
    amount: slots.amount ? slots.amount.value : undefined,
    description: slots.description ? slots.description.value : undefined,
    billNumber: slots.billNumber ? slots.billNumber.value : undefined,
    referenceLabel: slots.referenceLabel ? slots.referenceLabel.value : undefined,
    serviceType: slots.serviceType ? slots.serviceType.value : "account",
    maxPurposeLength: maxInfoLen,
    fieldNames: {
      bank: slots.bank.key,
      accountNo: slots.accountNo.key,
      amount: slots.amount ? slots.amount.key : "amount",
      description: slots.description ? slots.description.key : "info",
      billNumber: slots.billNumber ? slots.billNumber.key : "bill_no",
      referenceLabel: slots.referenceLabel ? slots.referenceLabel.key : "ref",
      serviceType: slots.serviceType ? slots.serviceType.key : "service",
      maxInfoLen: slots.maxInfoLen ? slots.maxInfoLen.key : "max_info_len"
    }
  });

  let paper = 80;
  if (slots.paper && slots.paper.value !== undefined && slots.paper.value !== null) {
    const pv = slots.paper.value;
    if (typeof pv === "boolean" || (typeof pv === "number" && !Number.isInteger(pv))) {
      throw new ViqrError("qr.invalid_param", "Khổ giấy nhiệt (paper) chỉ chấp nhận 58 hoặc 80 (mm).", 400, slots.paper.key);
    }
    const rawPaper = String(pv).trim();
    if (rawPaper !== "58" && rawPaper !== "80") {
      throw new ViqrError("qr.invalid_param", "Khổ giấy nhiệt (paper) chỉ chấp nhận 58 hoặc 80 (mm).", 400, slots.paper.key);
    }
    paper = Number(rawPaper);
  }
  const cut = parseBooleanOption(slots.cut, true);

  let sig = null;
  if (slots.sig && slots.sig.value !== undefined && slots.sig.value !== null) {
    if (typeof slots.sig.value !== "string") {
      throw new ViqrError("qr.invalid_param", `Tham số '${slots.sig.key}' phải là chuỗi ký tự.`, 400, slots.sig.key);
    }
    const rawSig = slots.sig.value.trim();
    if (rawSig.length > 0) {
      if (rawSig.length > 128 || !/^[A-Za-z0-9_-]+$/.test(rawSig)) {
        throw new ViqrError("qr.invalid_signature", undefined, 403, slots.sig.key);
      }
      sig = rawSig;
    }
  }

  let kid = null;
  if (slots.kid && slots.kid.value !== undefined && slots.kid.value !== null) {
    if (typeof slots.kid.value !== "string") {
      throw new ViqrError("qr.invalid_param", `Tham số '${slots.kid.key}' phải là chuỗi ký tự.`, 400, slots.kid.key);
    }
    const rawKid = slots.kid.value.trim();
    if (rawKid.length > 0) {
      if (!/^[A-Za-z0-9_-]{4,32}$/.test(rawKid)) {
        throw new ViqrError(
          "qr.invalid_param",
          "Mã định danh khóa (kid) chỉ chấp nhận 4–32 ký tự chữ, số, '-' hoặc '_'.",
          400,
          slots.kid.key
        );
      }
      kid = rawKid;
    }
  }

  let exp = null;
  if (slots.exp && slots.exp.value !== undefined && slots.exp.value !== null) {
    const ev = slots.exp.value;
    if (typeof ev === "boolean" || (typeof ev === "number" && !Number.isInteger(ev))) {
      throw new ViqrError("qr.invalid_param", "Thời hạn (exp) phải là Unix timestamp nguyên dương (giây).", 400, slots.exp.key);
    }
    const rawExp = String(ev).trim();
    if (!/^\d+$/.test(rawExp)) {
      throw new ViqrError("qr.invalid_param", "Thời hạn (exp) phải là Unix timestamp nguyên dương (giây).", 400, slots.exp.key);
    }
    const nExp = Number(rawExp);
    if (!Number.isSafeInteger(nExp) || nExp <= 0) {
      throw new ViqrError("qr.invalid_param", "Thời hạn (exp) phải là Unix timestamp nguyên dương (giây).", 400, slots.exp.key);
    }
    exp = nExp;
  }

  return {
    bankInfo,
    qrResult,
    formattedAccountName,
    formattedStore,
    format,
    imgType,
    targetSize,
    ecl,
    showFooter,
    showInfo,
    paper,
    cut,
    sig,
    kid,
    exp
  };
}

// ============================================================================
// 8. GIAO DIỆN HƯỚNG DẪN SỬ DỤNG
// ============================================================================
const VIQR_FAVICON_SVG = `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 36 36"><defs><linearGradient id="g" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="#005994"/><stop offset="1" stop-color="#0284c7"/></linearGradient></defs><rect width="36" height="36" rx="9" fill="url(#g)"/><path d="M7 12V8.5A1.5 1.5 0 0 1 8.5 7H12M24 7h3.5A1.5 1.5 0 0 1 29 8.5V12M7 24v3.5A1.5 1.5 0 0 0 8.5 29H12M24 29h3.5a1.5 1.5 0 0 0 1.5-1.5V24" fill="none" stroke="#ffffff" stroke-opacity=".55" stroke-width="2" stroke-linecap="round"/><path d="M13.5 13a4.2 4.5 0 1 0 0 9 4.2 4.5 0 1 0 0-9zm1.2 6.5l2.5 2.7M20.5 22v-9h3.2a2.5 2.5 0 0 1 0 5h-3.2m2.5 0l2.7 4" fill="none" stroke="#ffffff" stroke-width="2.3" stroke-linecap="round" stroke-linejoin="round"/></svg>`;

function resolveSeoContext(domain, env = null) {
  const cleanDomain = String(domain || "http://localhost").replace(/\/+$/, "");
  const hostOnly = cleanDomain.replace(/^https?:\/\//i, "").split("/")[0].split(":")[0].toLowerCase() || "localhost";
  const envCanonical = typeof env?.CANONICAL_ORIGIN === "string" && env.CANONICAL_ORIGIN.trim()
    ? env.CANONICAL_ORIGIN.trim().replace(/\/+$/, "")
    : null;
  const envNoindex = env?.SEO_NOINDEX === "1" || String(env?.SEO_NOINDEX || "").trim().toLowerCase() === "true";
  const isWorkersDev = hostOnly.endsWith(".workers.dev");
  const canonicalOrigin = envCanonical || cleanDomain;
  const robotsContent = envNoindex || (isWorkersDev && !envCanonical) ? "noindex, follow" : "index, follow";
  return { hostOnly, canonicalOrigin, robotsContent };
}

function renderDocsHtml(domain, seoCtx = null) {
  const popularBanks = [
    "MB", "VCB", "TCB", "ACB", "VPB", "ICB", "BIDV", "VBA", "AGR", "TPB",
    "STB", "VIB", "MSB", "SHB", "OCB", "HDB", "LPB", "SEAB", "EIB", "VCCB",
    "CAKE", "TIMO", "MOMO", "ZALOPAY"
  ];
  const bankTagsHtml = popularBanks.map((c) => `<code>${c}</code>`).join(" ");
  const seo = seoCtx || resolveSeoContext(domain);
  const hostOnly = seo.hostOnly || "localhost";
  const canonicalOrigin = seo.canonicalOrigin;
  const robotsContent = seo.robotsContent;
  const canonicalHome = `${canonicalOrigin}/`;
  const ogImageUrl = `${canonicalOrigin}/?bank=MB&acc=0123456789&amount=50000&addInfo=ViQR%20Demo&show_info=1&holder=VIQR%20247&store=NAPAS%20EMVCo&type=png&size=600`;
  const seoTitle = "ViQR — Tạo mã QR chuyển khoản ngân hàng 24/7 miễn phí (EMVCo / NAPAS)";
  const seoDesc = "Công cụ và API miễn phí tạo & giải mã mã QR chuyển khoản nhanh 24/7 chuẩn EMVCo / NAPAS cho 76 ngân hàng Việt Nam. Hỗ trợ SVG, PNG, in bill nhiệt ESC/POS, ký URL HMAC-SHA256 và Zero-Logging.";
  const jsonLd = JSON.stringify({
    "@context": "https://schema.org",
    "@graph": [
      {
        "@type": "WebApplication",
        name: "ViQR",
        url: canonicalHome,
        applicationCategory: "FinanceApplication",
        operatingSystem: "All",
        inLanguage: "vi",
        description: seoDesc,
        offers: { "@type": "Offer", price: "0", priceCurrency: "VND" }
      },
      {
        "@type": "FAQPage",
        mainEntity: [
          {
            "@type": "Question",
            name: "ViQR hỗ trợ những ngân hàng và ví điện tử nào?",
            acceptedAnswer: {
              "@type": "Answer",
              text: `ViQR hỗ trợ đầy đủ 76 ngân hàng và ví điện tử tại Việt Nam theo danh mục mã BIN chuẩn NAPAS (trong đó có ${TRANSFER_BANK_COUNT} đơn vị hỗ trợ chuyển khoản nhanh 24/7), kèm API tra cứu /banks.`
            }
          },
          {
            "@type": "Question",
            name: "Tạo mã QR trên ViQR có mất phí hoặc lưu trữ thông tin tài khoản không?",
            acceptedAnswer: {
              "@type": "Answer",
              text: "ViQR hoàn toàn miễn phí và vận hành theo nguyên tắc Zero-Logging: mọi dữ liệu tạo QR đều được xử lý tức thời trong bộ nhớ và không lưu vào cơ sở dữ liệu."
            }
          },
          {
            "@type": "Question",
            name: "Làm sao chống kẻ gian tự ý sửa số tài khoản hoặc số tiền trên link QR?",
            acceptedAnswer: {
              "@type": "Answer",
              text: "Bạn có thể dùng API POST /keys để nhận cặp khóa riêng và POST /sign để ký URL bằng HMAC-SHA256 kèm thời hạn (ttl/exp). Khi tham số bị chỉnh sửa, máy chủ chặn ngay với mã lỗi 403."
            }
          },
          {
            "@type": "Question",
            name: "ViQR có hỗ trợ máy in hóa đơn nhiệt POS không?",
            acceptedAnswer: {
              "@type": "Answer",
              text: "Có. Chỉ cần thêm tham số type=escpos (tùy chọn khổ giấy paper=58 hoặc 80mm, cut=1|0), hệ thống xuất thẳng luồng lệnh raster GS v 0 hoặc chuỗi escpos_base64 trong JSON."
            }
          }
        ]
      }
    ]
  }).replace(/<\//g, "<\\/");
  const contactEmail = `info@${hostOnly}`;
  const banksJson = JSON.stringify(
    BANK_LIST.map((b) => ({ c: b.code, s: b.shortName, n: b.name, b: b.bin, t: b.transferSupported ? 1 : 0 }))
  );

  return `<!DOCTYPE html>
<html lang="vi">
<head>
    <meta charset="UTF-8">
    <meta name="viewport" content="width=device-width, initial-scale=1.0">
    <title>${seoTitle}</title>
    <meta name="description" content="${seoDesc}">
    <meta name="robots" content="${robotsContent}">
    <link rel="canonical" href="${canonicalHome}">
    <link rel="icon" type="image/svg+xml" href="/favicon.svg" />
    <meta property="og:type" content="website">
    <meta property="og:locale" content="vi_VN">
    <meta property="og:site_name" content="ViQR">
    <meta property="og:url" content="${canonicalHome}">
    <meta property="og:title" content="${seoTitle}">
    <meta property="og:description" content="${seoDesc}">
    <meta property="og:image" content="${ogImageUrl.replace(/&/g, "&amp;")}">
    <meta property="og:image:type" content="image/png">
    <meta property="og:image:alt" content="Mã QR chuyển khoản ngân hàng ViQR chuẩn EMVCo NAPAS 24/7">
    <meta name="twitter:card" content="summary_large_image">
    <meta name="twitter:title" content="${seoTitle}">
    <meta name="twitter:description" content="${seoDesc}">
    <meta name="twitter:image" content="${ogImageUrl.replace(/&/g, "&amp;")}">
    <script type="application/ld+json">${jsonLd}</script>
    <style>
        * { box-sizing: border-box; }
        body { font-family: -apple-system, BlinkMacSystemFont, "Segoe UI", Inter, Roboto, sans-serif; max-width: 920px; margin: 0 auto; padding: 28px 16px 48px; color: #0f172a; line-height: 1.55; background: #f1f5f9; -webkit-font-smoothing: antialiased; }
        .shell { background: #ffffff; padding: 28px; border-radius: 18px; box-shadow: 0 10px 30px rgba(15,23,42,0.06), 0 1px 3px rgba(15,23,42,0.04); }
        @media (max-width: 600px) { .shell { padding: 20px 16px; border-radius: 14px; } }
        .topbar { display: flex; align-items: center; justify-content: space-between; gap: 12px; flex-wrap: wrap; padding-bottom: 20px; border-bottom: 1px solid #f1f5f9; }
        .brand { display: flex; align-items: center; gap: 10px; }
        .brand-logo { width: 36px; height: 36px; flex-shrink: 0; display: inline-flex; align-items: center; justify-content: center; }
        .brand-title { font-size: 21px; font-weight: 800; color: #0f172a; letter-spacing: -0.4px; margin: 0; }
        .brand-sub { font-size: 12px; color: #64748b; margin: 2px 0 0; }
        .seo-grid { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 12px; margin-top: 22px; }
        @media (max-width: 600px) { .seo-grid { grid-template-columns: minmax(0, 1fr); } }
        .seo-card { background: #f8fafc; border: 1px solid #e2e8f0; border-radius: 12px; padding: 13px 15px; }
        .seo-card h3 { font-size: 13.5px; font-weight: 700; color: #0f172a; margin: 0 0 4px; }
        .seo-card p { font-size: 12.5px; color: #475569; margin: 0; line-height: 1.55; }
        .faq-box { margin-top: 20px; padding-top: 18px; border-top: 1px solid #f1f5f9; }
        .faq-box h2 { font-size: 15px; font-weight: 700; color: #0f172a; margin: 0 0 10px; }
        .faq-item { margin-bottom: 10px; }
        .faq-item h3 { font-size: 13px; font-weight: 700; color: #1e293b; margin: 0 0 3px; }
        .faq-item p { font-size: 12.5px; color: #475569; margin: 0; line-height: 1.55; }
        .badge-247 { font-size: 11px; font-weight: 700; color: #0369a1; background: #e0f2fe; padding: 2px 8px; border-radius: 999px; }
        .studio { display: grid; grid-template-columns: minmax(0, 1fr) 280px; gap: 26px; margin-top: 22px; align-items: start; }
        .studio > * { min-width: 0; }
        @media (max-width: 760px) { .studio { grid-template-columns: minmax(0, 1fr); } }
        .form-grid { display: grid; grid-template-columns: minmax(0, 1fr) minmax(0, 1fr); gap: 14px; }
        .form-grid > * { min-width: 0; }
        @media (max-width: 540px) { .form-grid { grid-template-columns: minmax(0, 1fr); } }
        .field { display: flex; flex-direction: column; gap: 5px; }
        .field.full { grid-column: 1 / -1; }
        .lbl { font-size: 12.5px; font-weight: 600; color: #334155; display: flex; justify-content: space-between; align-items: center; gap: 6px; }
        .hint { font-weight: 500; color: #64748b; font-size: 11.5px; }
        .ctrl { width: 100%; height: 38px; padding: 0 11px; border: 1px solid #cbd5e1; border-radius: 9px; font-size: 13.5px; color: #0f172a; background: #fff; font-family: inherit; transition: border-color 0.15s, box-shadow 0.15s; }
        .ctrl:focus { outline: none; border-color: #005994; box-shadow: 0 0 0 3px rgba(0,89,148,0.12); }
        .seg-inline { border: 1px solid #cbd5e1; border-radius: 6px; font-size: 11.5px; padding: 1px 6px; height: 22px; background: #f8fafc; color: #334155; font-weight: 600; cursor: pointer; }
        .bank-box { display: flex; gap: 6px; }
        .bank-search { width: 92px; flex-shrink: 0; }
        .chips { display: flex; flex-wrap: wrap; gap: 6px; margin-top: 2px; min-height: 0; }
        .chip { border: 1px solid #e2e8f0; background: #f8fafc; color: #0f172a; font-size: 11.5px; font-weight: 600; padding: 3px 9px; border-radius: 999px; cursor: pointer; transition: all 0.12s; }
        .chip:hover { background: #e0f2fe; border-color: #7dd3fc; color: #0369a1; }
        .toggles { grid-column: 1 / -1; display: flex; flex-wrap: wrap; gap: 12px 18px; align-items: center; padding: 4px 0 2px; font-size: 13px; font-weight: 600; color: #334155; }
        .toggles label { display: inline-flex; align-items: center; gap: 7px; cursor: pointer; user-select: none; }
        .toggles input[type="checkbox"] { width: 16px; height: 16px; accent-color: #005994; cursor: pointer; margin: 0; }
        .fmt-group { margin-left: auto; display: inline-flex; align-items: center; gap: 6px; }
        @media (max-width: 540px) { .fmt-group { margin-left: 0; width: 100%; } }
        .drawer { grid-column: 1 / -1; display: none; grid-template-columns: minmax(0, 1fr) minmax(0, 1fr); gap: 12px; background: #f8fafc; border: 1px solid #e2e8f0; padding: 13px; border-radius: 10px; }
        .drawer.open { display: grid; }
        @media (max-width: 540px) { .drawer.open { grid-template-columns: minmax(0, 1fr); } }
        .link-bar { margin-top: 16px; display: flex; flex-wrap: wrap; gap: 8px; align-items: center; background: #f8fafc; border: 1px solid #e2e8f0; padding: 6px 6px 6px 12px; border-radius: 10px; }
        .link-input { flex: 1 1 200px; min-width: 0; border: none; background: transparent; font-family: ui-monospace, SFMono-Regular, Consolas, monospace; font-size: 12px; color: #334155; outline: none; }
        .link-btns { display: inline-flex; gap: 6px; margin-left: auto; }
        .preview-pane { background: #f8fafc; border: 1px solid #e2e8f0; border-radius: 14px; padding: 16px; text-align: center; position: sticky; top: 16px; }
        .qr-frame { background: #fff; border-radius: 12px; padding: 10px; box-shadow: 0 2px 10px rgba(15,23,42,0.05); min-height: 240px; display: flex; align-items: center; justify-content: center; }
        .qr-frame img { display: block; width: 100%; max-width: 240px; height: auto; border-radius: 6px; transition: opacity 0.18s; }
        .qr-frame img.loading { opacity: 0.45; }
        .qr-actions { display: grid; grid-template-columns: 1fr 1fr; gap: 8px; margin-top: 12px; }
        .btn { border: none; height: 36px; padding: 0 13px; border-radius: 8px; font-size: 13px; font-weight: 600; cursor: pointer; display: inline-flex; align-items: center; justify-content: center; gap: 6px; transition: background 0.15s, transform 0.08s; text-decoration: none; white-space: nowrap; font-family: inherit; }
        .btn:active { transform: scale(0.98); }
        .btn-primary { background: #005994; color: #fff; }
        .btn-primary:hover { background: #004777; }
        .btn-soft { background: #fff; color: #0f172a; border: 1px solid #cbd5e1; }
        .btn-soft:hover { background: #f1f5f9; }
        .btn-sm { height: 30px; padding: 0 10px; font-size: 12px; border-radius: 7px; }
        .btn-ai { background: #0f172a; color: #fff; height: 34px; font-size: 12.5px; }
        .btn-ai:hover { background: #1e293b; }
        .err-box { display: none; margin-top: 10px; padding: 8px 10px; border-radius: 8px; background: #fef2f2; border: 1px solid #fecaca; color: #b91c1c; font-size: 12px; text-align: left; }
        details.dev-docs { margin-top: 26px; border-top: 1px solid #f1f5f9; padding-top: 18px; }
        details.dev-docs > summary { list-style: none; cursor: pointer; font-size: 14.5px; font-weight: 700; color: #334155; display: flex; align-items: center; justify-content: space-between; padding: 8px 12px; border-radius: 9px; background: #f8fafc; border: 1px solid #e2e8f0; user-select: none; }
        details.dev-docs > summary::-webkit-details-marker { display: none; }
        details.dev-docs > summary::after { content: "▾"; font-size: 14px; color: #64748b; transition: transform 0.2s; }
        details.dev-docs[open] > summary::after { transform: rotate(180deg); }
        .docs-body { padding-top: 14px; font-size: 13.5px; color: #334155; min-width: 0; }
        .docs-body h3 { font-size: 15px; color: #0f172a; margin: 20px 0 8px; }
        pre { background: #0f172a; color: #e2e8f0; padding: 14px; border-radius: 9px; overflow-x: auto; max-width: 100%; font-size: 12.5px; margin: 8px 0; }
        code { font-family: ui-monospace, SFMono-Regular, Consolas, monospace; color: #0369a1; background: #f1f5f9; padding: 1px 5px; border-radius: 4px; font-size: 12.5px; }
        pre code { color: #e2e8f0; background: transparent; padding: 0; }
        .table-wrap { width: 100%; overflow-x: auto; -webkit-overflow-scrolling: touch; margin-top: 8px; border-radius: 8px; border: 1px solid #e2e8f0; }
        table { width: 100%; border-collapse: collapse; font-size: 13px; }
        th, td { border-bottom: 1px solid #e2e8f0; border-right: 1px solid #e2e8f0; padding: 8px 11px; text-align: left; }
        th:last-child, td:last-child { border-right: none; }
        tr:last-child td { border-bottom: none; }
        th { background: #f8fafc; color: #0f172a; font-weight: 600; }
        .pname { font-weight: 700; color: #005994; font-family: ui-monospace, SFMono-Regular, Consolas, monospace; white-space: nowrap; }
        @media (max-width: 540px) { .pname { white-space: normal; word-break: break-word; } }
        .bank-tags code { display: inline-block; margin: 0 5px 5px 0; }
        .site-footer { margin-top: 24px; padding-top: 18px; border-top: 1px solid #e2e8f0; display: flex; flex-wrap: wrap; gap: 10px 20px; align-items: center; justify-content: space-between; font-size: 12.5px; color: #64748b; }
        .footer-links { display: flex; flex-wrap: wrap; gap: 14px; align-items: center; }
        .footer-links a { color: #005994; text-decoration: none; font-weight: 600; }
        .footer-links a:hover { text-decoration: underline; }
        details.terms-box { margin-top: 12px; }
        details.terms-box > summary { list-style: none; cursor: pointer; font-size: 12.5px; font-weight: 600; color: #475569; display: inline-flex; align-items: center; gap: 5px; user-select: none; }
        details.terms-box > summary::-webkit-details-marker { display: none; }
        details.terms-box > summary:hover { color: #005994; }
        .terms-body { margin-top: 10px; padding: 14px 16px; background: #f8fafc; border: 1px solid #e2e8f0; border-radius: 10px; font-size: 12.5px; color: #475569; line-height: 1.6; }
        .terms-body ul { margin: 0; padding-left: 0; list-style: none; }
        .terms-body li { margin-bottom: 6px; }
        .terms-body li:last-child { margin-bottom: 0; }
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
                                <input type="checkbox" id="qb-only-247" checked style="accent-color:#005994;" /> Chuyển nhanh 24/7 (${TRANSFER_BANK_COUNT})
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
                    <img id="qb-preview-img" src="${domain}/?bank=MB&amp;account_no=0123456789&amp;amount=50000&amp;addInfo=SAMPLE123" alt="Mã QR chuyển khoản ngân hàng chuẩn EMVCo NAPAS 24/7 từ ViQR" />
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
                <p>ViQR hỗ trợ đầy đủ 76 ngân hàng và ví điện tử tại Việt Nam theo danh mục mã BIN chuẩn NAPAS (trong đó có ${TRANSFER_BANK_COUNT} đơn vị hỗ trợ chuyển khoản nhanh 24/7), kèm API tra cứu <code>/banks</code>.</p>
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
                <pre><code>&lt;img src="${domain}/?bank=MB&amp;acc=0123456789&amp;amount=50000&amp;des=DON1024&amp;type=svg" alt="QR" /&gt;</code></pre>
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
                <pre><code>POST ${domain}/
Content-Type: application/json

{
  "bank": "MB",
  "account_no": "0123456789",
  "account_name": "NGUYEN VAN A",
  "amount": 50000,
  "info": "Don #1024"
}

// Phản hồi 200 OK:
{
  "code": "00",
  "data": {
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
  }
}</code></pre>

                <h3>3. Xuất dữ liệu in bill nhiệt chuẩn ESC/POS (<code>type=escpos</code>)</h3>
                <p style="font-size:12.5px;color:#64748b;">Tạo sẵn luồng lệnh <code>ESC @</code> + <code>GS v 0</code> (Raster Bit Image căn giữa) + thông tin ASCII không dấu + lệnh cắt giấy <code>GS V 66 0</code> cho khổ <code>58mm</code> (384 dots / 32 cột) hoặc <code>80mm</code> (576 dots / 48 cột).</p>
                <pre><code>// Cách A: Tải thẳng luồng binary (.bin, application/octet-stream) đẩy ra máy in LAN/USB
GET ${domain}/?bank=MB&amp;acc=0123456789&amp;amount=50000&amp;info=Don%201024&amp;store=Shop%20Q1&amp;type=escpos&amp;paper=80&amp;cut=1

// Cách B: Lấy chuỗi Base64 trong JSON cho WebUSB / WebSerial / Bluetooth POS
POST ${domain}/
{ "bank": "MB", "acc": "0123456789", "amount": 50000, "info": "Don 1024", "type": "escpos", "paper": 58, "cut": 0 }
// -> Trả thêm trường "escpos_base64": "G0AbYQ..." trong data</code></pre>

                <h3>4. Ký URL bảo mật HMAC-SHA256 chống sửa tài khoản (<code>/keys</code> &amp; <code>/sign</code>)</h3>
                <p style="font-size:12.5px;color:#64748b;">Dùng khi bạn muốn nhúng link/ảnh QR ra phía client mà vẫn đảm bảo khách hàng không thể sửa <code>acc</code>, <code>bank</code>, <code>amount</code> hay <code>info</code>. Khi tham số bị sửa, server chặn ngay với <code>403 qr.invalid_signature</code>; nếu quá hạn <code>exp</code> trả về <code>403 qr.signature_expired</code>.</p>
                <pre><code>// Bước 1 (tùy chọn nếu dùng chung server): Tự cấp cặp khóa riêng phi trạng thái
POST ${domain}/keys
// -> { "code": "00", "data": { "kid": "viqr_...", "secret": "...", "algorithm": "HMAC-SHA256" } }

// Bước 2: Ký URL thanh toán (hỗ trợ ttl tính bằng giây hoặc exp Unix timestamp, hoặc truyền secret riêng)
POST ${domain}/sign
Content-Type: application/json

{
  "bank": "MB",
  "acc": "0123456789",
  "amount": 50000,
  "info": "Don 1024",
  "kid": "viqr_...",
  "ttl": 900
}

// -> Phản hồi 200 OK:
{
  "code": "00",
  "data": {
    "signed_url": "${domain}/?bank=MB&amp;acc=0123456789&amp;amount=50000&amp;info=Don%201024&amp;kid=viqr_...&amp;exp=1796900000&amp;sig=...",
    "query": "bank=MB&amp;acc=0123456789&amp;...",
    "sig": "...",
    "kid": "viqr_...",
    "exp": 1796900000
  }
}

// Cách tự ký offline tại Backend của bạn (không cần gọi POST /sign mỗi đơn):
// canonical = "b=&lt;BIN&gt;&amp;a=&lt;ACC&gt;&amp;s=&lt;QRIBFTTA|QRIBFTTC&gt;&amp;m=&lt;AMOUNT&gt;&amp;d=&lt;INFO&gt;&amp;bl=&lt;BILL&gt;&amp;rf=&lt;REF&gt;&amp;an=&lt;NAME&gt;&amp;st=&lt;STORE&gt;&amp;exp=&lt;EXP&gt;"
// sig = Base64URL_NoPadding(HMAC_SHA256(secret, canonical))</code></pre>

                <h3>5. Tra cứu 76 ngân hàng (<code>/banks</code>) &amp; Giải mã 2 chiều (<code>/parse</code>)</h3>
                <pre><code>// Lọc 48 ngân hàng chuyển nhanh 24/7 hoặc tìm theo bí danh (VTB, AGR, OceanBank...)
GET ${domain}/banks?transfer=1
GET ${domain}/banks?q=techcombank
GET ${domain}/banks/MB

// Giải mã &amp; kiểm tra chữ ký CRC16 của chuỗi EMVCo bất kỳ (hỗ trợ GET &amp; POST)
POST ${domain}/parse
{ "qr": "00020101021238540010A000000727...", "strict_crc": true }
// -> { "code": "00", "data": { "valid": true, "bank_bin": "970422", "bank_code": "MB", "account_no": "0123456789", "amount": 50000, ... } }</code></pre>

                <div class="bank-tags" style="margin-top:10px;">
                    ${bankTagsHtml}
                    <a href="${domain}/banks" style="font-size:12.5px;color:#005994;font-weight:600;margin-left:6px;">Xem JSON 76 ngân hàng &rarr;</a>
                </div>
            </div>
        </details>

        <footer class="site-footer">
            <div>
                <span>© ViQR · Hỗ trợ miễn phí chuẩn chuyển khoản nhanh 24/7</span>
            </div>
            <div class="footer-links">
                <a href="mailto:${contactEmail}">✉ ${contactEmail}</a>
            </div>
        </footer>

        <details class="terms-box">
            <summary>📜 Điều khoản sử dụng &amp; Chính sách bảo mật</summary>
            <div class="terms-body">
                <ul>
                    <li><strong>1. Miễn trừ trách nhiệm:</strong> ViQR là công cụ kỹ thuật hỗ trợ tạo và giải mã hình ảnh QR theo chuẩn EMVCo/NAPAS 247, <strong>không phải</strong> ngân hàng hay tổ chức trung gian thanh toán. Người dùng có trách nhiệm tự kiểm tra lại chính xác tên ngân hàng, số tài khoản, số tiền và nội dung trên ứng dụng ngân hàng trước khi xác nhận chuyển tiền.</li>
                    <li><strong>2. Quyền riêng tư (Zero-Logging):</strong> Toàn bộ quá trình tạo mã QR được xử lý trực tiếp trong bộ nhớ tức thời; hệ thống không lưu trữ thông tin tài khoản ngân hàng, số tiền hay lịch sử giao dịch của người dùng vào cơ sở dữ liệu.</li>
                    <li><strong>3. Sử dụng hợp pháp &amp; Chống lạm dụng:</strong> Nghiêm cấm sử dụng dịch vụ vào mục đích lừa đảo, giả mạo, phát tán liên kết độc hại hoặc spam lưu lượng tự động. Hệ thống áp dụng giới hạn tần suất (Rate Limit) để bảo vệ tài nguyên chung cho cộng đồng.</li>
                    <li><strong>4. Liên hệ &amp; Báo lỗi:</strong> Mọi góp ý, báo lỗi hoặc yêu cầu hỗ trợ kỹ thuật vui lòng liên hệ qua Email <a href="mailto:${contactEmail}" style="color:#005994;">${contactEmail}</a>.</li>
                </ul>
            </div>
        </details>
    </div>

    <script>
        const DOMAIN = ${JSON.stringify(domain)};
        const BANKS = ${banksJson};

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

        function stripViet(s) {
            return (s || '').replace(/đ/g, 'd').replace(/Đ/g, 'D')
                .normalize('NFD').replace(/[\\u0300-\\u036f]/g, '');
        }

        function normEmvLen(s) {
            return stripViet(s).replace(/[^\\x20-\\x7E]/g, '').replace(/\\s+/g, ' ').trim().length;
        }

        function rawDigits(s) {
            return (s || '').replace(/\\D+/g, '').replace(/^0+/, '');
        }

        function fmtDots(digits) {
            return digits.replace(/\\B(?=(\\d{3})+(?!\\d))/g, '.');
        }

        function renderAmountChips(digits) {
            elChips.innerHTML = '';
            const n = Number(digits || '0');
            let list = [];
            if (digits.length >= 1 && digits.length <= 4 && n > 0) {
                for (const mul of [1000, 10000, 100000]) {
                    const val = String(n * mul);
                    if (val.length <= 10) list.push(val);
                }
            }
            for (const val of list) {
                const b = document.createElement('button');
                b.type = 'button';
                b.className = 'chip';
                b.textContent = fmtDots(val) + ' đ';
                b.addEventListener('click', () => {
                    elAmt.value = fmtDots(val);
                    elChips.innerHTML = '';
                    sync(true);
                });
                elChips.appendChild(b);
            }
        }

        function populateBanks() {
            const prev = elBank.value || 'MB';
            const only247 = elOnly247.checked;
            const kw = stripViet(elFilter.value).toUpperCase().trim();
            elBank.innerHTML = '';
            let matchedPrev = false;
            for (const b of BANKS) {
                if (only247 && !b.t) continue;
                if (kw) {
                    const hay = (b.c + ' ' + b.s + ' ' + b.b + ' ' + stripViet(b.n)).toUpperCase();
                    if (!hay.includes(kw)) continue;
                }
                const opt = document.createElement('option');
                opt.value = b.c;
                opt.textContent = b.c + ' — ' + b.s;
                if (b.c === prev) { opt.selected = true; matchedPrev = true; }
                elBank.appendChild(opt);
            }
            if (!matchedPrev && elBank.options.length > 0) elBank.selectedIndex = 0;
        }

        function buildUrl(forceType) {
            const p = [];
            const add = (k, v) => {
                if (v !== undefined && v !== null && String(v).trim() !== '') {
                    p.push(k + '=' + encodeURIComponent(String(v).trim()));
                }
            };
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
            if (elShowInfo.checked) {
                add('show_info', '1');
                add('holder', elHolder.value);
                add('store', elStore.value);
            }
            return DOMAIN + '/?' + p.join('&');
        }

        let timer = null;
        let currentValid = true;

        function sync(immediate) {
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
        }

        function refreshPreview(url) {
            if (elImg.getAttribute('data-src') === url) return;
            elImg.setAttribute('data-src', url);
            elImg.classList.add('loading');
            elErr.style.display = 'none';
            elImg.src = url;
        }

        elImg.addEventListener('load', () => {
            currentValid = true;
            elImg.classList.remove('loading');
            elErr.style.display = 'none';
        });

        elImg.addEventListener('error', async () => {
            currentValid = false;
            elImg.classList.remove('loading');
            try {
                const r = await fetch(elUrl.value);
                const j = await r.json();
                elErr.textContent = j.desc || 'Thông tin chưa hợp lệ.';
            } catch {
                elErr.textContent = 'Thông tin nhập chưa hợp lệ.';
            }
            elErr.style.display = 'block';
        });

        function flashBtn(btn, label) {
            const orig = btn.getAttribute('data-orig') || btn.textContent;
            btn.setAttribute('data-orig', orig);
            btn.textContent = label;
            setTimeout(() => { btn.textContent = orig; }, 1600);
        }

        async function copyString(str, btn, okLabel) {
            try {
                await navigator.clipboard.writeText(str);
                flashBtn(btn, okLabel);
            } catch {
                const ta = document.createElement('textarea');
                ta.value = str;
                ta.style.position = 'fixed';
                ta.style.opacity = '0';
                document.body.appendChild(ta);
                ta.select();
                document.execCommand('copy');
                document.body.removeChild(ta);
                flashBtn(btn, okLabel);
            }
        }

        $('qb-btn-download').addEventListener('click', async (e) => {
            const btn = e.currentTarget;
            if (!elAcc.value.trim() || !currentValid) return;
            const tp = 'png';
            const url = buildUrl(tp);
            const bankCode = (elBank.value || 'QR').replace(/[^A-Za-z0-9_-]/g, '');
            const accClean = elAcc.value.trim().replace(/[^A-Za-z0-9]/g, '');
            const fname = 'qr-' + bankCode + '-' + accClean + '.' + tp;
            try {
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
            } catch {
                flashBtn(btn, '⚠ Lỗi tải');
            }
        });

        $('qb-btn-copy-pic').addEventListener('click', async (e) => {
            const btn = e.currentTarget;
            if (!elAcc.value.trim() || !currentValid) return;
            try {
                if (!navigator.clipboard || !window.ClipboardItem) throw new Error('unsupported');
                const pngUrl = buildUrl('png');
                const res = await fetch(pngUrl);
                if (!res.ok) throw new Error('bad');
                const blob = await res.blob();
                await navigator.clipboard.write([new ClipboardItem({ 'image/png': blob })]);
                flashBtn(btn, '✓ Đã chép ảnh');
            } catch {
                await copyString(elUrl.value, btn, '✓ Đã chép Link');
            }
        });

        $('qb-btn-copy').addEventListener('click', (e) => copyString(elUrl.value, e.currentTarget, '✓ Đã chép'));
        $('qb-btn-copy-imgtag').addEventListener('click', (e) => {
            const esc = elUrl.value.replace(/&/g, '&amp;').replace(/"/g, '&quot;');
            copyString('<img src="' + esc + '" alt="QR" />', e.currentTarget, '✓ Đã chép');
        });

        elAmt.addEventListener('input', () => {
            const digits = rawDigits(elAmt.value).slice(0, 13);
            elAmt.value = digits ? fmtDots(digits) : '';
            renderAmountChips(digits);
            sync(false);
        });

        elFilter.addEventListener('input', () => { populateBanks(); sync(true); });
        elOnly247.addEventListener('change', () => { populateBanks(); sync(true); });
        for (const el of [elBank, elSvc, elShowInfo, elFooter, elType, elSize]) {
            el.addEventListener('change', () => sync(true));
        }
        for (const el of [elAcc, elInfo, elHolder, elStore]) {
            el.addEventListener('input', () => sync(false));
        }

        $('ai-copy-btn').addEventListener('click', (e) => {
            const promptText = \`Tôi đang sử dụng ViQR API tự chủ 100% tại địa chỉ: ${domain}
API tạo và giải mã QR chuyển khoản nhanh 24/7 chuẩn EMVCo (76 ngân hàng Việt Nam, kết xuất SVG, 8-bit PNG & in bill nhiệt ESC/POS trực tiếp, hỗ trợ ký URL HMAC-SHA256, kiểm tra tham số nghiêm ngặt).

1. GET ảnh QR trực tiếp (luôn dùng encodeURIComponent cho các giá trị văn bản):
   - URL: ${domain}/?bank=MB&acc=SO_TK&amount=SO_TIEN&des=\${encodeURIComponent('Đơn #1024')}&type=svg
   - Định dạng ảnh: type=svg (mặc định) | type=png (size 100..1200) | footer=1|0
   - Hiện chi tiết tài khoản dưới footer: thêm &show_info=1&holder=TEN_CHU_TK&store=TEN_CUA_HANG
   - Chuyển qua thẻ ATM: thêm &service=card | Lấy JSON thay ảnh: thêm &format=json

2. In bill nhiệt ESC/POS (đẩy thẳng ra máy in hóa đơn 58mm / 80mm):
   - Binary (.bin, GS v 0): GET ${domain}/?bank=MB&acc=SO_TK&amount=SO_TIEN&type=escpos&paper=80&cut=1 (paper=58|80, cut=1|0)
   - Lấy Base64 trong JSON (cho WebUSB / WebSerial / Bluetooth POS): thêm &format=json (trả về data.escpos_base64)

3. Ký URL bảo mật HMAC-SHA256 (chống sửa số tài khoản / số tiền trên URL):
   - Bước 1 (tùy chọn, lấy cặp khóa riêng): POST ${domain}/keys -> trả về { kid, secret }
   - Bước 2 (tạo URL đã ký): POST ${domain}/sign với JSON { "bank": "MB", "acc": "SO_TK", "amount": 50000, "info": "Don 1024", "kid": "...", "ttl": 900 } -> trả về data.signed_url (gắn sẵn &kid=...&exp=...&sig=...)
   - Khi khách mở URL đã ký, server tự xác thực trước khi trả ảnh (sửa tham số -> 403 qr.invalid_signature; hết hạn -> 403 qr.signature_expired).

4. POST tạo chuỗi EMVCo JSON (Content-Type: application/json, account_no bắt buộc là string):
   - URL: ${domain}/
   - Body: { "bank": "MB", "account_no": "0123456789", "amount": 50000, "info": "Đơn #1024 & ship 10%" }

5. Tiện ích:
   - Danh sách ngân hàng: GET ${domain}/banks?transfer=1 (lọc ${TRANSFER_BANK_COUNT} ngân hàng chuyển nhanh 24/7; tìm kiếm &q=...)
   - Giải mã chuỗi QR: GET ${domain}/parse?qr=CHUOI_EMVCO\`;
            copyString(promptText, e.currentTarget, '✓ Đã chép Prompt');
        });

        populateBanks();
        sync(false);
    </script>
</body>
</html>`;
}

// ============================================================================
// 9. CLOUDFLARE WORKER ENTRYPOINT & GLOBAL ERROR MIDDLEWARE
// ============================================================================
const BASE_HEADERS = {
  "Access-Control-Allow-Origin": "*",
  "Access-Control-Allow-Methods": "GET, HEAD, POST, OPTIONS",
  "Access-Control-Allow-Headers": "Content-Type",
  "Access-Control-Expose-Headers": "ETag, X-RateLimit-Limit, X-RateLimit-Remaining, X-RateLimit-Reset, Retry-After",
  "Cross-Origin-Resource-Policy": "cross-origin",
  "X-Content-Type-Options": "nosniff",
  "Referrer-Policy": "strict-origin-when-cross-origin"
};

const IMAGE_CSP = "default-src 'none'; img-src data:; style-src 'unsafe-inline'; sandbox";
const DOCS_CSP = "default-src 'none'; connect-src 'self'; img-src 'self' data: blob:; style-src 'unsafe-inline'; script-src 'unsafe-inline'; frame-ancestors 'none'; base-uri 'none'; form-action 'none'";

function jsonResponse(payload, status = 200, extraHeaders = {}) {
  return new Response(JSON.stringify(payload), {
    status,
    headers: {
      "Content-Type": "application/json;charset=UTF-8",
      ...BASE_HEADERS,
      ...extraHeaders
    }
  });
}

function finalizeMethodResponse(response, isHead) {
  if (!isHead) return response;
  return new Response(null, { status: response.status, headers: response.headers });
}

function matchesIfNoneMatch(headerVal, etag) {
  if (!headerVal) return false;
  if (headerVal.trim() === "*") return true;
  const parts = headerVal.split(",");
  for (let i = 0; i < parts.length; i++) {
    const candidate = parts[i].trim().replace(/^W\//i, "");
    if (candidate === etag) return true;
  }
  return false;
}

/**
 * Đọc luồng stream POST theo từng chunk với giới hạn cứng 16 KB (chống tấn công Chunked-Encoding làm tràn RAM 128MB của Worker).
 */
async function readStrictJsonBody(request) {
  const ct = (request.headers.get("content-type") || "").trim();
  if (!/^application\/(?:[a-z0-9.+-]+\+)?json(?:\s*;|$)/i.test(ct)) {
    throw new ViqrError("qr.unsupported_media_type", undefined, 415);
  }

  const clHeader = request.headers.get("content-length");
  if (clHeader !== null) {
    const cl = Number(clHeader);
    if (!Number.isFinite(cl) || cl < 0) {
      throw new ViqrError("qr.invalid_param", "Header Content-Length không hợp lệ.", 400);
    }
    if (cl > MAX_POST_BODY_BYTES) {
      throw new ViqrError("qr.payload_too_large", "Body JSON vượt quá giới hạn tối đa 16 KB.", 413);
    }
  }

  if (!request.body) {
    throw new ViqrError("qr.invalid_json", "Body JSON không được để trống.", 400);
  }

  const reader = request.body.getReader();
  const chunks = [];
  let totalBytes = 0;

  try {
    while (true) {
      const { done, value } = await reader.read();
      if (done) break;
      totalBytes += value.byteLength;
      if (totalBytes > MAX_POST_BODY_BYTES) {
        await reader.cancel().catch(() => {});
        throw new ViqrError("qr.payload_too_large", "Body JSON vượt quá giới hạn tối đa 16 KB.", 413);
      }
      chunks.push(value);
    }
  } finally {
    reader.releaseLock();
  }

  if (totalBytes === 0) {
    throw new ViqrError("qr.invalid_json", "Body JSON không được để trống.", 400);
  }

  const merged = new Uint8Array(totalBytes);
  let offset = 0;
  for (const c of chunks) {
    merged.set(c, offset);
    offset += c.byteLength;
  }

  let parsed;
  try {
    parsed = JSON.parse(utf8Decoder.decode(merged));
  } catch {
    throw new ViqrError("qr.invalid_json", undefined, 400);
  }

  if (!parsed || typeof parsed !== "object" || Array.isArray(parsed)) {
    throw new ViqrError("qr.invalid_json", "Body JSON bắt buộc phải là một đối tượng (JSON Object).", 400);
  }
  return parsed;
}

const textEncoder = new TextEncoder();

function bytesToBase64Url(bytes) {
  let bin = "";
  for (let i = 0; i < bytes.length; i++) bin += String.fromCharCode(bytes[i]);
  return btoa(bin).replace(/\+/g, "-").replace(/\//g, "_").replace(/=+$/, "");
}

function bytesToBase64(bytes) {
  let bin = "";
  for (let i = 0; i < bytes.length; i++) bin += String.fromCharCode(bytes[i]);
  return btoa(bin);
}

async function hmacSha256B64Url(secret, message) {
  const key = await crypto.subtle.importKey(
    "raw",
    textEncoder.encode(secret),
    { name: "HMAC", hash: "SHA-256" },
    false,
    ["sign"]
  );
  const sig = await crypto.subtle.sign("HMAC", key, textEncoder.encode(message));
  return bytesToBase64Url(new Uint8Array(sig));
}

function constantTimeEqStr(a, b) {
  if (typeof a !== "string" || typeof b !== "string" || a.length !== b.length) return false;
  let diff = 0;
  for (let i = 0; i < a.length; i++) {
    diff |= a.charCodeAt(i) ^ b.charCodeAt(i);
  }
  return diff === 0;
}

async function deriveClientSecret(masterSecret, kid) {
  return hmacSha256B64Url(masterSecret, `viqr-client:${kid}`);
}

function generateRandomKid() {
  const bytes = new Uint8Array(10);
  crypto.getRandomValues(bytes);
  return `viqr_${bytesToBase64Url(bytes)}`;
}

function buildCanonicalSigningPayload(norm, expOverride) {
  const expStr = expOverride !== undefined && expOverride !== null
    ? String(expOverride)
    : norm.exp !== null && norm.exp !== undefined
      ? String(norm.exp)
      : "";
  return (
    `b=${norm.bankInfo.bin}` +
    `&a=${norm.qrResult.cleanAccountNo}` +
    `&s=${norm.qrResult.serviceCode}` +
    `&m=${norm.qrResult.cleanAmount}` +
    `&d=${norm.qrResult.cleanDescription}` +
    `&bl=${norm.qrResult.cleanBillNumber}` +
    `&rf=${norm.qrResult.cleanReferenceLabel}` +
    `&an=${norm.formattedAccountName}` +
    `&st=${norm.formattedStore}` +
    `&exp=${expStr}`
  );
}

async function verifyRequestSignature(norm, signingSecret, requireSignature) {
  if (!norm.sig) {
    if (requireSignature) {
      if (!signingSecret) {
        throw new ViqrError("qr.signing_not_configured", undefined, 400);
      }
      throw new ViqrError(
        "qr.invalid_signature",
        "Thiếu chữ ký bảo mật (sig) theo cấu hình máy chủ.",
        403,
        "sig"
      );
    }
    return false;
  }

  if (!signingSecret) {
    throw new ViqrError("qr.signing_not_configured", undefined, 400, "sig");
  }

  if (norm.exp !== null && norm.exp !== undefined) {
    const nowSec = Math.floor(Date.now() / 1000);
    if (norm.exp < nowSec) {
      throw new ViqrError("qr.signature_expired", undefined, 403, "exp");
    }
  }

  const effectiveSecret = norm.kid
    ? await deriveClientSecret(signingSecret, norm.kid)
    : signingSecret;
  const canonical = buildCanonicalSigningPayload(norm);
  const expectedSig = await hmacSha256B64Url(effectiveSecret, canonical);
  if (!constantTimeEqStr(expectedSig, norm.sig)) {
    throw new ViqrError("qr.invalid_signature", undefined, 403, "sig");
  }
  return true;
}

function renderEscposForNorm(norm, matrix) {
  const bankShort = normalizeVietText(norm.bankInfo.shortName);
  const accountLabel = norm.qrResult.serviceCode === "QRIBFTTC" ? "So the: " : "So TK: ";
  const amountText = norm.qrResult.cleanAmount ? `${formatVndDot(norm.qrResult.cleanAmount)} VND` : "";
  const storeAscii = normalizeVietText(norm.formattedStore);
  return renderQrEscpos(matrix, {
    paper: norm.paper,
    cut: norm.cut,
    bankShort,
    accountLabel,
    accountNo: norm.qrResult.cleanAccountNo,
    accountName: norm.formattedAccountName,
    amountText,
    description: norm.qrResult.cleanDescription,
    store: storeAscii
  });
}

function buildCanonicalCacheKey(origin, norm) {
  const u = new URL("/_cache/v1/qr", origin);
  const sp = u.searchParams;
  sp.set("b", norm.bankInfo.bin);
  sp.set("a", norm.qrResult.cleanAccountNo);
  sp.set("s", norm.qrResult.serviceCode);
  if (norm.qrResult.cleanAmount) sp.set("m", norm.qrResult.cleanAmount);
  if (norm.qrResult.cleanDescription) sp.set("d", norm.qrResult.cleanDescription);
  if (norm.qrResult.cleanBillNumber) sp.set("bl", norm.qrResult.cleanBillNumber);
  if (norm.qrResult.cleanReferenceLabel) sp.set("rf", norm.qrResult.cleanReferenceLabel);
  sp.set("fmt", norm.format);
  if (norm.format === "json") {
    sp.set("tp", norm.imgType);
    if (norm.imgType === "escpos") {
      sp.set("pp", String(norm.paper));
      sp.set("ct", norm.cut ? "1" : "0");
    }
    if (norm.formattedAccountName) sp.set("an", norm.formattedAccountName);
    if (norm.formattedStore) sp.set("st", norm.formattedStore);
  } else if (norm.imgType === "escpos") {
    sp.set("tp", "escpos");
    sp.set("pp", String(norm.paper));
    sp.set("ct", norm.cut ? "1" : "0");
    sp.set("ecl", norm.ecl);
    if (norm.formattedAccountName) sp.set("an", norm.formattedAccountName);
    if (norm.formattedStore) sp.set("st", norm.formattedStore);
  } else {
    sp.set("tp", norm.imgType);
    sp.set("sz", String(norm.targetSize));
    sp.set("ecl", norm.ecl);
    sp.set("ft", norm.showFooter ? "1" : "0");
    if (norm.showInfo) {
      sp.set("si", "1");
      if (norm.formattedAccountName) sp.set("an", norm.formattedAccountName);
      if (norm.formattedStore) sp.set("st", norm.formattedStore);
    }
  }
  return new Request(u.toString(), { method: "GET" });
}

export default {
  async fetch(request, env, ctx) {
    if (request.method === "OPTIONS") {
      return new Response(null, { status: 204, headers: BASE_HEADERS });
    }

    const clientIP = normalizeClientIp(request.headers.get("cf-connecting-ip"));
    const isHead = request.method === "HEAD";
    const effectiveMethod = isHead ? "GET" : request.method;
    let rateInfo = null;
    let chargedTokens = 0;

    try {
      const ua = request.headers.get("user-agent") || "";
      if (ua.length > MAX_UA_LENGTH || (ua && BLOCKED_SCANNER_UA_RE.test(ua))) {
        throw new ViqrError("qr.forbidden_client", undefined, 403);
      }

      if (effectiveMethod !== "GET" && effectiveMethod !== "POST") {
        throw new ViqrError("qr.method_not_allowed", undefined, 405);
      }

      if (request.url.length > MAX_URL_LENGTH) {
        throw new ViqrError("qr.payload_too_large", "Độ dài URL vượt quá giới hạn tối đa 1024 ký tự.", 414);
      }

      const url = new URL(request.url);
      const pathname = url.pathname.length > 1 ? url.pathname.replace(/\/+$/, "") : "/";
      const cache = typeof caches !== "undefined" && caches.default ? caches.default : null;

      // ----------------------------------------------------------------------
      // A. TÀI NGUYÊN HỆ THỐNG TĨNH (/favicon.ico, /favicon.svg, /robots.txt, /sitemap.xml, /health)
      // ----------------------------------------------------------------------
      if (pathname === "/favicon.ico") {
        if (effectiveMethod !== "GET") throw new ViqrError("qr.method_not_allowed", undefined, 405);
        if (url.searchParams.size > 0) extractStrictSlots(url.searchParams, true, EMPTY_SCHEMA);
        return new Response(null, {
          status: 204,
          headers: { "Cache-Control": "public, max-age=604800", ...BASE_HEADERS }
        });
      }

      if (pathname === "/favicon.svg") {
        if (effectiveMethod !== "GET") throw new ViqrError("qr.method_not_allowed", undefined, 405);
        if (url.searchParams.size > 0) extractStrictSlots(url.searchParams, true, EMPTY_SCHEMA);
        return finalizeMethodResponse(
          new Response(VIQR_FAVICON_SVG, {
            status: 200,
            headers: {
              "Content-Type": "image/svg+xml;charset=UTF-8",
              "Content-Security-Policy": IMAGE_CSP,
              "Cache-Control": "public, max-age=604800",
              ...BASE_HEADERS
            }
          }),
          isHead
        );
      }

      if (pathname === "/robots.txt") {
        if (effectiveMethod !== "GET") throw new ViqrError("qr.method_not_allowed", undefined, 405);
        if (url.searchParams.size > 0) extractStrictSlots(url.searchParams, true, EMPTY_SCHEMA);
        const seo = resolveSeoContext(url.origin, env);
        return finalizeMethodResponse(
          new Response(`User-agent: *\nAllow: /\nSitemap: ${seo.canonicalOrigin}/sitemap.xml\n`, {
            status: 200,
            headers: { "Content-Type": "text/plain;charset=UTF-8", "Cache-Control": "public, max-age=86400", ...BASE_HEADERS }
          }),
          isHead
        );
      }

      if (pathname === "/sitemap.xml") {
        if (effectiveMethod !== "GET") throw new ViqrError("qr.method_not_allowed", undefined, 405);
        if (url.searchParams.size > 0) extractStrictSlots(url.searchParams, true, EMPTY_SCHEMA);
        const seo = resolveSeoContext(url.origin, env);
        const xml =
          `<?xml version="1.0" encoding="UTF-8"?>\n` +
          `<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">\n` +
          `  <url>\n` +
          `    <loc>${seo.canonicalOrigin}/</loc>\n` +
          `    <changefreq>weekly</changefreq>\n` +
          `    <priority>1.0</priority>\n` +
          `  </url>\n` +
          `</urlset>\n`;
        return finalizeMethodResponse(
          new Response(xml, {
            status: 200,
            headers: { "Content-Type": "application/xml;charset=UTF-8", "Cache-Control": "public, max-age=86400", ...BASE_HEADERS }
          }),
          isHead
        );
      }

      if (pathname === "/health") {
        if (effectiveMethod !== "GET") throw new ViqrError("qr.method_not_allowed", undefined, 405);
        if (url.searchParams.size > 0) extractStrictSlots(url.searchParams, true, EMPTY_SCHEMA);
        return finalizeMethodResponse(
          jsonResponse({ code: "00", status: "ok", banks: BANK_LIST.length, transfer_banks: TRANSFER_BANK_COUNT }),
          isHead
        );
      }

      // ----------------------------------------------------------------------
      // B. ENDPOINT TRA CỨU NGÂN HÀNG (/banks & /banks/:binOrCode)
      // ----------------------------------------------------------------------
      if (pathname === "/banks" || pathname.startsWith("/banks/")) {
        if (effectiveMethod !== "GET") {
          throw new ViqrError("qr.method_not_allowed", "Endpoint /banks chỉ hỗ trợ phương thức GET.", 405);
        }

        if (pathname.startsWith("/banks/")) {
          if (url.searchParams.size > 0) {
            extractStrictSlots(url.searchParams, true, EMPTY_SCHEMA);
          }
          let targetKey;
          try {
            targetKey = decodeURIComponent(pathname.slice("/banks/".length));
          } catch {
            throw new ViqrError("qr.invalid_param", "Đường dẫn mã ngân hàng chứa ký tự mã hóa URL không hợp lệ.", 400, "bank");
          }
          if (!targetKey || targetKey.includes("/")) {
            throw new ViqrError("qr.route_not_found", undefined, 404);
          }
          if (MALICIOUS_CHARS_RE.test(targetKey)) {
            throw new ViqrError("qr.invalid_param", "Mã ngân hàng chứa ký tự điều khiển không hợp lệ.", 400, "bank");
          }
          const bank = findBank(targetKey);
          if (!bank) {
            throw new ViqrError("qr.bank_not_found", `Không tìm thấy thông tin ngân hàng cho mã '${targetKey}'.`, 404, "bank");
          }
          return finalizeMethodResponse(
            jsonResponse({ code: "00", data: bank }, 200, { "Cache-Control": "public, max-age=86400" }),
            isHead
          );
        }

        const slots = extractStrictSlots(url.searchParams, true, BANKS_SCHEMA);
        const transferFilter = parseBooleanOption(slots.transfer, null);
        let rawQ = "";
        if (slots.q && slots.q.value !== undefined && slots.q.value !== null) {
          if (typeof slots.q.value !== "string") {
            throw new ViqrError("qr.invalid_param", "Từ khóa tìm kiếm 'q' phải là chuỗi ký tự.", 400, "q");
          }
          rawQ = slots.q.value.trim();
        }
        if (rawQ.length > 50) {
          throw new ViqrError("qr.invalid_param", "Từ khóa tìm kiếm 'q' tối đa 50 ký tự.", 400, "q");
        }
        const qNorm = rawQ ? normalizeVietText(rawQ).toUpperCase() : "";
        const qCompact = qNorm.replace(/\s+/g, "");

        const filtered = BANK_LIST.filter((b) => {
          if (transferFilter !== null && b.transferSupported !== transferFilter) return false;
          if (!rawQ) return true;
          if (!qNorm) return false;
          const idxStr = BANK_SEARCH_INDEX.get(b.bin) || "";
          return idxStr.includes(qNorm) || (qCompact && idxStr.includes(qCompact));
        });
        return finalizeMethodResponse(
          jsonResponse(
            { code: "00", desc: `Total ${filtered.length} banks`, total: filtered.length, data: filtered },
            200,
            { "Cache-Control": "public, max-age=86400" }
          ),
          isHead
        );
      }

      // ----------------------------------------------------------------------
      // C. ENDPOINT GIẢI MÃ & XÁC THỰC CHUỖI EMVCo (/parse)
      // ----------------------------------------------------------------------
      if (pathname === "/parse") {
        let slots;
        if (effectiveMethod === "POST") {
          if (url.searchParams.size > 0) {
            throw new ViqrError("qr.unknown_param", "Khi gọi POST /parse, vui lòng truyền toàn bộ tham số trong JSON body.", 400);
          }
          const body = await readStrictJsonBody(request);
          slots = extractStrictSlots(body, false, PARSE_SCHEMA);
        } else {
          slots = extractStrictSlots(url.searchParams, true, PARSE_SCHEMA);
        }

        if (!slots.qr || slots.qr.value === undefined || slots.qr.value === null || (typeof slots.qr.value === "string" && slots.qr.value === "")) {
          throw new ViqrError("qr.missing_param", `Thiếu tham số bắt buộc: '${slots.qr ? slots.qr.key : "qr"}' (chuỗi mã EMVCo).`, 400, slots.qr ? slots.qr.key : "qr");
        }
        if (typeof slots.qr.value !== "string") {
          throw new ViqrError("qr.invalid_payload", undefined, 400, slots.qr.key);
        }
        const strictCrc = parseBooleanOption(slots.strictCrc, true);

        rateInfo = consumeRateLimit(clientIP, 1);
        if (!rateInfo.allowed) {
          throw new ViqrError("qr.rate_limited", undefined, 429);
        }
        chargedTokens = 1;

        const parsed = parseViqrPayload(slots.qr.value, { strictCrc });
        return finalizeMethodResponse(jsonResponse({ code: "00", data: parsed }, 200, getRateLimitHeaders(rateInfo)), isHead);
      }

      const signingSecret =
        typeof env?.QR_SIGNING_SECRET === "string" && env.QR_SIGNING_SECRET.trim()
          ? env.QR_SIGNING_SECRET.trim()
          : null;
      const requireSignature =
        env?.REQUIRE_SIGNATURE === "1" ||
        String(env?.REQUIRE_SIGNATURE || "").trim().toLowerCase() === "true";

      // ----------------------------------------------------------------------
      // C2. CẤP KHÓA TỰ PHỤC VỤ (/keys) & KÝ URL CHỐNG SỬA TÀI KHOẢN (/sign)
      // ----------------------------------------------------------------------
      if (pathname === "/keys") {
        if (effectiveMethod !== "POST") {
          throw new ViqrError("qr.method_not_allowed", "Endpoint /keys chỉ hỗ trợ phương thức POST.", 405);
        }
        if (url.searchParams.size > 0) {
          throw new ViqrError("qr.unknown_param", "Endpoint /keys không nhận tham số trên URL.", 400);
        }
        if (!signingSecret) {
          throw new ViqrError("qr.signing_not_configured", undefined, 400);
        }
        rateInfo = consumeRateLimit(clientIP, 2);
        if (!rateInfo.allowed) {
          throw new ViqrError("qr.rate_limited", undefined, 429);
        }
        chargedTokens = 2;

        const kid = generateRandomKid();
        const secret = await deriveClientSecret(signingSecret, kid);
        return finalizeMethodResponse(
          jsonResponse(
            {
              code: "00",
              data: { kid, secret, algorithm: "HMAC-SHA256" }
            },
            200,
            { "Cache-Control": "no-store", ...getRateLimitHeaders(rateInfo) }
          ),
          isHead
        );
      }

      if (pathname === "/sign") {
        if (effectiveMethod !== "POST") {
          throw new ViqrError("qr.method_not_allowed", "Endpoint /sign chỉ hỗ trợ phương thức POST.", 405);
        }
        if (url.searchParams.size > 0) {
          throw new ViqrError("qr.unknown_param", "Khi gọi POST /sign, vui lòng truyền toàn bộ tham số trong JSON body.", 400);
        }
        const body = await readStrictJsonBody(request);
        const slots = extractStrictSlots(body, false, SIGN_SCHEMA);
        if (slots.exp && slots.ttl) {
          throw new ViqrError("qr.duplicate_param", "Không được truyền đồng thời cả 'exp' và 'ttl'.", 400, "ttl");
        }
        const norm = validateAndNormalizeGenerateSlots(slots, "image");

        let customSecret = null;
        if (slots.secret && slots.secret.value !== undefined && slots.secret.value !== null) {
          if (typeof slots.secret.value !== "string") {
            throw new ViqrError("qr.invalid_param", `Tham số '${slots.secret.key}' phải là chuỗi ký tự.`, 400, slots.secret.key);
          }
          const rawSec = slots.secret.value.trim();
          if (rawSec.length < 16 || rawSec.length > 128) {
            throw new ViqrError("qr.invalid_param", "Khóa bí mật (secret) phải có độ dài từ 16 đến 128 ký tự.", 400, slots.secret.key);
          }
          customSecret = rawSec;
        }

        let finalExp = norm.exp;
        if (slots.ttl && slots.ttl.value !== undefined && slots.ttl.value !== null) {
          const tv = slots.ttl.value;
          if (typeof tv === "boolean" || (typeof tv === "number" && !Number.isInteger(tv))) {
            throw new ViqrError("qr.invalid_param", "Thời gian sống (ttl) phải là số nguyên dương (giây, tối đa 315360000).", 400, slots.ttl.key);
          }
          const rawTtl = String(tv).trim();
          if (!/^\d+$/.test(rawTtl)) {
            throw new ViqrError("qr.invalid_param", "Thời gian sống (ttl) phải là số nguyên dương (giây, tối đa 315360000).", 400, slots.ttl.key);
          }
          const ttlSecs = Number(rawTtl);
          if (!Number.isSafeInteger(ttlSecs) || ttlSecs <= 0 || ttlSecs > 315360000) {
            throw new ViqrError("qr.invalid_param", "Thời gian sống (ttl) phải là số nguyên dương (giây, tối đa 315360000).", 400, slots.ttl.key);
          }
          finalExp = Math.floor(Date.now() / 1000) + ttlSecs;
        }

        rateInfo = consumeRateLimit(clientIP, 1);
        if (!rateInfo.allowed) {
          throw new ViqrError("qr.rate_limited", undefined, 429);
        }
        chargedTokens = 1;

        let effectiveSecret;
        if (customSecret) {
          effectiveSecret = customSecret;
        } else if (signingSecret) {
          effectiveSecret = norm.kid ? await deriveClientSecret(signingSecret, norm.kid) : signingSecret;
        } else {
          throw new ViqrError("qr.signing_not_configured", undefined, 400);
        }

        const canonical = buildCanonicalSigningPayload(norm, finalExp);
        const sig = await hmacSha256B64Url(effectiveSecret, canonical);

        const qp = new URLSearchParams();
        qp.set("bank", norm.bankInfo.code);
        qp.set("acc", norm.qrResult.cleanAccountNo);
        if (norm.qrResult.serviceCode === "QRIBFTTC") qp.set("service", "card");
        if (norm.qrResult.cleanAmount) qp.set("amount", norm.qrResult.cleanAmount);
        if (norm.qrResult.cleanDescription) qp.set("info", norm.qrResult.cleanDescription);
        if (norm.qrResult.cleanBillNumber) qp.set("bill_no", norm.qrResult.cleanBillNumber);
        if (norm.qrResult.cleanReferenceLabel) qp.set("ref", norm.qrResult.cleanReferenceLabel);
        if (norm.formattedAccountName) qp.set("account_name", norm.formattedAccountName);
        if (norm.formattedStore) qp.set("store", norm.formattedStore);
        if (norm.showInfo) qp.set("show_info", "1");
        if (!norm.showFooter) qp.set("footer", "0");
        if (norm.imgType !== "svg") qp.set("type", norm.imgType);
        if (norm.imgType === "escpos") {
          if (norm.paper !== 80) qp.set("paper", String(norm.paper));
          if (!norm.cut) qp.set("cut", "0");
        } else if (norm.targetSize !== 360) {
          qp.set("size", String(norm.targetSize));
        }
        if (norm.ecl !== "M") qp.set("ecl", norm.ecl);
        if (norm.kid) qp.set("kid", norm.kid);
        if (finalExp !== null && finalExp !== undefined) qp.set("exp", String(finalExp));
        qp.set("sig", sig);

        const query = qp.toString();
        const signedUrl = `${url.origin}/?${query}`;
        const signData = { signed_url: signedUrl, query, sig };
        if (norm.kid) signData.kid = norm.kid;
        if (finalExp !== null && finalExp !== undefined) signData.exp = finalExp;

        return finalizeMethodResponse(
          jsonResponse(
            { code: "00", data: signData },
            200,
            { "Cache-Control": "no-store", ...getRateLimitHeaders(rateInfo) }
          ),
          isHead
        );
      }

      // ----------------------------------------------------------------------
      // D. CHẶN MỌI ĐƯỜNG DẪN LẠ KHÁC NGOÀI "/"
      // ----------------------------------------------------------------------
      if (pathname !== "/") {
        throw new ViqrError("qr.route_not_found", `Endpoint '${pathname}' không tồn tại.`, 404);
      }

      // ----------------------------------------------------------------------
      // E. TRANG TÀI LIỆU HƯỚNG DẪN (CHỈ KHI GET "/" KHÔNG CÓ QUERY PARAMS)
      // ----------------------------------------------------------------------
      if (effectiveMethod === "GET" && url.search === "") {
        const seo = resolveSeoContext(url.origin, env);
        const docCacheKey = cache ? new Request(`${url.origin}/_cache/v1/docs?c=${encodeURIComponent(seo.canonicalOrigin)}&r=${seo.robotsContent === "index, follow" ? "1" : "0"}`, { method: "GET" }) : null;
        if (docCacheKey) {
          const cachedDoc = await cache.match(docCacheKey);
          if (cachedDoc) return finalizeMethodResponse(cachedDoc, isHead);
        }
        const htmlRes = new Response(renderDocsHtml(url.origin, seo), {
          headers: {
            "Content-Type": "text/html;charset=UTF-8",
            "Cache-Control": "public, max-age=3600",
            "Content-Security-Policy": DOCS_CSP,
            "X-Frame-Options": "DENY",
            ...BASE_HEADERS
          }
        });
        if (docCacheKey && ctx?.waitUntil) ctx.waitUntil(cache.put(docCacheKey, htmlRes.clone()));
        return finalizeMethodResponse(htmlRes, isHead);
      }

      // ----------------------------------------------------------------------
      // F. KIỂM TRA NGHIÊM NGẶT THAM SỐ TẠO MÃ VIQR (TRƯỚC KHI CHẠM CACHE/CPU)
      // ----------------------------------------------------------------------
      let slots;
      let defaultFormat;
      if (effectiveMethod === "POST") {
        if (url.searchParams.size > 0) {
          throw new ViqrError("qr.unknown_param", "Khi gọi POST /, vui lòng truyền tham số trong JSON body thay vì trên URL.", 400);
        }
        const body = await readStrictJsonBody(request);
        slots = extractStrictSlots(body, false, GENERATE_SCHEMA);
        defaultFormat = "json";
      } else {
        slots = extractStrictSlots(url.searchParams, true, GENERATE_SCHEMA);
        defaultFormat = "image";
      }

      const norm = validateAndNormalizeGenerateSlots(slots, defaultFormat);
      const {
        bankInfo,
        qrResult,
        formattedAccountName,
        formattedStore,
        format,
        imgType,
        targetSize,
        ecl,
        showFooter,
        showInfo,
        paper,
        cut,
        exp
      } = norm;

      const isSigned = await verifyRequestSignature(norm, signingSecret, requireSignature);
      const allowPublicCache = effectiveMethod === "GET" && exp === null && !requireSignature;

      // ----------------------------------------------------------------------
      // G. TRA CỨU CANONICAL EDGE CACHE CHO YÊU CẦU GET HỢP LỆ (CHỐNG CACHE-BUSTING)
      // ----------------------------------------------------------------------
      const canonicalCacheKey = cache && allowPublicCache && !isSigned ? buildCanonicalCacheKey(url.origin, norm) : null;
      if (canonicalCacheKey) {
        const cached = await cache.match(canonicalCacheKey);
        if (cached) return finalizeMethodResponse(cached, isHead);
      }

      // ----------------------------------------------------------------------
      // H. XỬ LÝ SỚM 304 NOT MODIFIED CHO GET ẢNH & KIỂM TRA RATE LIMIT KHI CẦN RENDER
      // ----------------------------------------------------------------------
      const bankLogo = BANK_LOGOS[bankInfo.bin] || null;
      const useFooter = Boolean(showFooter && bankLogo);
      const infoSig = showInfo || imgType === "escpos"
        ? `-si${formatCrcHex(calcCrc16(formattedAccountName))}${formattedAccountName.length.toString(36)}${formatCrcHex(calcCrc16(formattedStore))}${formattedStore.length.toString(36)}`
        : "";
      const etag =
        format === "image"
          ? imgType === "escpos"
            ? `"vqr7-${qrResult.crc}-escpos-p${paper}c${cut ? 1 : 0}-${ecl}${infoSig}"`
            : `"vqr7-${qrResult.crc}-${imgType}-${targetSize}-${ecl}-${useFooter ? "c4" : "f0"}${infoSig}"`
          : null;

      if (allowPublicCache && etag && matchesIfNoneMatch(request.headers.get("if-none-match"), etag)) {
        return new Response(null, {
          status: 304,
          headers: {
            ETag: etag,
            "Cache-Control": "public, max-age=31536000, immutable",
            ...BASE_HEADERS
          }
        });
      }

      const renderCost =
        format === "image" && imgType === "png" ? (targetSize > 800 ? 3 : PNG_RENDER_COST) : 1;
      const accountKey = `${bankInfo.bin}:${qrResult.cleanAccountNo}`;
      rateInfo = consumeRateLimit(clientIP, renderCost, accountKey);
      if (!rateInfo.allowed) {
        const rlMsg =
          rateInfo.reason === "distinct_accounts"
            ? `Mỗi địa chỉ IP chỉ được tạo mã tối đa ${MAX_DISTINCT_ACCOUNTS_PER_WINDOW} số tài khoản nhận tiền khác nhau trong mỗi phút. Vui lòng thử lại sau.`
            : undefined;
        throw new ViqrError("qr.rate_limited", rlMsg, 429);
      }
      chargedTokens = renderCost;
      const rlHeaders = getRateLimitHeaders(rateInfo);

      // ----------------------------------------------------------------------
      // I. PHẢN HỒI JSON HOẶC KẾT XUẤT HÌNH ẢNH TẠI EDGE (CÓ SINGLEFLIGHT DEDUPE)
      // ----------------------------------------------------------------------
      if (format === "json") {
        const dataPayload = {
          qr_string: qrResult.qrString,
          bank_bin: bankInfo.bin,
          bank_code: bankInfo.code,
          bank_name: bankInfo.shortName,
          transfer_supported: bankInfo.transferSupported,
          account_no: qrResult.cleanAccountNo,
          account_name: formattedAccountName,
          amount: qrResult.cleanAmount ? Number(qrResult.cleanAmount) : null,
          info: qrResult.cleanDescription,
          qr_type: qrResult.isDynamic ? "DYNAMIC" : "STATIC",
          service_code: qrResult.serviceCode
        };
        if (formattedStore) dataPayload.store = formattedStore;
        if (qrResult.cleanBillNumber) dataPayload.bill_no = qrResult.cleanBillNumber;
        if (qrResult.cleanReferenceLabel) dataPayload.ref = qrResult.cleanReferenceLabel;
        if (imgType === "escpos") {
          const matrix = createQrMatrix(qrResult.qrString, ecl);
          dataPayload.escpos_base64 = bytesToBase64(renderEscposForNorm(norm, matrix));
        }

        const jsonRes = jsonResponse(
          { code: "00", data: dataPayload },
          200,
          {
            ...(allowPublicCache && !isSigned ? { "Cache-Control": "public, max-age=86400" } : { "Cache-Control": "no-store" }),
            ...rlHeaders
          }
        );
        if (canonicalCacheKey && ctx?.waitUntil) ctx.waitUntil(cache.put(canonicalCacheKey, jsonRes.clone()));
        return finalizeMethodResponse(jsonRes, isHead);
      }

      const safeFileCode = bankInfo.code.replace(/[^A-Za-z0-9_-]/g, "");
      const disposition =
        imgType === "escpos"
          ? `attachment; filename="qr-${safeFileCode}-${qrResult.cleanAccountNo}-${paper}mm.bin"`
          : `inline; filename="qr-${safeFileCode}-${qrResult.cleanAccountNo}.${imgType}"`;

      // Singleflight: Nếu có nhiều request đồng thời cùng tạo 1 ảnh QR chưa kịp vào Cache, chỉ tính toán 1 lần duy nhất
      let bodyPromise = inflightRenders.get(etag);
      if (!bodyPromise) {
        bodyPromise = (async () => {
          const matrix = createQrMatrix(qrResult.qrString, ecl);
          if (imgType === "escpos") {
            return renderEscposForNorm(norm, matrix);
          }
          const infoDetails = showInfo
            ? {
                accountName: formattedAccountName,
                accountLabel: qrResult.serviceCode === "QRIBFTTC" ? "Số thẻ: " : "Số TK: ",
                accountValue: formattedStore
                  ? `${qrResult.cleanAccountNo} - ${formattedStore}`
                  : qrResult.cleanAccountNo,
                amountText: qrResult.cleanAmount ? `${formatVndDot(qrResult.cleanAmount)} VND` : "",
                description: qrResult.cleanDescription,
                bankFullName: bankInfo.name
              }
            : null;
          const renderOpts =
            useFooter || infoDetails
              ? {
                  size: targetSize,
                  ...(useFooter ? { napasLogo: NAPAS_LOGO, bankLogo } : {}),
                  ...(infoDetails ? { infoDetails } : {})
                }
              : { size: targetSize, padding: 4 };
          return imgType === "png" ? await renderQrPng(matrix, renderOpts) : renderQrSvg(matrix, renderOpts);
        })();
        if (inflightRenders.size < 200) {
          inflightRenders.set(etag, bodyPromise);
        }
        bodyPromise.finally(() => inflightRenders.delete(etag)).catch(() => {});
      }

      const renderedBody = await bodyPromise;
      const contentType =
        imgType === "png"
          ? "image/png"
          : imgType === "escpos"
            ? "application/octet-stream"
            : "image/svg+xml;charset=UTF-8";
      const finalBody = renderedBody instanceof Uint8Array ? renderedBody.slice() : renderedBody;
      const imgCacheControl = allowPublicCache && !isSigned ? "public, max-age=31536000, immutable" : "no-store";

      const imageResponse = new Response(finalBody, {
        headers: {
          "Content-Type": contentType,
          "Content-Disposition": disposition,
          ...(imgType === "escpos" ? {} : { "Content-Security-Policy": IMAGE_CSP }),
          "Cache-Control": imgCacheControl,
          ...(allowPublicCache ? { ETag: etag } : {}),
          ...BASE_HEADERS,
          ...rlHeaders
        }
      });

      if (canonicalCacheKey && ctx?.waitUntil) {
        ctx.waitUntil(cache.put(canonicalCacheKey, imageResponse.clone()));
      }
      return finalizeMethodResponse(imageResponse, isHead);
    } catch (err) {
      if (err instanceof ViqrError) {
        // Phạt điểm Rate Limit mạnh hơn đối với các request sai chuẩn / dò quét spam
        if (err.status !== 429) {
          const extraPenalty = Math.max(0, INVALID_REQUEST_PENALTY - chargedTokens);
          const penaltyRl = consumeRateLimit(clientIP, extraPenalty);
          if (!penaltyRl.allowed) {
            return jsonResponse(
              { code: "qr.rate_limited", desc: ERROR_MESSAGES["qr.rate_limited"] },
              429,
              {
                "Cache-Control": "no-store",
                "Retry-After": String(penaltyRl.resetSec),
                ...getRateLimitHeaders(penaltyRl)
              }
            );
          }
          rateInfo = penaltyRl;
        }

        const errBody = { code: err.code, desc: err.message };
        if (err.field) errBody.field = err.field;

        const errHeaders = {
          "Cache-Control": "no-store",
          ...getRateLimitHeaders(rateInfo)
        };
        if (err.status === 429 && rateInfo) {
          errHeaders["Retry-After"] = String(rateInfo.resetSec);
        }
        return jsonResponse(errBody, err.status, errHeaders);
      }

      // Lỗi hệ thống bất ngờ: ẩn chi tiết nội bộ để đảm bảo an toàn vận hành
      return jsonResponse(
        { code: "qr.system_error", desc: ERROR_MESSAGES["qr.system_error"] },
        500,
        { "Cache-Control": "no-store" }
      );
    }
  }
};
