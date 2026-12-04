// 纯展示层：输入 Rust 给的 state 快照，输出 HTML 字符串。
// 组件全部在 components/ 目录中定义，这里只做组装。

import { escapeHtml } from './components/escape.js';
import { icon } from './components/icons.js';
import { t } from './i18n.js';
import {
  Capsule,
  HeadButton,
  Card,
  AddCardButton,
  langName,
} from './components/index.js';

// 只保留传统机器翻译引擎；大模型翻译（智谱 / 硅基流动 / 自定义 OpenAI）暂不开放。
const ENGINES = [
  ['zerokey', 'provider.zerokey'],
  ['deepl', 'DeepL Free'],
  ['tencent', 'provider.tencent'],
  ['volc', 'provider.volc'],
  ['aliyun', 'provider.aliyun'],
  ['baidu', 'provider.baidu'],
  ['youdao', 'provider.youdao'],
];

const EMPTY_PROVIDER = {
  engine: 'zerokey',
  has_key: false,
  has_secret: false,
  needs_secret: false,
  model: '',
  base_url: '',
};

export { escapeHtml };

/** 历史时间戳 → 本地 MM-DD HH:mm；无效时间不显示。 */
function historyTime(ms) {
  if (!Number.isFinite(ms) || ms <= 0) return '';
  const date = new Date(ms);
  const pad = (value) => String(value).padStart(2, '0');
  return `${pad(date.getMonth() + 1)}-${pad(date.getDate())} ${pad(date.getHours())}:${pad(date.getMinutes())}`;
}

/** 字节数 → 人类可读体积，用于设置页展示需要下载的大小。 */
function formatBytes(bytes) {
  const value = Number(bytes) || 0;
  if (value < 1024) return `${value} B`;
  if (value < 1024 * 1024) return `${(value / 1024).toFixed(1)} KB`;
  return `${(value / (1024 * 1024)).toFixed(1)} MB`;
}

/**
 * OCR 能力区块：引擎选择、需要下载的体积、内联进度与安装/删除。
 * 失败只在这里显示，不弹提示条；进度条由 app.js 订阅 `ocr-progress` 原地更新。
 */
function renderOcrSettings(settings) {
  const supported = settings.ocr_bundled_supported !== false;
  const packs = settings.ocr_packs ?? [];
  const installedAny = packs.some((pack) => pack.installed);
  const hasUninstalled = packs.some((pack) => !pack.installed);
  const busy = !!settings.ocr_busy;
  const selected = settings.ocr_engine === 'bundled' ? 'bundled' : 'system';
  const defaultSize = formatBytes(settings.ocr_total_size ?? 0);
  const runtimeSize = formatBytes(settings.ocr_runtime_size ?? 0);
  let status = t('ocr.status_not_installed', { size: defaultSize });
  if (!supported) {
    status = t('ocr.status_platform_system_only');
  } else if (installedAny) {
    const effective =
      settings.ocr_effective_engine === 'bundled'
        ? t('ocr.effective_builtin')
        : t('ocr.effective_system');
    status = t('ocr.status_installed', {
      version: escapeHtml(settings.ocr_version ?? ''),
      engine: effective,
    });
  }
  const runtime = settings.ocr_runtime_installed
    ? t('ocr.runtime_installed')
    : t('ocr.runtime_pending', { size: runtimeSize });
  const installedNames = packs
    .filter((pack) => pack.installed)
    .map((pack) => pack.name || pack.id)
    .join('、');
  const packSummary = installedAny
    ? t('ocr.packs_installed', { packs: installedNames })
    : t('ocr.packs_empty');
  const packRows = packs
    .map((pack) => {
      const id = escapeHtml(pack.id);
      const name = escapeHtml(pack.name || pack.id);
      const langs = escapeHtml((pack.languages ?? []).join(' / '));
      const size = formatBytes(pack.size);
      if (pack.installed) {
        return `<div class="ocr-pack ocr-pack--installed" data-pack-row="${id}">
          <input type="checkbox" checked disabled />
          <span class="ocr-pack__name">${name}</span>
          <span class="ocr-pack__langs">${langs}</span>
          <span class="ocr-pack__size">${size}</span>
          <span class="ocr-pack__badge">${t('ocr.pack_installed')}</span>
          <button type="button" data-action="ocr-remove-pack" data-pack="${id}">${t('ocr.remove')}</button>
        </div>`;
      }
      // 没有已安装包时默认勾选默认语言包（cjk），让“下载”一键可用。
      const checked = !installedAny && pack.id === 'cjk' ? ' checked' : '';
      return `<label class="ocr-pack">
        <input type="checkbox" data-ocr-pack="${id}"${checked} />
        <span class="ocr-pack__name">${name}</span>
        <span class="ocr-pack__langs">${langs}</span>
        <span class="ocr-pack__size">${size}</span>
      </label>`;
    })
    .join('');

  return `<span class="board__label">${t('ocr.engine')}</span>
    <label class="ocr-option ocr-option--recommended">
      <input type="radio" name="ocr-engine" data-ocr-engine="bundled"${selected === 'bundled' ? ' checked' : ''}${supported && installedAny ? '' : ' disabled'} />
      <span class="ocr-option__icon">${icon('ocr_builtin', { size: 16 })}</span>
      <span class="ocr-option__body">
        <span class="ocr-option__title">${t('ocr.builtin')}<span class="ocr-option__badge">${t('ocr.recommended')}</span></span>
        <span class="ocr-option__note">${t('ocr.builtin_note')}${installedAny ? '' : t('ocr.builtin_need_download')}</span>
      </span>
      <span class="ocr-option__check" aria-hidden="true">${t('ocr.selected')}</span>
    </label>
    <label class="ocr-option ocr-option--warn">
      <input type="radio" name="ocr-engine" data-ocr-engine="system"${selected === 'system' ? ' checked' : ''} />
      <span class="ocr-option__icon">${icon('ocr_system', { size: 16 })}</span>
      <span class="ocr-option__body">
        <span class="ocr-option__title">${t('ocr.system')}<span class="ocr-option__tag">${t('ocr.poor')}</span></span>
        <span class="ocr-option__note">${t('ocr.system_note')}</span>
      </span>
      <span class="ocr-option__check" aria-hidden="true">${t('ocr.selected')}</span>
    </label>
    <span class="board__hint" data-ocr-status>${status}</span>
    ${supported ? `<span class="board__hint">${t('ocr.runtime')}：${runtime}</span>
    <details class="ocr-pack-select"${installedAny ? '' : ' open'}>
      <summary><span class="ocr-pack-select__arrow">▾</span><span>${packSummary}</span></summary>
      <div class="ocr-pack-select__menu">${packRows}</div>
    </details>` : ''}
    ${settings.ocr_error ? `<span class="board__hint board__hint--error">${escapeHtml(settings.ocr_error)}</span>` : ''}
    <progress class="board__progress" data-ocr-progress max="${Math.max(settings.ocr_total_size ?? 0, 1)}" value="0"${busy ? '' : ' hidden'}></progress>
    <span class="board__actions">
      <button type="button" data-action="ocr-install"${!supported || busy || !hasUninstalled ? ' disabled' : ''}>${settings.ocr_runtime_installed ? t('ocr.install_selected') : t('ocr.install_selected_with_runtime', { size: runtimeSize })}</button>
      <button type="button" data-action="ocr-remove"${installedAny && !busy ? '' : ' disabled'}>${t('ocr.remove_all')}</button>
    </span>`;
}

export function renderBoard(view) {
  if (view.view !== 'expanded') return '';

  const cardCount = view.cards.length;
  const canClose = cardCount > 2;
  const canAdd = cardCount < 5;
  const usedCodes = view.cards.map((c) => c.lang);

  const cards = view.cards
    .map((card) => Card({ card, canClose, usedCodes }))
    .join('');

  // 设置面板：语言完全由卡片自己控制，设置里不再出现语言选项。
  const provider = view.provider ?? EMPTY_PROVIDER;
  const providerPanel = view.languagesOpen
    ? `<div class="board__provider">
    <select data-provider="engine">${ENGINES.map(
        ([code, label]) =>
          `<option value="${code}"${provider.engine === code ? ' selected' : ''}>${t(label)}</option>`,
      ).join('')}</select>
    <input type="password" data-provider="api_key" placeholder="${provider.has_key ? t('provider.saved') : t('provider.key')}" />
    <input type="password" data-provider="secret" placeholder="${provider.has_secret ? t('provider.saved') : t('provider.secret')}" />
    <button type="button" data-action="save-provider">${t('provider.save')}</button>
    <button type="button" data-action="test-provider">${t('provider.test')}</button>
  </div>`
    : '';

  const uiLanguage = view.settings?.ui_language ?? 'auto';
  const uiLanguageOption = (value, label) =>
    `<option value="${value}"${uiLanguage === value ? ' selected' : ''}>${t(label)}</option>`;
  const settingsSection =
    view.languagesOpen && view.settings
      ? `<div class="board__settings">
    <label>${t('settings.ui_language')} <select data-setting="ui_language">${uiLanguageOption('auto', 'ui.auto')}${uiLanguageOption('zh', 'ui.zh')}${uiLanguageOption('en', 'ui.en')}</select></label>
    <label><input type="checkbox" data-setting="auto_read_clipboard"${view.settings.auto_read_clipboard ? ' checked' : ''} />${t('settings.auto_read_clipboard')}</label>
    <label>${t('settings.hover_prefix')}<input type="number" data-setting="hover_delay_ms" value="${view.settings.hover_delay_ms}" min="50" max="2000" step="50" />${t('settings.hover_suffix')}</label>
    <label><input type="checkbox" data-setting="selection_enabled"${view.settings.selection_enabled ? ' checked' : ''}${view.settings.selection_hotkey_supported === false ? ' disabled' : ''} />${t('settings.selection')}</label>
    <label>${t('settings.hotkey')} <input type="text" data-setting="selection_hotkey" value="${escapeHtml(view.settings.selection_hotkey ?? '')}" spellcheck="false" autocomplete="off" /></label>
    ${view.settings.selection_hotkey_error ? `<span class="board__hint">${escapeHtml(view.settings.selection_hotkey_error)}</span>` : ''}
    ${view.settings.selection_watch_error ? `<span class="board__hint board__hint--error">${escapeHtml(view.settings.selection_watch_error)}</span>` : ''}
    ${view.settings.selection_hotkey_supported === false ? `<span class="board__hint">${t('settings.selection_unsupported')}</span>` : ''}
    ${view.settings.selection_hotkey_supported !== false && view.settings.selection_anchor_supported === false ? `<span class="board__hint">${t('settings.selection_icon_unsupported')}</span>` : ''}
    ${view.settings.selection_accessibility_granted === false ? `<span class="board__hint">${t('settings.selection_permission')}</span>` : ''}
    <label><input type="checkbox" data-setting="autostart" ${view.settings.autostart_enabled ? 'checked' : ''} />${t('settings.autostart')}</label>
    <span class="board__hint">${t('settings.speech_privacy')}</span>
    ${renderOcrSettings(view.settings)}
    <button type="button" data-action="clear-history">${t('settings.clear_history')}</button>
    <button type="button" data-action="check-updates">${t('settings.check_updates')}</button>
    <div class="board__about">
      <a class="board__about-brand" href="https://bead.toputils.top" target="_blank" rel="noreferrer" title="${t('about.product_title')}">${t('about.product')}</a>
      <a class="board__about-site" href="https://toputils.top" target="_blank" rel="noreferrer" title="${t('about.toputils_title')}">toputils.top</a>
    </div>
  </div>`
      : '';

  // 历史列表：与设置面板同一层的内联面板，打开时卡片区隐藏，不浮在卡片上。
  const historyItems = view.historyItems ?? [];
  const historyPanel = view.historyOpen
    ? `<div class="board__history" role="region" aria-label="${t('history.region')}">
    <div class="history__head">
      <span class="history__title">${t('history.title')}</span>
      <button type="button" data-action="clear-history">${t('settings.clear_history')}</button>
    </div>
    ${
      historyItems.length
        ? `<ul class="history__list">${historyItems
            .map((item) => {
              const langs = (item.targets ?? []).map((code) => langName(code)).join(t('history.list_separator'));
              const time = historyTime(item.created_at_ms);
              const meta = [langs, time].filter(Boolean).join(' · ');
              return `<li><button type="button" class="history__item" data-action="apply-history" data-id="${item.id}">
        <span class="history__text">${escapeHtml(item.snippet ?? '')}</span>
        <span class="history__meta">${escapeHtml(meta)}</span>
      </button></li>`;
            })
            .join('')}</ul>`
        : `<p class="history__empty">${t('history.empty')}</p><p class="history__empty-hint">${t('history.empty_hint')}</p>`
    }
  </div>`
    : '';

  // 面板头：标题 + icon 按钮组 + 可选添加按钮
  const addBtn = canAdd ? AddCardButton() : '';
  const pinLabel = view.locked ? t('head.locked') : t('head.lock');
  const selectionOn = view.settings?.selection_enabled;

  return `<section id="board" class="board" data-card-count="${cardCount}">
  <header class="board__head">
    <span class="board__title">${t('app.title')}</span>
    ${addBtn}
    <div class="board__actions">
      ${HeadButton({
        action: 'selection-toggle',
        iconName: selectionOn ? 'selection' : 'selection_off',
        label: selectionOn ? t('head.selection_on') : t('head.selection_off'),
        ariaLabel: t('head.selection'),
        pressed: Boolean(selectionOn),
        className: 'icon-btn--selection',
        // 平台没有全局热键时（Linux）不做假开关：按钮置灰，能力说明在设置页。
        disabled: view.settings?.selection_hotkey_supported === false,
      })}
      ${HeadButton({
        action: 'history',
        iconName: 'history',
        title: t('head.history'),
        ariaLabel: t('head.history'),
        label: view.historyOpen ? t('head.history_close') : t('head.history'),
        pressed: Boolean(view.historyOpen),
        className: 'icon-btn--history',
      })}
      ${view.update_latest ? `<button type="button" class="icon-btn" data-action="open-release" title="${t('head.update', { version: escapeHtml(view.update_latest) })}">${escapeHtml(view.update_latest)}</button>` : ''}
      ${HeadButton({
        action: 'languages',
        iconName: 'settings',
        title: t('head.settings'),
        label: view.languagesOpen ? t('head.settings_close') : t('head.settings'),
        ariaLabel: t('head.settings'),
        pressed: Boolean(view.languagesOpen),
        className: 'icon-btn--settings',
      })}
      ${HeadButton({
        action: 'pin',
        iconName: view.locked ? 'lock' : 'unlock',
        label: pinLabel,
        ariaLabel: t('head.lock'),
        pressed: Boolean(view.locked),
        className: 'icon-btn--lock',
      })}
      ${HeadButton({ action: 'clear', iconName: 'clear', label: t('head.clear') })}
    </div>
  </header>
  ${providerPanel}
  ${settingsSection}
  ${historyPanel}
  ${view.languagesOpen || view.historyOpen ? '' : `<div class="board__cards">${cards}</div>`}
</section>`;
}
