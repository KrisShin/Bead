//! 在线 TTS：Google translate_tts（无 key、免费）。
//!
//! 只在「该语言没有本地音色」且用户允许在线兜底时才使用；有本地音色时绝不联网。
//! 单次上限 200 字符，超过直接报错——切块是上层 `bead_core::SpeechManager` 的职责，
//! 这里绝不静默截断（否则用户会以为长卡片读完了）。
//!
//! 音频字节经 ByteTransport 获取（与 JSON provider 的 Transport 分开，避免文本化破坏二进制）。

use std::net::{SocketAddr, ToSocketAddrs};
use std::time::Duration;

use bead_core::{Lang, SpeechError};

use crate::transport::{encode_query, HttpRequest};

/// 抓取音频字节的传输抽象（ureq 实现返回原始字节）。
pub trait ByteTransport: Send + Sync {
    fn fetch_bytes(&self, request: &HttpRequest) -> Result<Vec<u8>, SpeechError>;
}

/// 真实的 HTTP 字节传输。超时由构造时指定：在线朗读是即时交互，不同源的可接受
/// 等待时间不同（Google 连不上时宁可 2.5s 快速失败，百度 400 字符需要更宽的余量）。
pub struct UreqByteTransport {
    agent: ureq::Agent,
}

impl UreqByteTransport {
    pub fn new(timeout: Duration) -> Self {
        Self {
            agent: ureq::AgentBuilder::new()
                // 每个地址最多等 2s；多地址时 ureq 会按解析顺序逐个尝试。
                .timeout_connect(Duration::from_secs(2))
                .timeout(timeout)
                .resolver(ipv4_first)
                .build(),
        }
    }
}

impl Default for UreqByteTransport {
    fn default() -> Self {
        Self::new(Duration::from_secs(8))
    }
}

/// IPv6 优先会让部分国内网络先卡满超时（本机实测百度解析出 IPv6 在前，TCP 不可达）。
/// 在线朗读只追求尽快出声，IPv4 优先；IPv4 也失败时仍会继续尝试 IPv6。
fn ipv4_first(netloc: &str) -> std::io::Result<Vec<SocketAddr>> {
    let mut addresses: Vec<SocketAddr> = netloc.to_socket_addrs()?.collect();
    addresses.sort_by_key(SocketAddr::is_ipv6);
    Ok(addresses)
}

impl ByteTransport for UreqByteTransport {
    fn fetch_bytes(&self, request: &HttpRequest) -> Result<Vec<u8>, SpeechError> {
        let mut req = self.agent.get(&request.url);
        for (name, value) in &request.headers {
            req = req.set(name, value);
        }
        let response = req
            .call()
            .map_err(|error| describe_request_error(&error))?;
        if response.status() != 200 {
            return Err(SpeechError::OnlineFailed(format!(
                "TTS HTTP {}",
                response.status()
            )));
        }
        let mut bytes = Vec::new();
        response
            .into_reader()
            .take(4 * 1024 * 1024)
            .read_to_end(&mut bytes)
            .map_err(|_| SpeechError::OnlineFailed("TTS 读取失败".into()))?;
        Ok(bytes)
    }
}

/// 把 ureq 错误压成不含 URL / 文本 / 原始 IO 消息的短标签。
///
/// ureq 的 `Display` 会带上完整请求 URL；朗读 URL 的 `q=` 里就是卡片原文，
/// 直接展示或写日志等于泄露用户文本。这里只保留错误类别。
fn describe_request_error(error: &ureq::Error) -> SpeechError {
    match error {
        ureq::Error::Status(status, _) => {
            SpeechError::OnlineFailed(format!("TTS HTTP {status}"))
        }
        ureq::Error::Transport(transport) => {
            SpeechError::OnlineFailed(format!("TTS {}", describe_transport_kind(transport.kind())))
        }
    }
}

fn describe_transport_kind(kind: ureq::ErrorKind) -> &'static str {
    match kind {
        ureq::ErrorKind::Dns => "域名解析失败",
        ureq::ErrorKind::ConnectionFailed => "连接失败",
        ureq::ErrorKind::Io => "连接超时或被重置",
        ureq::ErrorKind::BadStatus | ureq::ErrorKind::BadHeader => "响应格式异常",
        _ => "网络错误",
    }
}

pub struct GoogleTts;

impl GoogleTts {
    /// Google 端点单次上限（字符）。超过直接报错，由上层切块。
    pub const MAX_CHARS: usize = 200;

    /// 只覆盖语言池里的语种；未知语言不承诺在线朗读可用。
    pub fn supports(language: &Lang) -> bool {
        !bead_core::cultures_for(language.code()).is_empty()
    }

    /// 抓取一段语音。文本长度上限 200 字符（Google 端点限制）：超过直接报错，
    /// 由上层切块；这里的任何输入都不会被悄悄截短。
    pub fn fetch(
        transport: &dyn ByteTransport,
        language: &Lang,
        text: &str,
    ) -> Result<Vec<u8>, SpeechError> {
        let char_count = text.chars().count();
        if char_count > Self::MAX_CHARS {
            return Err(SpeechError::OnlineFailed(format!(
                "在线朗读单次上限 {} 字符，收到 {char_count} 字符；调用方应先切块",
                Self::MAX_CHARS
            )));
        }
        let url = format!(
            "https://translate.googleapis.com/translate_tts?ie=UTF-8&client=tw-ob&tl={}&q={}",
            encode_query(language.code()),
            encode_query(text),
        );
        let request = HttpRequest {
            method: crate::transport::HttpMethod::Get,
            url,
            headers: vec![(
                "User-Agent".into(),
                "Mozilla/5.0 (Windows NT 10.0; Win64; x64)".into(),
            )],
            body: None,
        };
        let bytes = transport.fetch_bytes(&request)?;
        if bytes.is_empty() {
            return Err(SpeechError::OnlineFailed("在线朗读返回空音频".into()));
        }
        if bytes.first() == Some(&b'<') {
            return Err(SpeechError::OnlineFailed(
                "在线朗读返回了网页而不是音频（端点可能被拦截）".into(),
            ));
        }
        Ok(bytes)
    }
}

use std::io::Read;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::transport::HttpRequest;
    use std::sync::{Arc, Mutex};

    struct FakeByteTransport {
        captured: Arc<Mutex<Vec<HttpRequest>>>,
        fail: bool,
    }

    impl ByteTransport for FakeByteTransport {
        fn fetch_bytes(&self, request: &HttpRequest) -> Result<Vec<u8>, SpeechError> {
            self.captured.lock().unwrap().push(request.clone());
            if self.fail {
                Err(SpeechError::OnlineFailed("unreachable".into()))
            } else {
                Ok(b"mp3".to_vec())
            }
        }
    }

    #[test]
    fn the_tts_url_carries_language_and_encoded_text() {
        let captured = Arc::new(Mutex::new(Vec::new()));
        let transport = FakeByteTransport { captured: Arc::clone(&captured), fail: false };
        let bytes = GoogleTts::fetch(&transport, &Lang::new("en"), "Hello world").unwrap();
        assert_eq!(bytes, b"mp3");
        let url = &captured.lock().unwrap()[0].url;
        assert!(url.contains("tl=en"));
        assert!(url.contains("q=Hello%20world"));
        assert!(url.starts_with("https://translate.googleapis.com/translate_tts"));
    }

    #[test]
    fn transport_failures_map_to_online_failed() {
        let captured = Arc::new(Mutex::new(Vec::new()));
        let transport = FakeByteTransport { captured: Arc::clone(&captured), fail: true };
        let error = GoogleTts::fetch(&transport, &Lang::new("en"), "Hi").unwrap_err();
        assert!(matches!(error, SpeechError::OnlineFailed(_)));
    }

    #[test]
    fn overlong_text_is_rejected_instead_of_silently_truncated() {
        let captured = Arc::new(Mutex::new(Vec::new()));
        let transport = FakeByteTransport { captured: Arc::clone(&captured), fail: false };
        let text = "a".repeat(201);
        let error = GoogleTts::fetch(&transport, &Lang::new("en"), &text).unwrap_err();
        assert!(matches!(error, SpeechError::OnlineFailed(_)));
        assert!(captured.lock().unwrap().is_empty(), "超长请求不应发出");
    }

    /// 真联网自测：只有可访问 Google 的网络下才会通过；本机（中国大陆网络）预期失败。
    #[test]
    #[ignore = "需要可访问 translate.googleapis.com"]
    fn google_tts_reaches_the_live_endpoint() {
        let transport = UreqByteTransport::new(Duration::from_secs(8));
        let bytes = GoogleTts::fetch(&transport, &Lang::new("en"), "Hello world").expect("Google 朗读失败");
        assert!(bytes.len() > 100, "音频字节数异常：{}", bytes.len());
    }

    #[test]
    fn transport_errors_are_reduced_to_a_category_without_the_request_url() {
        assert_eq!(
            describe_transport_kind(ureq::ErrorKind::Io),
            "连接超时或被重置"
        );
        assert_eq!(
            describe_transport_kind(ureq::ErrorKind::Dns),
            "域名解析失败"
        );
        assert_eq!(
            describe_transport_kind(ureq::ErrorKind::ConnectionFailed),
            "连接失败"
        );
    }
}
