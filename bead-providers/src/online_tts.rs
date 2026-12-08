//! 在线朗读源链：百度优先、Google 兜底。
//!
//! 为什么需要链而不是单源：2026-12-04 本机实测 Google `translate_tts` 不可达，
//! 百度 `gettts` 在同网络下 0.3s 可用但只覆盖 zh/en/ja/ko；两者组合才能让
//! 「缺本地音色」的语言尽量有声音。任何失败都返回明确错误，不静默、不截断。
//!
//! 分块上限跟随源：百度 400、Google 200。若百度失败后回退 Google，链会把
//! 400 字符的块再切成 ≤200 的子块，保证 Google 不拒收。

use std::sync::Mutex;
use std::time::{Duration, Instant};

use bead_core::speech::append_mp3;
use bead_core::{chunk_text, Lang, OnlineTts, SpeechError};

use crate::baidu_tts::BaiduTts;
use crate::google_tts::{ByteTransport, GoogleTts, UreqByteTransport};

/// 百度 400 字符块的实测耗时约 0.3–1s；留尾抖动余量。
pub const BAIDU_TIMEOUT: Duration = Duration::from_secs(8);
/// Google 连不上时宁可快速失败；有本地音色时根本不会走到这里。
pub const GOOGLE_TIMEOUT: Duration = Duration::from_millis(2500);
/// 一个源连续不可达后的冷却时间。Google 在国内网络常见整段不可达，
/// 冷却期内直接跳过，避免每次点朗读都重新等一遍超时。
pub const SOURCE_COOLDOWN: Duration = Duration::from_secs(10 * 60);
const RETRY_DELAY: Duration = Duration::from_millis(300);

/// 两源都不可用时的错误文案前缀，设置页与轻提示会原样展示。
const BAIDU_LABEL: &str = "百度";
const GOOGLE_LABEL: &str = "Google";

pub struct OnlineTtsChain<B = UreqByteTransport, G = UreqByteTransport> {
    baidu: B,
    google: G,
    baidu_down_until: Mutex<Option<Instant>>,
    google_down_until: Mutex<Option<Instant>>,
}

impl Default for OnlineTtsChain<UreqByteTransport, UreqByteTransport> {
    fn default() -> Self {
        Self {
            baidu: UreqByteTransport::new(BAIDU_TIMEOUT),
            google: UreqByteTransport::new(GOOGLE_TIMEOUT),
            baidu_down_until: Mutex::new(None),
            google_down_until: Mutex::new(None),
        }
    }
}

impl OnlineTtsChain {
    /// 该语言是否至少有一个在线源。`false` 时朗读按钮应置灰并写明原因。
    pub fn supports(language: &Lang) -> bool {
        BaiduTts::supports(language) || GoogleTts::supports(language)
    }
}

impl<B: ByteTransport, G: ByteTransport> OnlineTtsChain<B, G> {
    /// 测试注入 fake 传输；运行时用 [`OnlineTtsChain::default`]。
    pub fn with_transports(baidu: B, google: G) -> Self {
        Self {
            baidu,
            google,
            baidu_down_until: Mutex::new(None),
            google_down_until: Mutex::new(None),
        }
    }

    /// Google 单次上限 200；上层可能传来 400 字符的块，这里再切。
    fn fetch_google_chunked(
        &self,
        language: &Lang,
        text: &str,
    ) -> Result<Vec<u8>, SpeechError> {
        let parts = chunk_text(text, GoogleTts::MAX_CHARS);
        if parts.is_empty() {
            return Err(SpeechError::OnlineFailed("在线朗读文本为空".into()));
        }
        let mut bytes = Vec::new();
        for part in &parts {
            // Google 在部分网络整段不可达；这里不做重试，避免每次多等一个超时。
            let audio = GoogleTts::fetch(&self.google, language, part)?;
            append_mp3(&mut bytes, &audio);
        }
        Ok(bytes)
    }
}

impl<B: ByteTransport, G: ByteTransport> OnlineTts for OnlineTtsChain<B, G> {
    fn fetch(&self, language: &Lang, text: &str) -> Result<Vec<u8>, SpeechError> {
        let mut baidu_error = None;
        if BaiduTts::supports(language) && !is_cooling(&self.baidu_down_until) {
            match fetch_with_retry(&self.baidu, &|transport| {
                BaiduTts::fetch(transport, language, text)
            }) {
                Ok(bytes) => {
                    clear_cooldown(&self.baidu_down_until);
                    return Ok(bytes);
                }
                Err(error) => {
                    if is_network_error(&error) {
                        cool_down(&self.baidu_down_until);
                    }
                    baidu_error = Some(error);
                }
            }
        }

        // Google 已知不可达时直接返回，不再让用户为同一次超时重复等待。
        if is_cooling(&self.google_down_until) {
            let message = match baidu_error {
                Some(baidu) => format!(
                    "{BAIDU_LABEL}：{}；当前网络无法访问在线朗读服务",
                    detail(&baidu)
                ),
                None => "当前网络无法访问在线朗读服务".into(),
            };
            return Err(SpeechError::OnlineFailed(message));
        }

        match self.fetch_google_chunked(language, text) {
            Ok(bytes) => {
                clear_cooldown(&self.google_down_until);
                Ok(bytes)
            }
            Err(google_error) => {
                if is_network_error(&google_error) {
                    cool_down(&self.google_down_until);
                }
                let message = match baidu_error {
                    Some(baidu) => format!(
                        "{BAIDU_LABEL}：{}；{GOOGLE_LABEL}：{}",
                        detail(&baidu),
                        detail(&google_error)
                    ),
                    None => format!("{GOOGLE_LABEL}：{}", detail(&google_error)),
                };
                Err(SpeechError::OnlineFailed(message))
            }
        }
    }

    fn max_chunk_chars(&self, language: &Lang) -> usize {
        if BaiduTts::supports(language) {
            BaiduTts::MAX_CHARS
        } else {
            GoogleTts::MAX_CHARS
        }
    }
}

fn is_cooling(slot: &Mutex<Option<Instant>>) -> bool {
    let Ok(mut until) = slot.lock() else {
        return false;
    };
    match *until {
        Some(deadline) if deadline > Instant::now() => true,
        Some(_) => {
            *until = None;
            false
        }
        None => false,
    }
}

fn cool_down(slot: &Mutex<Option<Instant>>) {
    if let Ok(mut until) = slot.lock() {
        *until = Some(Instant::now() + SOURCE_COOLDOWN);
    }
}

fn clear_cooldown(slot: &Mutex<Option<Instant>>) {
    if let Ok(mut until) = slot.lock() {
        *until = None;
    }
}

/// 传输层错误才触发冷却；4xx / 超长 / 语言不支持不说明“这个源连不上”。
fn is_network_error(error: &SpeechError) -> bool {
    match error {
        SpeechError::OnlineFailed(message) => {
            message.starts_with("TTS 连接")
                || message.starts_with("TTS 域名")
                || message.starts_with("TTS 网络")
        }
        SpeechError::OfflineFailed(_) => false,
    }
}

/// 一次源调用：把传输实现传进去，便于在 fake 与真实 ureq 之间切换。
type FetchFn<'a> = dyn Fn(&dyn ByteTransport) -> Result<Vec<u8>, SpeechError> + 'a;

/// 源内重试一次：只对网络/5xx 这类可恢复错误重试；4xx、超长、语言不支持直接返回。
fn fetch_with_retry<B: ByteTransport>(
    transport: &B,
    call: &FetchFn<'_>,
) -> Result<Vec<u8>, SpeechError> {
    match call(transport) {
        Ok(bytes) => Ok(bytes),
        Err(first) if is_retryable(&first) => {
            std::thread::sleep(RETRY_DELAY);
            call(transport)
        }
        Err(first) => Err(first),
    }
}

fn is_retryable(error: &SpeechError) -> bool {
    match error {
        SpeechError::OnlineFailed(message) => {
            !(message.contains("HTTP 4")
                || message.contains("单次上限")
                || message.contains("不支持语言"))
        }
        SpeechError::OfflineFailed(_) => false,
    }
}

fn detail(error: &SpeechError) -> &str {
    match error {
        SpeechError::OnlineFailed(message) | SpeechError::OfflineFailed(message) => message,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bead_core::{SpeechManager, SpeechProfile};
    use crate::transport::HttpRequest;
    use std::collections::VecDeque;
    use std::sync::{Arc, Mutex};

    type Responses = Arc<Mutex<VecDeque<Result<Vec<u8>, SpeechError>>>>;

    #[derive(Clone)]
    struct FakeTransport {
        calls: Arc<Mutex<Vec<HttpRequest>>>,
        responses: Responses,
        fallback: Vec<u8>,
    }

    impl FakeTransport {
        fn responding(bytes: &[u8]) -> Self {
            Self {
                calls: Arc::new(Mutex::new(Vec::new())),
                responses: Arc::new(Mutex::new(VecDeque::new())),
                fallback: bytes.to_vec(),
            }
        }

        fn failing(message: &str) -> Self {
            let mut responses = VecDeque::new();
            // 重试会再次调用；队列里多放几份同一错误，避免第二次落到 fallback。
            for _ in 0..8 {
                responses.push_back(Err(SpeechError::OnlineFailed(message.into())));
            }
            Self {
                calls: Arc::new(Mutex::new(Vec::new())),
                responses: Arc::new(Mutex::new(responses)),
                fallback: Vec::new(),
            }
        }

        fn with_responses(responses: Vec<Result<Vec<u8>, SpeechError>>) -> Self {
            Self {
                calls: Arc::new(Mutex::new(Vec::new())),
                responses: Arc::new(Mutex::new(responses.into())),
                fallback: b"fallback".to_vec(),
            }
        }

        fn call_count(&self) -> usize {
            self.calls.lock().unwrap().len()
        }
    }

    impl ByteTransport for FakeTransport {
        fn fetch_bytes(&self, request: &HttpRequest) -> Result<Vec<u8>, SpeechError> {
            self.calls.lock().unwrap().push(request.clone());
            let next = self.responses.lock().unwrap().pop_front();
            next.unwrap_or_else(|| Ok(self.fallback.clone()))
        }
    }

    #[test]
    fn baidu_is_used_for_the_four_languages_it_covers() {
        let baidu = FakeTransport::responding(b"baidu");
        let google = FakeTransport::responding(b"google");
        let chain = OnlineTtsChain::with_transports(baidu, google);
        for code in ["zh", "en", "ja", "ko"] {
            let bytes = chain.fetch(&Lang::new(code), "hello").unwrap();
            assert_eq!(bytes, b"baidu");
        }
        assert_eq!(chain.baidu.call_count(), 4);
        assert_eq!(chain.google.call_count(), 0);
    }

    #[test]
    fn google_covers_languages_baidu_does_not() {
        let baidu = FakeTransport::responding(b"baidu");
        let google = FakeTransport::responding(b"google");
        let chain = OnlineTtsChain::with_transports(baidu, google);
        let bytes = chain.fetch(&Lang::new("fr"), "bonjour").unwrap();
        assert_eq!(bytes, b"google");
        assert_eq!(chain.baidu.call_count(), 0);
        assert_eq!(chain.google.call_count(), 1);
    }

    #[test]
    fn a_failed_baidu_request_falls_back_to_google_after_one_retry() {
        let baidu = FakeTransport::failing("网络不可达");
        let google = FakeTransport::responding(b"google");
        let chain = OnlineTtsChain::with_transports(baidu, google);
        let bytes = chain.fetch(&Lang::new("en"), "hello").unwrap();
        assert_eq!(bytes, b"google");
        assert_eq!(chain.baidu.call_count(), 2, "失败后应重试一次");
        assert_eq!(chain.google.call_count(), 1);
    }

    #[test]
    fn a_4xx_is_not_retried() {
        let baidu = FakeTransport::failing("TTS HTTP 403");
        let google = FakeTransport::responding(b"google");
        let chain = OnlineTtsChain::with_transports(baidu, google);
        chain.fetch(&Lang::new("en"), "hello").unwrap();
        assert_eq!(chain.baidu.call_count(), 1, "4xx 重试没有意义");
    }

    #[test]
    fn a_baidu_sized_chunk_is_resplit_before_google() {
        let baidu = FakeTransport::failing("网络不可达");
        let google = FakeTransport::responding(b"google");
        let chain = OnlineTtsChain::with_transports(baidu, google);
        let text = "a".repeat(350);
        let bytes = chain.fetch(&Lang::new("zh"), &text).unwrap();
        assert_eq!(bytes, b"googlegoogle", "两块 Google 音频应被拼接");
        assert_eq!(chain.google.call_count(), 2);
        let lengths: Vec<usize> = chain
            .google
            .calls
            .lock()
            .unwrap()
            .iter()
            .map(|request| request.url.len())
            .collect();
        assert!(lengths.iter().all(|length| *length < 400), "URL 不应超长");
    }

    #[test]
    fn all_sources_failing_reports_both_errors() {
        let baidu = FakeTransport::failing("百度不可达");
        let google = FakeTransport::failing("Google 不可达");
        let chain = OnlineTtsChain::with_transports(baidu, google);
        let error = chain.fetch(&Lang::new("en"), "hello").unwrap_err();
        let message = detail(&error);
        assert!(message.contains("百度"), "{message}");
        assert!(message.contains("Google"), "{message}");
    }

    #[test]
    fn a_google_timeout_is_remembered_and_skipped_on_the_next_click() {
        let google = FakeTransport::failing("TTS 连接超时或被重置");
        let chain = OnlineTtsChain::with_transports(FakeTransport::responding(b"baidu"), google);
        assert!(chain.fetch(&Lang::new("de"), "Benutzerhandbuch").is_err());
        assert_eq!(chain.google.call_count(), 1, "Google 超时后不重试");
        assert!(chain.fetch(&Lang::new("de"), "Benutzerhandbuch").is_err());
        assert_eq!(
            chain.google.call_count(),
            1,
            "冷却期内不应再次请求 Google"
        );
    }

    #[test]
    fn chunk_limit_follows_the_source_that_would_serve_the_language() {
        let chain = OnlineTtsChain::with_transports(
            FakeTransport::responding(b""),
            FakeTransport::responding(b""),
        );
        assert_eq!(chain.max_chunk_chars(&Lang::new("zh")), BaiduTts::MAX_CHARS);
        assert_eq!(chain.max_chunk_chars(&Lang::new("fr")), GoogleTts::MAX_CHARS);
    }

    #[test]
    fn support_covers_pool_languages_and_rejects_unknown_ones() {
        for code in ["zh", "en", "ja", "ko", "fr", "de", "ru", "ar", "th"] {
            assert!(OnlineTtsChain::supports(&Lang::new(code)), "{code} 应有在线源");
        }
        assert!(!OnlineTtsChain::supports(&Lang::new("xx")));
    }

    #[test]
    fn later_google_subchunks_lose_their_id3_header() {
        let mut tagged = b"ID3\x04\x00\x00\x00\x00\x00\x00".to_vec();
        tagged.extend_from_slice(b"audio");
        let google = FakeTransport::with_responses(vec![
            Ok(tagged.clone()),
            Ok(tagged.clone()),
            Ok(tagged),
        ]);
        let chain = OnlineTtsChain::with_transports(FakeTransport::failing("x"), google);
        let bytes = chain.fetch(&Lang::new("fr"), &"a".repeat(450)).unwrap();
        let header_count = bytes.windows(3).filter(|window| window == b"ID3").count();
        assert_eq!(header_count, 1, "Google 子块只保留第一个 ID3 头");
    }

    /// 真联网自测：默认链在本机网络下应至少有一个可达源（当前为百度）。
    /// 默认忽略；排查“在线朗读到底能不能出声”时显式运行。
    #[test]
    #[ignore = "需要联网访问在线朗读源"]
    fn the_default_chain_reaches_a_live_source() {
        let chain = OnlineTtsChain::default();
        for (code, text) in [
            ("zh", "你好世界"),
            ("en", "Hello world"),
            ("ja", "こんにちは"),
            ("ko", "안녕하세요"),
        ] {
            let bytes = chain
                .fetch(&Lang::new(code), text)
                .unwrap_or_else(|error| panic!("{code} 在线朗读失败：{error:?}"));
            assert!(bytes.len() > 100, "{code} 音频字节数异常：{}", bytes.len());
        }
    }

    /// 真联网自测：540 字符英文经 `SpeechManager` 按 400 上限切成两块后拼接，
    /// 产物落盘供 ffprobe 校验可解码与时长。默认忽略。
    #[test]
    #[ignore = "需要联网访问在线朗读源"]
    fn a_long_live_request_produces_a_decodable_stream() {
        let dir = std::env::temp_dir().join(format!("bead-tts-live-{}", std::process::id()));
        let manager = SpeechManager::new(OnlineTtsChain::default(), dir.clone());
        let text = "The quick brown fox jumps over the lazy dog. ".repeat(12);
        let path = manager
            .request(&Lang::new("en"), &text, &SpeechProfile::online())
            .expect("长文本在线朗读失败");
        let size = std::fs::metadata(&path).expect("读取音频").len();
        assert!(size > 20_000, "长文本音频过小：{size}");
        println!("audio={} bytes={size}", path.display());
    }

    /// 真联网自测：Google 不可达时错误里不能出现卡片原文或带 `q=` 的 URL；
    /// 第二次点击应命中冷却、立刻返回。默认忽略。
    #[test]
    #[ignore = "需要联网；验证不可达源不泄露原文"]
    fn an_unreachable_google_source_does_not_leak_text_and_cools_down() {
        let chain = OnlineTtsChain::default();
        let text = "Benutzerhandbuch";
        let started = std::time::Instant::now();
        let error = chain.fetch(&Lang::new("de"), text).unwrap_err();
        let message = detail(&error);
        assert!(!message.contains(text), "错误泄露原文：{message}");
        assert!(
            !message.contains("translate.googleapis"),
            "错误泄露请求 URL：{message}"
        );
        assert!(message.contains("Google"), "{message}");
        assert!(started.elapsed() < Duration::from_secs(5));

        let started = std::time::Instant::now();
        let _ = chain.fetch(&Lang::new("de"), text);
        assert!(
            started.elapsed() < Duration::from_millis(200),
            "冷却期内应立刻返回，实际 {:?}",
            started.elapsed()
        );
    }
}
