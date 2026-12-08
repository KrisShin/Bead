// 界面语言：只覆盖前端 chrome（标题、按钮、设置项、提示）；Rust 侧返回的
// 诊断文案暂保持中文。默认跟随系统，支持简体中文与 English。
//
// 为什么用平铺 key 而不是嵌套：模板字符串直接从字典取值，缺 key 时回退中文，
// 测试可以逐 key 检查两份字典是否对齐。

const MESSAGES = {
  zh: {
    'app.title': 'Bead · TopUtils',
    'capsule.expand': '展开 Bead',
    'capsule.hint': '悬停展开 · 按住可拖动位置',

    'provider.zerokey': '默认（免费）',
    'provider.tencent': '腾讯云',
    'provider.volc': '火山引擎',
    'provider.aliyun': '阿里云',
    'provider.baidu': '百度翻译',
    'provider.youdao': '有道',
    'provider.saved': '已保存（留空保持）',
    'provider.key': '密钥',
    'provider.secret': '第二密钥（腾讯/火山/阿里/百度/有道）',
    'provider.save': '保存',
    'provider.test': '测试连接',

    'settings.ui_language': '界面语言',
    'ui.auto': '跟随系统',
    'ui.zh': '简体中文',
    'ui.en': 'English',
    'settings.auto_read_clipboard': '自动读剪贴板',
    'settings.hover_prefix': '悬停 ',
    'settings.hover_suffix': ' ms 后展开',
    'settings.selection': '划词（快捷键触发取词）',
    'settings.hotkey': '快捷键',
    'settings.selection_unsupported': '当前平台暂不支持划词取词（快捷键与图标均不可用）。',
    'settings.selection_icon_unsupported': '自动选区图标暂不可用；选中文本后按快捷键即可翻译。',
    'settings.selection_permission': '尚未获得「辅助功能」权限：请在系统设置 → 隐私与安全性 → 辅助功能中勾选 Bead，然后重启应用。',
    'settings.autostart': '开机自启',
    'settings.speech_privacy': '朗读只使用本机已安装的语音包，不联网；没有语音包的语言不显示朗读按钮。',
    'settings.clear_history': '清空历史',
    'settings.check_updates': '检查更新',
    'about.product': 'Bead 官网',
    'about.product_title': 'Bead 产品官网',
    'about.toputils_title': 'TopUtils 主站',

    'ocr.engine': 'OCR 引擎',
    'ocr.builtin': '内置 PP-OCR（多语言）',
    'ocr.recommended': '推荐',
    'ocr.builtin_note': '自带插件、离线识别，准确率与稳定性更好',
    'ocr.builtin_need_download': '；需先下载模型',
    'ocr.selected': '✓ 已选',
    'ocr.system': '系统 OCR',
    'ocr.poor': '体验不佳',
    'ocr.system_note': '无需下载，但识别率与稳定性较差，建议改用内置方案',
    'ocr.status_not_installed': '未安装语言包；运行时与基础模型会随首次安装一起下载（{size}）。',
    'ocr.status_platform_system_only': '当前平台仅支持系统 OCR。',
    'ocr.status_installed': '已安装 v{version}；当前使用{engine}。',
    'ocr.runtime': '运行时与基础模型',
    'ocr.runtime_installed': '已安装',
    'ocr.runtime_pending': '首次安装语言包时一并下载（{size}）',
    'ocr.packs': '语言包',
    'ocr.packs_empty': '选择语言包（可多选）',
    'ocr.packs_installed': '已安装：{packs}',
    'ocr.pack_installed': '已安装',
    'ocr.install_selected': '下载所选',
    'ocr.install_selected_with_runtime': '下载所选（含运行时 {size}）',
    'ocr.remove_all': '删除全部',
    'ocr.effective_builtin': '内置 PP-OCR',
    'ocr.effective_system': '系统 OCR',
    'ocr.download': '下载 {size}',
    'ocr.reinstall': '重新安装',
    'ocr.remove': '删除',

    'history.region': '翻译历史',
    'history.title': '翻译历史 · 最近 10 条',
    'history.empty': '还没有翻译历史；成功翻译后会自动记在这里。',
    'history.empty_hint': 'Bead · TopUtils 出品',
    'history.list_separator': '、',

    'head.add_card': '添加一张卡片（最多 5 张）',
    'head.selection_on': '划词翻译已开启（点击关闭）',
    'head.selection_off': '划词翻译已关闭（点击开启）',
    'head.selection': '划词翻译',
    'head.history': '翻译历史',
    'head.history_close': '关闭翻译历史',
    'head.update': '下载新版 {version}',
    'head.settings': '设置',
    'head.settings_close': '关闭设置',
    'head.lock': '锁定',
    'head.locked': '已锁定（点击解锁）',
    'head.clear': '清空',

    'card.syncing': '同步中',
    'card.error': '同步失败',
    'card.close': '关闭此卡片',
    'card.grip_role': '拖拽手柄',
    'card.grip_label': '按住并拖动以调整卡片顺序',
    'card.grip_title': '按住并拖动调整顺序',
    'card.authoritative': '权威源',
    'card.retry': '重试',
    'card.speak': '朗读',
    'card.copy': '复制',
    'card.media_aria': '粘贴的图片缩略图',
    'card.media_close': '关闭缩略图',

    'speech.stop': '停止朗读',
    'speech.read': '朗读',
    'speech.env_unsupported': '当前环境无法播放在线朗读音频',
    'speech.file_unavailable': '朗读文件不可用：{error}',
    'speech.play_failed': '在线朗读音频播放失败',
    'speech.play_failed_detail': '在线朗读音频播放失败：{error}',
    'speech.request_failed': '朗读请求失败：{error}',
    'speech.unavailable': '当前无法朗读',

    'paste.failed': '识别失败',
    'paste.empty': '未识别到文字',
    'paste.pending': '识别中…',
    'ocr.progress_download': '下载',
    'ocr.progress_verify': '校验',
  },
  en: {
    'app.title': 'Bead · TopUtils',
    'capsule.expand': 'Expand Bead',
    'capsule.hint': 'Hover to expand · drag to move',

    'provider.zerokey': 'Default (free)',
    'provider.tencent': 'Tencent Cloud',
    'provider.volc': 'Volcengine',
    'provider.aliyun': 'Alibaba Cloud',
    'provider.baidu': 'Baidu Translate',
    'provider.youdao': 'Youdao',
    'provider.saved': 'Saved (leave blank to keep)',
    'provider.key': 'API key',
    'provider.secret': 'Second secret (Tencent/Volcengine/Alibaba/Baidu/Youdao)',
    'provider.save': 'Save',
    'provider.test': 'Test connection',

    'settings.ui_language': 'Interface language',
    'ui.auto': 'Follow system',
    'ui.zh': '简体中文',
    'ui.en': 'English',
    'settings.auto_read_clipboard': 'Read clipboard automatically',
    'settings.hover_prefix': 'Expand after hovering ',
    'settings.hover_suffix': ' ms',
    'settings.selection': 'Selection (hotkey capture)',
    'settings.hotkey': 'Hotkey',
    'settings.selection_unsupported': 'Selection capture is not available on this platform yet (neither the icon nor the hotkey works).',
    'settings.selection_icon_unsupported': 'The selection icon is not available yet; select text and press the hotkey to translate.',
    'settings.selection_permission': 'Accessibility permission is missing: enable Bead under System Settings → Privacy & Security → Accessibility, then restart the app.',
    'settings.autostart': 'Launch at login',
    'settings.speech_privacy': 'Speech uses only locally installed voices and never goes online. Languages without a local voice do not show the read-aloud button.',
    'settings.clear_history': 'Clear history',
    'settings.check_updates': 'Check for updates',
    'about.product': 'Bead website',
    'about.product_title': 'Bead product website',
    'about.toputils_title': 'TopUtils website',

    'ocr.engine': 'OCR engine',
    'ocr.builtin': 'Built-in PP-OCR (multi-language)',
    'ocr.recommended': 'Recommended',
    'ocr.builtin_note': 'Bundled, offline recognition with better accuracy and stability',
    'ocr.builtin_need_download': '; download the model first',
    'ocr.selected': '✓ Selected',
    'ocr.system': 'System OCR',
    'ocr.poor': 'Not recommended',
    'ocr.system_note': 'No download needed, but less accurate and stable; the built-in engine is recommended',
    'ocr.status_not_installed': 'No language packs installed. Runtime and shared models are downloaded with the first pack ({size}).',
    'ocr.status_platform_system_only': 'This platform only supports system OCR.',
    'ocr.status_installed': 'Installed v{version}; currently using {engine}.',
    'ocr.runtime': 'Runtime and shared models',
    'ocr.runtime_installed': 'Installed',
    'ocr.runtime_pending': 'Downloaded together with the first language pack ({size})',
    'ocr.packs': 'Language packs',
    'ocr.packs_empty': 'Select language packs (multi-select)',
    'ocr.packs_installed': 'Installed: {packs}',
    'ocr.pack_installed': 'Installed',
    'ocr.install_selected': 'Download selected',
    'ocr.install_selected_with_runtime': 'Download selected (incl. runtime {size})',
    'ocr.remove_all': 'Remove all',
    'ocr.effective_builtin': 'Built-in PP-OCR',
    'ocr.effective_system': 'System OCR',
    'ocr.download': 'Download {size}',
    'ocr.reinstall': 'Reinstall',
    'ocr.remove': 'Remove',

    'history.region': 'Translation history',
    'history.title': 'Translation history · latest 10',
    'history.empty': 'No history yet; successful translations are saved here automatically.',
    'history.empty_hint': 'Made by Bead · TopUtils',
    'history.list_separator': ', ',

    'head.add_card': 'Add a card (max 5)',
    'head.selection_on': 'Selection translation on (click to turn off)',
    'head.selection_off': 'Selection translation off (click to turn on)',
    'head.selection': 'Selection translation',
    'head.history': 'Translation history',
    'head.history_close': 'Close translation history',
    'head.update': 'Download {version}',
    'head.settings': 'Settings',
    'head.settings_close': 'Close settings',
    'head.lock': 'Lock',
    'head.locked': 'Locked (click to unlock)',
    'head.clear': 'Clear',

    'card.syncing': 'Syncing',
    'card.error': 'Sync failed',
    'card.close': 'Close this card',
    'card.grip_role': 'Drag handle',
    'card.grip_label': 'Press and drag to reorder cards',
    'card.grip_title': 'Press and drag to reorder',
    'card.authoritative': 'Source',
    'card.retry': 'Retry',
    'card.speak': 'Read aloud',
    'card.copy': 'Copy',
    'card.media_aria': 'Pasted image thumbnail',
    'card.media_close': 'Close thumbnail',

    'speech.stop': 'Stop reading',
    'speech.read': 'Read aloud',
    'speech.env_unsupported': 'Online speech audio cannot be played in this environment',
    'speech.file_unavailable': 'Speech file unavailable: {error}',
    'speech.play_failed': 'Online speech playback failed',
    'speech.play_failed_detail': 'Online speech playback failed: {error}',
    'speech.request_failed': 'Speech request failed: {error}',
    'speech.unavailable': 'Cannot read aloud right now',

    'paste.failed': 'Recognition failed',
    'paste.empty': 'No text recognized',
    'paste.pending': 'Recognizing…',
    'ocr.progress_download': 'Downloading',
    'ocr.progress_verify': 'Verifying',
  },
};

let current = 'zh';

export function detectSystemLanguage() {
  if (typeof navigator === 'undefined') return 'en';
  return navigator.languages?.[0] || navigator.language || 'en';
}

export function resolveUiLanguage(preference = 'auto', systemLanguage = detectSystemLanguage()) {
  if (preference === 'zh' || preference === 'en') return preference;
  return /^zh\b|^zh-/i.test(systemLanguage || '') ? 'zh' : 'en';
}

export function setUiLanguage(preference, systemLanguage = detectSystemLanguage()) {
  current = resolveUiLanguage(preference, systemLanguage);
  if (typeof document !== 'undefined') {
    document.documentElement.lang = current === 'zh' ? 'zh-CN' : 'en';
    const capsule = document.getElementById('capsule');
    if (capsule) {
      capsule.setAttribute('aria-label', t('capsule.expand'));
      capsule.setAttribute('title', t('capsule.hint'));
    }
    document.title = t('app.title');
  }
  return current;
}

export function currentUiLanguage() {
  return current;
}

export function t(key, params) {
  const table = MESSAGES[current] || MESSAGES.zh;
  const template = table[key] ?? MESSAGES.zh[key] ?? key;
  if (!params) return template;
  return template.replace(/\{(\w+)\}/g, (_, name) =>
    params[name] === undefined ? `{${name}}` : String(params[name]),
  );
}

export const UI_MESSAGES = MESSAGES;
