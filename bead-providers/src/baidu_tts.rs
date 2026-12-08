//! 百度翻译朗读：`fanyi.baidu.com/gettts`（无 key、非官方端点）。
//!
//! 为什么加它：2026-12-04 本机实测 Google `translate_tts` 连接超时（21s 不可达），
//! 同一网络下百度 `gettts` 以 0.3s 返回 `audio/mpeg`，覆盖 zh / en / ja / ko。
//! 它只作为「该语言没有本地音色」时的在线兜底，不改变「有本地音色绝不联网」的前提。
//!
//! 单次上限取 400 字符：实测 1000 字符可用、2000 字符返回 200 但 body 为空；
//! 400 留出余量，超过由上层切块，绝不静默截断。端点是非官方接口，可能变更或限流，
//! 因此失败必须返回明确错误，由在线源链回退到 Google 并最终给用户可操作提示。

use bead_core::{Lang, SpeechError};

use crate::google_tts::ByteTransport;
use crate::transport::{encode_query, HttpMethod, HttpRequest};

pub struct BaiduTts;

impl BaiduTts {
    /// 单次请求最大字符数。
    pub const MAX_CHARS: usize = 400;

    pub fn supports(language: &Lang) -> bool {
        Self::language_code(language).is_some()
    }

    /// 百度 `lan` 参数不是 ISO 代码：日语是 `jp`、韩语是 `kor`。
    pub fn language_code(language: &Lang) -> Option<&'static str> {
        match language.code() {
            "zh" => Some("zh"),
            "en" => Some("en"),
            "ja" => Some("jp"),
            "ko" => Some("kor"),
            _ => None,
        }
    }

    /// 抓取一段语音；超过 400 字符直接报错，由上层切块。
    pub fn fetch(
        transport: &dyn ByteTransport,
        language: &Lang,
        text: &str,
    ) -> Result<Vec<u8>, SpeechError> {
        let char_count = text.chars().count();
        if char_count > Self::MAX_CHARS {
            return Err(SpeechError::OnlineFailed(format!(
                "百度朗读单次上限 {} 字符，收到 {char_count} 字符；调用方应先切块",
                Self::MAX_CHARS
            )));
        }
        let Some(code) = Self::language_code(language) else {
            return Err(SpeechError::OnlineFailed(format!(
                "百度朗读不支持语言 {}",
                language.code()
            )));
        };
        let url = format!(
            "https://fanyi.baidu.com/gettts?lan={}&text={}&spd=3&source=web",
            encode_query(code),
            encode_query(text),
        );
        let request = HttpRequest {
            method: HttpMethod::Get,
            url,
            headers: vec![
                (
                    "User-Agent".into(),
                    "Mozilla/5.0 (Windows NT 10.0; Win64; x64)".into(),
                ),
                ("Referer".into(), "https://fanyi.baidu.com/".into()),
            ],
            body: None,
        };
        let bytes = transport.fetch_bytes(&request)?;
        if bytes.is_empty() {
            return Err(SpeechError::OnlineFailed("百度朗读返回空音频".into()));
        }
        // 端点异常时可能返回 HTML 错误页；MP3 的首字节是 0xFF（帧同步）或 'I'（ID3）。
        if bytes.first() == Some(&b'<') {
            return Err(SpeechError::OnlineFailed(
                "百度朗读返回了网页而不是音频（端点可能已变更）".into(),
            ));
        }
        Ok(bytes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, Mutex};

    struct FakeByteTransport {
        captured: Arc<Mutex<Vec<HttpRequest>>>,
        response: Result<Vec<u8>, SpeechError>,
    }

    impl ByteTransport for FakeByteTransport {
        fn fetch_bytes(&self, request: &HttpRequest) -> Result<Vec<u8>, SpeechError> {
            self.captured.lock().unwrap().push(request.clone());
            self.response.clone()
        }
    }

    fn transport(
        captured: Arc<Mutex<Vec<HttpRequest>>>,
        response: Result<Vec<u8>, SpeechError>,
    ) -> FakeByteTransport {
        FakeByteTransport { captured, response }
    }

    #[test]
    fn baidu_tts_builds_language_and_text_url() {
        let captured = Arc::new(Mutex::new(Vec::new()));
        let transport = transport(Arc::clone(&captured), Ok(b"mp3".to_vec()));
        let bytes = BaiduTts::fetch(&transport, &Lang::new("en"), "Hello world").unwrap();
        assert_eq!(bytes, b"mp3");
        let request = &captured.lock().unwrap()[0];
        assert!(request.url.starts_with("https://fanyi.baidu.com/gettts"));
        assert!(request.url.contains("lan=en"));
        assert!(request.url.contains("text=Hello%20world"));
        assert!(request.url.contains("source=web"));
    }

    #[test]
    fn baidu_tts_maps_ja_to_jp_and_ko_to_kor() {
        let captured = Arc::new(Mutex::new(Vec::new()));
        let transport = transport(Arc::clone(&captured), Ok(b"mp3".to_vec()));
        BaiduTts::fetch(&transport, &Lang::new("ja"), "こんにちは").unwrap();
        BaiduTts::fetch(&transport, &Lang::new("ko"), "안녕하세요").unwrap();
        let requests = captured.lock().unwrap();
        assert!(requests[0].url.contains("lan=jp"));
        assert!(requests[1].url.contains("lan=kor"));
    }

    #[test]
    fn unsupported_languages_are_reported_instead_of_sent_to_baidu() {
        let captured = Arc::new(Mutex::new(Vec::new()));
        let transport = transport(Arc::clone(&captured), Ok(b"mp3".to_vec()));
        let error = BaiduTts::fetch(&transport, &Lang::new("fr"), "bonjour").unwrap_err();
        assert!(matches!(error, SpeechError::OnlineFailed(_)));
        assert!(captured.lock().unwrap().is_empty());
    }

    #[test]
    fn baidu_tts_rejects_overlong_text_instead_of_truncating() {
        let captured = Arc::new(Mutex::new(Vec::new()));
        let transport = transport(Arc::clone(&captured), Ok(b"mp3".to_vec()));
        let text = "a".repeat(BaiduTts::MAX_CHARS + 1);
        let error = BaiduTts::fetch(&transport, &Lang::new("en"), &text).unwrap_err();
        assert!(matches!(error, SpeechError::OnlineFailed(_)));
        assert!(captured.lock().unwrap().is_empty());
    }

    #[test]
    fn baidu_tts_treats_empty_200_as_failure() {
        let captured = Arc::new(Mutex::new(Vec::new()));
        let transport = transport(Arc::clone(&captured), Ok(Vec::new()));
        let error = BaiduTts::fetch(&transport, &Lang::new("en"), "Hello").unwrap_err();
        assert!(matches!(error, SpeechError::OnlineFailed(_)));
    }

    #[test]
    fn baidu_tts_rejects_an_html_error_page() {
        let captured = Arc::new(Mutex::new(Vec::new()));
        let transport = transport(Arc::clone(&captured), Ok(b"<html>blocked</html>".to_vec()));
        let error = BaiduTts::fetch(&transport, &Lang::new("en"), "Hello").unwrap_err();
        assert!(matches!(error, SpeechError::OnlineFailed(_)));
    }

    #[test]
    fn transport_failures_map_to_online_failed() {
        let captured = Arc::new(Mutex::new(Vec::new()));
        let transport = transport(
            Arc::clone(&captured),
            Err(SpeechError::OnlineFailed("unreachable".into())),
        );
        let error = BaiduTts::fetch(&transport, &Lang::new("en"), "Hello").unwrap_err();
        assert!(matches!(error, SpeechError::OnlineFailed(_)));
    }

    #[test]
    fn language_support_covers_exactly_the_four_baidu_voices() {
        for code in ["zh", "en", "ja", "ko"] {
            assert!(BaiduTts::supports(&Lang::new(code)), "{code} 应支持");
        }
        for code in ["fr", "de", "es", "ru", "ar", "th", "vi"] {
            assert!(!BaiduTts::supports(&Lang::new(code)), "{code} 不应支持");
        }
    }

    /// 真联网自测：本机网络下百度端点应返回 audio/mpeg 字节。
    /// 默认忽略，避免日常测试与 CI 依赖外网；排查在线朗读时显式运行。
    #[test]
    #[ignore = "需要联网访问百度朗读端点"]
    fn baidu_tts_reaches_the_live_endpoint() {
        let transport = crate::google_tts::UreqByteTransport::new(std::time::Duration::from_secs(8));
        let bytes = BaiduTts::fetch(&transport, &Lang::new("en"), "Hello world").expect("百度朗读失败");
        assert!(bytes.len() > 100, "音频字节数异常：{}", bytes.len());
    }
}
