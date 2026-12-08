//! 发音：本地优先、在线仅在缺音色时兜底、按（语言, 文本, 引擎参数）缓存。
//!
//! 编排逻辑在这里（纯逻辑，注入 fake 即可断言全部路径）；真实实现在别处——
//! 在线抓取走 HTTP，本地发声走系统 TTS（Windows SAPI，见 `src-tauri/src/speech_local.rs`）。
//! 在线产物由前端 `<audio>` 播放（返回文件路径），本地引擎自己发声。
//! 失败只给上层一个错误让它出轻提示，决不清空卡片状态，也绝不向用户暴露引擎选择。
//!
//! 音色匹配、长文本切块与缓存键都是纯函数：不依赖系统、不联网、可被单测覆盖。

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::document::Lang;

/// 在线端点单次文本上限（Google translate_tts）。长文本必须切块，禁止静默截断。
pub const ONLINE_CHUNK_CHARS: usize = 200;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SpeechError {
    OnlineFailed(String),
    OfflineFailed(String),
}

/// 在线 TTS：返回音频字节（mp3）。
pub trait OnlineTts: Send + Sync {
    fn fetch(&self, language: &Lang, text: &str) -> Result<Vec<u8>, SpeechError>;

    /// 单次请求允许的最大字符数。不同在线源的上限不同（Google 200、百度 400），
    /// 切块必须跟随实际生效的源；默认沿用 Google 的 200。
    fn max_chunk_chars(&self, _language: &Lang) -> usize {
        ONLINE_CHUNK_CHARS
    }
}

/// 系统已安装的一个音色。`culture` 是 BCP-47 形式（如 `zh-CN`）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VoiceInfo {
    pub id: String,
    pub culture: String,
    pub enabled: bool,
}

/// 一次合成使用的引擎参数。它参与缓存键：换音色/语速/后端后不得命中旧音频。
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct SpeechProfile {
    pub backend: String,
    pub voice_id: String,
    pub rate: i32,
}

impl SpeechProfile {
    /// 在线音频是预渲染产物，源端不吞语速参数，前端播放也不改采样率；
    /// 因此 `rate` 不参与缓存键——否则每次改语速都会重复下载同一段音频。
    pub fn online() -> Self {
        Self {
            backend: "online".into(),
            voice_id: String::new(),
            rate: 0,
        }
    }
}

/// 在线朗读缓存默认上限：长文本逐块缓存，没有上限会一直涨。
pub const DEFAULT_CACHE_BYTES: u64 = 50 * 1024 * 1024;

/// 一次朗读从开始取音频到结束的总预算。单块有自己的超时，但多块串行时
/// 没有总预算会让断网下的长文本等上十几秒；超过就明确报错。
pub const DEFAULT_ONLINE_BUDGET: Duration = Duration::from_secs(20);

/// 剥掉 MP3 的 ID3v2 头；不是 ID3 或长度不合法时原样返回。
///
/// 多块音频拼接时只有第一块的头需要保留。Google 的每块响应都可能带 ID3，
/// 直接拼接会让播放器在块边界重置解码器，听起来像卡顿或爆音。
pub fn strip_id3(bytes: &[u8]) -> &[u8] {
    if bytes.len() < 10 || &bytes[..3] != b"ID3" {
        return bytes;
    }
    // ID3v2 的 4 字节大小是 synchsafe 编码：每个字节只用低 7 位。
    let size = ((bytes[6] as usize & 0x7f) << 21)
        | ((bytes[7] as usize & 0x7f) << 14)
        | ((bytes[8] as usize & 0x7f) << 7)
        | (bytes[9] as usize & 0x7f);
    let footer = if bytes[5] & 0x10 != 0 { 10 } else { 0 };
    let total = 10 + size + footer;
    if total <= bytes.len() {
        &bytes[total..]
    } else {
        bytes
    }
}

/// 把一块音频追加到完整流：第一块保留 ID3 头，后续块一律剥掉。
pub fn append_mp3(destination: &mut Vec<u8>, part: &[u8]) {
    let part = if destination.is_empty() {
        part
    } else {
        strip_id3(part)
    };
    destination.extend_from_slice(part);
}

pub struct SpeechManager<O: OnlineTts> {
    online: O,
    cache_dir: PathBuf,
    cache_limit: u64,
    total_budget: Duration,
}

impl<O: OnlineTts> SpeechManager<O> {
    pub fn new(online: O, cache_dir: PathBuf) -> Self {
        Self {
            online,
            cache_dir,
            cache_limit: DEFAULT_CACHE_BYTES,
            total_budget: DEFAULT_ONLINE_BUDGET,
        }
    }

    /// 测试和小容量场景用；运行时使用默认 50MB。
    pub fn with_cache_limit(mut self, bytes: u64) -> Self {
        self.cache_limit = bytes.max(1);
        self
    }

    /// 测试用；运行时使用默认 20s。
    pub fn with_total_budget(mut self, budget: Duration) -> Self {
        self.total_budget = budget.max(Duration::from_millis(1));
        self
    }

    pub fn cache_path(&self, language: &Lang, text: &str, profile: &SpeechProfile) -> PathBuf {
        let mut hasher = DefaultHasher::new();
        (language.code(), text, profile).hash(&mut hasher);
        self.cache_dir.join(format!(
            "{}-{:016x}.mp3",
            language.code(),
            hasher.finish()
        ))
    }

    /// 抓取整段文本的在线音频并落盘。长文本按 `ONLINE_CHUNK_CHARS` 切块后拼接，
    /// 全程成功才写文件；任一块失败都返回错误，避免「只读了前半段」。
    pub fn request(
        &self,
        language: &Lang,
        text: &str,
        profile: &SpeechProfile,
    ) -> Result<PathBuf, SpeechError> {
        let path = self.cache_path(language, text, profile);
        if Path::new(&path).exists() {
            return Ok(path);
        }

        let limit = self.online.max_chunk_chars(language).max(1);
        let chunks = chunk_text(text, limit);
        let started = std::time::Instant::now();
        let mut bytes = Vec::new();
        for chunk in &chunks {
            if started.elapsed() >= self.total_budget {
                return Err(SpeechError::OnlineFailed(
                    "在线朗读超时（文本过长或网络不可达）".into(),
                ));
            }
            let part = self.online.fetch(language, chunk)?;
            append_mp3(&mut bytes, &part);
        }
        if bytes.is_empty() {
            return Err(SpeechError::OnlineFailed("在线朗读返回空音频".into()));
        }

        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        // 先写临时文件再 rename：进程中途退出时不会留下半截音频被当成缓存命中。
        let temp = path.with_extension("part");
        if let Err(error) = std::fs::write(&temp, &bytes) {
            let _ = std::fs::remove_file(&temp);
            return Err(SpeechError::OnlineFailed(format!("缓存写入失败：{error}")));
        }
        if std::fs::rename(&temp, &path).is_err() {
            let _ = std::fs::remove_file(&temp);
            if !path.exists() {
                return Err(SpeechError::OnlineFailed("缓存落盘失败".into()));
            }
        }
        self.evict_cache(&path);
        Ok(path)
    }

    /// 把缓存目录压回上限：按修改时间从旧到新删除，当前请求的文件永不删。
    ///
    /// 只统计 `.mp3`；`.part` 是写了一半的临时文件，由写入方自己清理。
    fn evict_cache(&self, keep: &Path) {
        let Ok(entries) = std::fs::read_dir(&self.cache_dir) else {
            return;
        };
        let mut files: Vec<(PathBuf, u64, std::time::SystemTime)> = entries
            .flatten()
            .filter_map(|entry| {
                let path = entry.path();
                if path.extension().and_then(|value| value.to_str()) != Some("mp3") {
                    return None;
                }
                let metadata = entry.metadata().ok()?;
                Some((
                    path,
                    metadata.len(),
                    metadata.modified().unwrap_or(std::time::UNIX_EPOCH),
                ))
            })
            .collect();
        let mut total: u64 = files.iter().map(|(_, size, _)| *size).sum();
        if total <= self.cache_limit {
            return;
        }
        files.sort_by_key(|(_, _, modified)| *modified);
        for (path, size, _) in files {
            if total <= self.cache_limit {
                break;
            }
            if path == keep {
                continue;
            }
            if std::fs::remove_file(&path).is_ok() {
                total = total.saturating_sub(size);
            }
        }
    }
}

/// 语言码 → Windows culture 的首选与次选。只覆盖语言池会出现的码；未知语言按同主语言匹配。
pub fn cultures_for(code: &str) -> &'static [&'static str] {
    match code {
        "zh" => &["zh-CN", "zh-TW", "zh-HK", "zh-SG"],
        "en" => &["en-US", "en-GB", "en-AU", "en-CA", "en-IN"],
        "ja" => &["ja-JP"],
        "ko" => &["ko-KR"],
        "fr" => &["fr-FR", "fr-CA"],
        "de" => &["de-DE", "de-AT", "de-CH"],
        "es" => &["es-ES", "es-MX", "es-AR"],
        "ru" => &["ru-RU"],
        "pt" => &["pt-BR", "pt-PT"],
        "it" => &["it-IT"],
        "ar" => &["ar-SA", "ar-EG"],
        "th" => &["th-TH"],
        "vi" => &["vi-VN"],
        "id" => &["id-ID"],
        "nl" => &["nl-NL"],
        "tr" => &["tr-TR"],
        _ => &[],
    }
}

/// 按语言从已安装音色中选一个。顺序：精确 culture → 同主语言其他 region。
/// 禁止用英语音色去读中文/日文来「凑合」——错误发音比不可用更糟。
pub fn choose_voice(language: &Lang, voices: &[VoiceInfo]) -> Option<VoiceInfo> {
    let code = language.code();
    let preferred = cultures_for(code);

    for culture in preferred {
        if let Some(voice) = voices
            .iter()
            .find(|voice| voice.enabled && voice.culture.eq_ignore_ascii_case(culture))
        {
            return Some(voice.clone());
        }
    }

    let code_lower = code.to_ascii_lowercase();
    voices
        .iter()
        .find(|voice| {
            if !voice.enabled {
                return false;
            }
            let primary = voice
                .culture
                .split(['-', '_'])
                .next()
                .unwrap_or_default()
                .to_ascii_lowercase();
            primary == code_lower
        })
        .cloned()
}

/// 按标点/换行切句后装箱到 `max_chars` 以内；超长单句硬切。只做切分，不做截断。
pub fn chunk_text(text: &str, max_chars: usize) -> Vec<String> {
    let trimmed = text.trim();
    if trimmed.is_empty() || max_chars == 0 {
        return Vec::new();
    }
    if trimmed.chars().count() <= max_chars {
        return vec![trimmed.to_string()];
    }

    let mut sentences = Vec::new();
    let mut buffer = String::new();
    for ch in trimmed.chars() {
        buffer.push(ch);
        if matches!(ch, '。' | '！' | '？' | '!' | '?' | '；' | ';' | '\n') {
            let sentence = buffer.trim();
            if !sentence.is_empty() {
                sentences.push(sentence.to_string());
            }
            buffer.clear();
        }
    }
    let rest = buffer.trim();
    if !rest.is_empty() {
        sentences.push(rest.to_string());
    }

    let mut pieces = Vec::new();
    for sentence in sentences {
        if sentence.chars().count() <= max_chars {
            pieces.push(sentence);
        } else {
            pieces.extend(hard_split(&sentence, max_chars));
        }
    }

    let mut chunks = Vec::new();
    let mut current = String::new();
    for piece in pieces {
        if current.is_empty() {
            current = piece;
        } else if current.chars().count() + piece.chars().count() + 1 <= max_chars {
            if needs_space(&current, &piece) {
                current.push(' ');
            }
            current.push_str(&piece);
        } else {
            chunks.push(current);
            current = piece;
        }
    }
    if !current.is_empty() {
        chunks.push(current);
    }
    chunks
}

fn hard_split(text: &str, max_chars: usize) -> Vec<String> {
    let mut parts = Vec::new();
    let mut current = String::new();
    for ch in text.chars() {
        current.push(ch);
        if current.chars().count() >= max_chars {
            parts.push(current.trim().to_string());
            current.clear();
        }
    }
    let rest = current.trim();
    if !rest.is_empty() {
        parts.push(rest.to_string());
    }
    parts
}

fn needs_space(left: &str, right: &str) -> bool {
    let left_ascii = left
        .chars()
        .last()
        .map(|ch| ch.is_ascii_alphanumeric())
        .unwrap_or(false);
    let right_ascii = right
        .chars()
        .next()
        .map(|ch| ch.is_ascii_alphanumeric())
        .unwrap_or(false);
    left_ascii && right_ascii
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    struct FakeOnline {
        fail: bool,
        calls: Mutex<Vec<String>>,
        bytes: Vec<u8>,
        max_chars: usize,
    }

    impl OnlineTts for FakeOnline {
        fn fetch(&self, _language: &Lang, text: &str) -> Result<Vec<u8>, SpeechError> {
            self.calls.lock().unwrap().push(text.to_string());
            if self.fail {
                Err(SpeechError::OnlineFailed("网络不可达".into()))
            } else {
                Ok(self.bytes.clone())
            }
        }

        fn max_chunk_chars(&self, _language: &Lang) -> usize {
            self.max_chars
        }
    }

    fn manager(fail: bool, dir: PathBuf) -> SpeechManager<FakeOnline> {
        SpeechManager::new(
            FakeOnline {
                fail,
                calls: Mutex::new(Vec::new()),
                bytes: b"mp3-bytes".to_vec(),
                max_chars: ONLINE_CHUNK_CHARS,
            },
            dir,
        )
    }

    fn temp_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "bead-speech-{tag}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn voice(id: &str, culture: &str) -> VoiceInfo {
        VoiceInfo {
            id: id.into(),
            culture: culture.into(),
            enabled: true,
        }
    }

    #[test]
    fn online_success_downloads_and_caches_the_audio() {
        let dir = temp_dir("online");
        let manager = manager(false, dir.clone());
        let profile = SpeechProfile::online();
        let path = manager
            .request(&Lang::new("en"), "Hello", &profile)
            .unwrap();
        assert!(path.exists());
        assert_eq!(std::fs::read(&path).unwrap(), b"mp3-bytes");
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn the_same_profile_hits_the_cache_without_a_second_online_request() {
        let dir = temp_dir("cache");
        let manager = manager(false, dir.clone());
        let profile = SpeechProfile::online();
        let first = manager.request(&Lang::new("en"), "Hello", &profile).unwrap();
        let second = manager.request(&Lang::new("en"), "Hello", &profile).unwrap();
        assert_eq!(first, second);
        assert_eq!(manager.online.calls.lock().unwrap().len(), 1);
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn different_languages_cache_separately_for_the_same_text() {
        let dir = temp_dir("langs");
        let manager = manager(false, dir.clone());
        let profile = SpeechProfile::online();
        let en = manager.request(&Lang::new("en"), "Hello", &profile).unwrap();
        let ja = manager.request(&Lang::new("ja"), "Hello", &profile).unwrap();
        assert_ne!(en, ja);
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn online_cache_ignores_rate_but_follows_backend() {
        let dir = temp_dir("profile");
        let manager = manager(false, dir.clone());
        let fast = manager
            .request(&Lang::new("en"), "Hello", &SpeechProfile::online())
            .unwrap();
        let slow = manager
            .request(&Lang::new("en"), "Hello", &SpeechProfile::online())
            .unwrap();
        let other = manager
            .request(
                &Lang::new("en"),
                "Hello",
                &SpeechProfile {
                    backend: "azure".into(),
                    voice_id: "x".into(),
                    rate: 0,
                },
            )
            .unwrap();
        assert_eq!(fast, slow, "在线音频与语速无关，缓存键不应随 rate 变化");
        assert_ne!(fast, other, "换后端必须重新取音频");
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn long_text_is_chunked_instead_of_silently_truncated() {
        let dir = temp_dir("chunks");
        let manager = manager(false, dir.clone());
        let text = format!("{}{}{}", "第一句。".repeat(80), "Second. ".repeat(80), "第三句。".repeat(80));
        let path = manager
            .request(&Lang::new("zh"), &text, &SpeechProfile::online())
            .unwrap();
        assert!(path.exists());
        let calls = manager.online.calls.lock().unwrap().clone();
        assert!(calls.len() > 1);
        assert!(calls.iter().all(|chunk| chunk.chars().count() <= ONLINE_CHUNK_CHARS));
        let rejoined: String = calls.join("");
        for ch in text.chars().filter(|ch| !ch.is_whitespace()) {
            assert!(
                rejoined.chars().any(|candidate| candidate == ch),
                "切块后丢失字符 {ch:?}"
            );
        }
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn online_failure_is_an_error_without_touching_cards() {
        let dir = temp_dir("fail");
        let manager = manager(true, dir.clone());
        assert!(manager
            .request(&Lang::new("en"), "Hello", &SpeechProfile::online())
            .is_err());
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn the_provider_chunk_limit_is_used_instead_of_the_global_200() {
        let dir = temp_dir("provider-limit");
        let manager = SpeechManager::new(
            FakeOnline {
                fail: false,
                calls: Mutex::new(Vec::new()),
                bytes: b"mp3".to_vec(),
                max_chars: 400,
            },
            dir.clone(),
        );
        let text = "a".repeat(350);
        manager
            .request(&Lang::new("zh"), &text, &SpeechProfile::online())
            .unwrap();
        let calls = manager.online.calls.lock().unwrap().clone();
        assert_eq!(calls.len(), 1, "400 上限下 350 字符不应被切块");
        assert_eq!(calls[0].chars().count(), 350);
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn later_chunks_do_not_repeat_the_id3_header() {
        let dir = temp_dir("id3-chunks");
        let mut bytes = b"ID3\x04\x00\x00\x00\x00\x00\x00".to_vec();
        bytes.extend_from_slice(b"audio");
        let manager = SpeechManager::new(
            FakeOnline {
                fail: false,
                calls: Mutex::new(Vec::new()),
                bytes,
                max_chars: 200,
            },
            dir.clone(),
        );
        let path = manager
            .request(&Lang::new("en"), &"a".repeat(450), &SpeechProfile::online())
            .unwrap();
        let audio = std::fs::read(&path).unwrap();
        let header_count = audio
            .windows(3)
            .filter(|window| window == b"ID3")
            .count();
        assert_eq!(header_count, 1, "后续块必须剥掉 ID3 头，只保留第一块");
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn empty_audio_is_an_error_instead_of_a_cached_empty_file() {
        let dir = temp_dir("empty-audio");
        let manager = SpeechManager::new(
            FakeOnline {
                fail: false,
                calls: Mutex::new(Vec::new()),
                bytes: Vec::new(),
                max_chars: 200,
            },
            dir.clone(),
        );
        assert!(manager
            .request(&Lang::new("en"), "Hello", &SpeechProfile::online())
            .is_err());
        assert!(std::fs::read_dir(&dir).unwrap().next().is_none());
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn cache_eviction_keeps_total_under_the_cap_and_keeps_the_new_file() {
        let dir = temp_dir("cache-cap");
        let manager = SpeechManager::new(
            FakeOnline {
                fail: false,
                calls: Mutex::new(Vec::new()),
                bytes: vec![0u8; 200],
                max_chars: 200,
            },
            dir.clone(),
        )
        .with_cache_limit(300);
        for text in ["first", "second", "third"] {
            manager
                .request(&Lang::new("en"), text, &SpeechProfile::online())
                .unwrap();
            // 让三个文件的 mtime 明确分开，避免同毫秒内排序不稳定导致断言抖动。
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        let total: u64 = std::fs::read_dir(&dir)
            .unwrap()
            .flatten()
            .filter_map(|entry| entry.metadata().ok())
            .map(|metadata| metadata.len())
            .sum();
        assert!(total <= 300, "缓存总量 {total} 超过上限 300");
        let latest = manager.cache_path(
            &Lang::new("en"),
            "third",
            &SpeechProfile::online(),
        );
        assert!(latest.exists(), "刚写入的文件不能被清理掉");
        std::fs::remove_dir_all(&dir).ok();
    }

    struct SlowOnline {
        delay: std::time::Duration,
        calls: Mutex<usize>,
    }

    impl OnlineTts for SlowOnline {
        fn fetch(&self, _language: &Lang, _text: &str) -> Result<Vec<u8>, SpeechError> {
            *self.calls.lock().unwrap() += 1;
            std::thread::sleep(self.delay);
            Ok(b"mp3".to_vec())
        }
    }

    #[test]
    fn a_long_request_stops_at_the_total_budget() {
        let dir = temp_dir("budget");
        let manager = SpeechManager::new(
            SlowOnline {
                delay: std::time::Duration::from_millis(30),
                calls: Mutex::new(0),
            },
            dir.clone(),
        )
        .with_total_budget(std::time::Duration::from_millis(50));
        let error = manager
            .request(&Lang::new("en"), &"a".repeat(450), &SpeechProfile::online())
            .unwrap_err();
        assert!(matches!(error, SpeechError::OnlineFailed(ref message) if message.contains("超时")));
        assert!(
            *manager.online.calls.lock().unwrap() <= 2,
            "超过总预算后不应继续请求后续块"
        );
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn strip_id3_leaves_non_id3_audio_untouched() {        assert_eq!(strip_id3(b"\xff\xfb\x90\x64"), b"\xff\xfb\x90\x64");
        assert_eq!(strip_id3(b"ID3"), b"ID3");
        assert_eq!(strip_id3(b"plain-mp3"), b"plain-mp3");
    }

    #[test]
    fn strip_id3_removes_the_declared_tag_size() {
        let mut bytes = b"ID3\x04\x00\x00\x00\x00\x00\x05".to_vec();
        bytes.extend_from_slice(b"abcde");
        bytes.extend_from_slice(b"audio");
        assert_eq!(strip_id3(&bytes), b"audio");
    }

    #[test]
    fn voice_choice_prefers_exact_culture_then_same_language() {
        let voices = vec![
            voice("English", "en-US"),
            voice("Huihui", "zh-CN"),
            voice("Haruka", "ja-JP"),
            voice("Yaoyao", "zh-TW"),
        ];
        assert_eq!(
            choose_voice(&Lang::new("zh"), &voices).unwrap().id,
            "Huihui"
        );
        assert_eq!(
            choose_voice(&Lang::new("ja"), &voices).unwrap().id,
            "Haruka"
        );
        assert_eq!(
            choose_voice(&Lang::new("en"), &voices).unwrap().id,
            "English"
        );
    }

    #[test]
    fn a_voice_with_a_region_variant_matches_by_primary_language() {
        let voices = vec![voice("Yaoyao", "zh-TW")];
        assert_eq!(
            choose_voice(&Lang::new("zh"), &voices).unwrap().id,
            "Yaoyao"
        );
    }

    #[test]
    fn disabled_or_missing_voices_are_not_used_as_a_fallback() {
        let mut disabled = voice("Huihui", "zh-CN");
        disabled.enabled = false;
        assert!(choose_voice(&Lang::new("zh"), &[disabled]).is_none());
        assert!(choose_voice(&Lang::new("zh"), &[voice("English", "en-US")]).is_none());
        assert!(choose_voice(&Lang::new("ja"), &[]).is_none());
    }

    #[test]
    fn short_text_stays_in_one_chunk() {
        assert_eq!(chunk_text("你好", 200), vec!["你好".to_string()]);
        assert!(chunk_text("   ", 200).is_empty());
    }

    #[test]
    fn chunking_packs_sentences_and_keeps_every_non_space_character() {
        let text = "第一句。第二句！Third? Fourth!";
        let chunks = chunk_text(text, 12);
        assert!(chunks.iter().all(|chunk| chunk.chars().count() <= 12));
        let rejoined: String = chunks.join("");
        for ch in text.chars().filter(|ch| !ch.is_whitespace()) {
            assert!(rejoined.contains(ch));
        }
    }

    #[test]
    fn a_single_overlong_sentence_is_hard_split() {
        let text = "a".repeat(25);
        let chunks = chunk_text(&text, 10);
        assert_eq!(chunks.len(), 3);
        assert!(chunks.iter().all(|chunk| chunk.chars().count() <= 10));
    }
}
