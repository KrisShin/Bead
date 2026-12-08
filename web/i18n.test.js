import { beforeEach, describe, expect, it } from 'vitest';
import {
  currentUiLanguage,
  resolveUiLanguage,
  setUiLanguage,
  t,
  UI_MESSAGES,
} from './i18n.js';
import { renderBoard } from './render.js';

describe('ui language', () => {
  beforeEach(() => {
    setUiLanguage('zh', 'zh-CN');
  });

  it('follows the system language when the preference is auto', () => {
    expect(resolveUiLanguage('auto', 'zh-CN')).toBe('zh');
    expect(resolveUiLanguage('auto', 'zh-Hant-TW')).toBe('zh');
    expect(resolveUiLanguage('auto', 'en-US')).toBe('en');
    expect(resolveUiLanguage('auto', 'ja-JP')).toBe('en');
  });

  it('an explicit preference wins over the system language', () => {
    expect(resolveUiLanguage('en', 'zh-CN')).toBe('en');
    expect(resolveUiLanguage('zh', 'en-US')).toBe('zh');
  });

  it('switching to English changes the rendered chrome without touching card text', () => {
    setUiLanguage('en', 'en-US');
    const html = renderBoard({
      view: 'expanded',
      locked: false,
      cards: [{ lang: 'zh', text: '你好', status: 'idle', authoritative: true }],
      settings: {
        selection_enabled: false,
        auto_read_clipboard: true,
        hover_delay_ms: 400,
        ui_language: 'en',
        selection_hotkey: 'Ctrl+Alt+Shift+B',
        autostart_enabled: false,
      },
      languagesOpen: true,
    });
    expect(currentUiLanguage()).toBe('en');
    expect(html).toContain('Bead · TopUtils');
    expect(html).toContain('Interface language');
    expect(html).toContain('Read clipboard automatically');
    // 设置面板打开时卡片区隐藏；卡片正文本身不参与翻译。
    const cardsHtml = renderBoard({
      view: 'expanded',
      locked: false,
      cards: [{ lang: 'zh', text: '你好', status: 'idle', authoritative: true }],
      settings: { selection_enabled: false, ui_language: 'en' },
      languagesOpen: false,
    });
    expect(cardsHtml).toContain('你好');
    expect(cardsHtml).toContain('Read aloud');
  });

  it('missing keys fall back to Chinese and never render undefined', () => {
    setUiLanguage('en', 'en-US');
    expect(t('nonexistent.key')).toBe('nonexistent.key');
    expect(t('head.clear')).toBe('Clear');
  });

  it('both dictionaries expose the same keys', () => {
    const zh = Object.keys(UI_MESSAGES.zh).sort();
    const en = Object.keys(UI_MESSAGES.en).sort();
    expect(en).toEqual(zh);
  });
});
