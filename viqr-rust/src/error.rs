use http::StatusCode;
use serde::Serialize;

pub fn default_error_message(code: &str) -> &'static str {
    match code {
        "qr.missing_param" => "Thiếu tham số bắt buộc (bank, account_no).",
        "qr.unknown_param" => "Tham số không tồn tại trong danh mục cho phép.",
        "qr.duplicate_param" => "Tham số bị truyền trùng lặp hoặc xung đột tên bí danh.",
        "qr.invalid_param" => "Giá trị hoặc kiểu dữ liệu của tham số không hợp lệ.",
        "qr.invalid_bin" => "Mã BIN sai định dạng (bắt buộc đúng 6 chữ số).",
        "qr.bank_not_found" => "Không tìm thấy thông tin ngân hàng trong danh mục NAPAS.",
        "qr.invalid_account" => "Số tài khoản hoặc số thẻ không hợp lệ theo chuẩn NAPAS.",
        "qr.invalid_amount" => "Số tiền không hợp lệ (phải là số nguyên dương từ 1 đến 13 chữ số).",
        "qr.invalid_description" => {
            "Nội dung chuyển khoản không hợp lệ hoặc vượt quá độ dài tối đa cho phép."
        }
        "qr.invalid_service" => {
            "Loại dịch vụ (service) không hợp lệ (chỉ chấp nhận 'account' hoặc 'card')."
        }
        "qr.invalid_format" => {
            "Định dạng phản hồi (format) không hợp lệ (chỉ chấp nhận 'image' hoặc 'json')."
        }
        "qr.invalid_image_type" => {
            "Định dạng ảnh (type) không hợp lệ (chỉ chấp nhận 'svg' hoặc 'png')."
        }
        "qr.invalid_render_size" => {
            "Kích thước render (size) phải là số nguyên từ 100 đến 2000 (ảnh PNG tối đa 1200)."
        }
        "qr.invalid_ecl" => {
            "Mức sửa lỗi QR (ecl) không hợp lệ (chỉ chấp nhận 'L', 'M', 'Q' hoặc 'H')."
        }
        "qr.invalid_payload" => {
            "Chuỗi mã QR không đúng định dạng EMVCo TLV hoặc vượt quá độ dài cho phép."
        }
        "qr.invalid_crc" => {
            "Mã kiểm tra CRC16 (Tag 63) không khớp với nội dung dữ liệu mã QR."
        }
        "qr.not_viqr" => {
            "Mã QR không phải định dạng chuyển khoản nhanh 24/7 hợp lệ (thiếu Tag 38 hoặc AID A000000727)."
        }
        "qr.payload_too_large" => {
            "Kích thước dữ liệu yêu cầu vượt quá giới hạn an toàn cho phép."
        }
        "qr.invalid_json" => "Body JSON không đúng cú pháp hoặc không phải đối tượng hợp lệ.",
        "qr.unsupported_media_type" => {
            "Header Content-Type bắt buộc phải là 'application/json' đối với phương thức POST."
        }
        "qr.forbidden_client" => {
            "Yêu cầu bị từ chối do trình khách (User-Agent) không hợp lệ hoặc nằm trong danh sách chặn bảo mật."
        }
        "qr.route_not_found" => "Đường dẫn (endpoint) không tồn tại.",
        "qr.method_not_allowed" => "Phương thức HTTP không được hỗ trợ cho endpoint này.",
        "qr.rate_limited" => {
            "Quá nhiều yêu cầu từ địa chỉ IP này. Vui lòng thử lại sau ít phút."
        }
        "qr.signing_not_configured" => {
            "Tính năng ký URL chưa được cấu hình trên máy chủ (thiếu QR_SIGNING_SECRET)."
        }
        "qr.invalid_signature" => {
            "Chữ ký bảo mật (sig) không hợp lệ hoặc tham số thanh toán đã bị thay đổi."
        }
        "qr.signature_expired" => {
            "Đường dẫn thanh toán đã hết hạn (exp)."
        }
        _ => "Lỗi xử lý hệ thống.",
    }
}

#[derive(Debug, Clone)]
pub struct ViqrError {
    pub code: &'static str,
    pub message: String,
    pub status: StatusCode,
    pub field: Option<String>,
}

impl ViqrError {
    pub fn new(
        code: &'static str,
        custom_msg: Option<String>,
        status: StatusCode,
        field: Option<&str>,
    ) -> Self {
        Self {
            code,
            message: custom_msg.unwrap_or_else(|| default_error_message(code).to_string()),
            status,
            field: field.map(|s| s.to_string()),
        }
    }

    pub fn bad_request(code: &'static str, field: Option<&str>) -> Self {
        Self::new(code, None, StatusCode::BAD_REQUEST, field)
    }

    pub fn bad_request_msg(code: &'static str, msg: impl Into<String>, field: Option<&str>) -> Self {
        Self::new(code, Some(msg.into()), StatusCode::BAD_REQUEST, field)
    }
}

#[derive(Serialize)]
pub struct ErrorBody<'a> {
    pub code: &'a str,
    pub desc: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub field: Option<&'a str>,
}
