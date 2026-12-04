//! macOS 划词取词：Carbon 全局热键 + Accessibility 读取选区文本 + Cmd+C 兜底。
//!
//! 为什么这样而不那样：
//! - 热键用 Carbon `RegisterEventHotKey`：不抢按键、不需要输入监控权限，事件仍由
//!   应用主线程的 run loop 派发，和 Tauri/tao 的 NSApplication 事件循环共存。
//! - 优先读 `AXSelectedText`：不改剪贴板、不伪造按键；只有目标控件不暴露 AX 文本
//!   （Electron 之外的少数应用）才退回模拟 Cmd+C，并在读完后恢复原剪贴板。
//! - 自动选区图标（鼠标抬起后自动出现的小按钮）不在本模块：它需要额外的非激活面板
//!   与鼠标监听，M2 先交付「快捷键取词」这条稳定路径；设置页如实说明图标不可用。
//! - 没有辅助功能权限时 `AXIsProcessTrusted` 为假：调用方据此在设置页置灰能力并
//!   引导用户去系统设置，不静默 no-op（项目规范第 8 条）。
//!
//! 本文件只在 macOS 上编译；Windows 上无法实机验证，编译与运行验证由 CI / 真机完成。

use std::ffi::c_void;
use std::os::raw::{c_char, c_int};
use std::ptr;
use std::sync::{Arc, Mutex};

type OSStatus = c_int;
type CFTypeRef = *const c_void;
type CFStringRef = *const c_void;
type AXUIElementRef = *const c_void;
type EventRef = *mut c_void;
type EventTargetRef = *mut c_void;
type EventHandlerRef = *mut c_void;
type EventHandlerCallRef = *mut c_void;
type EventHotKeyRef = *mut c_void;
type EventHandlerProcPtr =
    Option<unsafe extern "C" fn(EventHandlerCallRef, EventRef, *mut c_void) -> OSStatus>;

#[repr(C)]
struct EventTypeSpec {
    event_class: u32,
    event_kind: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct EventHotKeyID {
    signature: u32,
    id: u32,
}

#[link(name = "Carbon", kind = "framework")]
extern "C" {
    fn GetApplicationEventTarget() -> EventTargetRef;
    fn InstallEventHandler(
        target: EventTargetRef,
        handler: EventHandlerProcPtr,
        num_types: usize,
        types: *const EventTypeSpec,
        user_data: *mut c_void,
        out_ref: *mut EventHandlerRef,
    ) -> OSStatus;
    fn RemoveEventHandler(handler: EventHandlerRef) -> OSStatus;
    fn RegisterEventHotKey(
        key_code: u32,
        modifiers: u32,
        hotkey_id: EventHotKeyID,
        target: EventTargetRef,
        options: u32,
        out_ref: *mut EventHotKeyRef,
    ) -> OSStatus;
    fn UnregisterEventHotKey(hotkey: EventHotKeyRef) -> OSStatus;
    fn GetEventParameter(
        event: EventRef,
        name: u32,
        desired_type: u32,
        actual_type: *mut u32,
        buffer_size: usize,
        actual_size: *mut usize,
        data: *mut c_void,
    ) -> OSStatus;
}

#[link(name = "ApplicationServices", kind = "framework")]
extern "C" {
    fn AXIsProcessTrusted() -> u8;
    fn AXUIElementCreateSystemWide() -> AXUIElementRef;
    fn AXUIElementCopyAttributeValue(
        element: AXUIElementRef,
        attribute: CFStringRef,
        value: *mut CFTypeRef,
    ) -> OSStatus;
}

#[link(name = "CoreGraphics", kind = "framework")]
extern "C" {
    fn CGEventSourceCreate(state_id: i32) -> *mut c_void;
    fn CGEventCreateKeyboardEvent(
        source: *const c_void,
        virtual_key: u16,
        key_down: bool,
    ) -> *mut c_void;
    fn CGEventSetFlags(event: *mut c_void, flags: u64);
    fn CGEventPost(tap: u32, event: *mut c_void);
}

#[link(name = "CoreFoundation", kind = "framework")]
extern "C" {
    fn CFStringCreateWithCString(
        allocator: *const c_void,
        c_str: *const c_char,
        encoding: u32,
    ) -> CFStringRef;
    fn CFStringGetLength(string: CFStringRef) -> isize;
    fn CFStringGetMaximumSizeForEncoding(length: isize, encoding: u32) -> isize;
    fn CFStringGetCString(
        string: CFStringRef,
        buffer: *mut c_char,
        buffer_size: isize,
        encoding: u32,
    ) -> u8;
    fn CFGetTypeID(value: CFTypeRef) -> usize;
    fn CFStringGetTypeID() -> usize;
    fn CFRelease(value: CFTypeRef);
}

/// FourCC 常量：Carbon 用四字符码标识事件类与参数名。
const fn fourcc(code: &[u8; 4]) -> u32 {
    u32::from_be_bytes(*code)
}

const KEY_EVENT_CLASS: u32 = fourcc(b"keyb");
const EVENT_HOTKEY_PRESSED: u32 = 5;
const PARAM_DIRECT_OBJECT: u32 = fourcc(b"----");
const TYPE_EVENT_HOTKEY_ID: u32 = fourcc(b"hkid");

/// 全局只允许一个热键：Carbon 处理器回调不携带 Rust 闭包，用静态槽转交。
static PRESS_HANDLER: Mutex<Option<Arc<dyn Fn() + Send + Sync>>> = Mutex::new(None);

const HOTKEY_SIGNATURE: u32 = fourcc(b"Bead");
const HOTKEY_ID: u32 = 1;

/// Carbon 修饰键位（来自 Events.h；与 Win32 的 MOD_* 不是同一套数值）。
const MOD_COMMAND: u32 = 1 << 8;
const MOD_SHIFT: u32 = 1 << 9;
const MOD_OPTION: u32 = 1 << 11;
const MOD_CONTROL: u32 = 1 << 12;

const K_CF_STRING_ENCODING_UTF8: u32 = 0x0800_0100;
const K_CG_EVENT_FLAG_MASK_COMMAND: u64 = 1 << 20;
const K_CG_HID_EVENT_TAP: u32 = 0;
const K_CG_EVENT_SOURCE_STATE_HID_SYSTEM_STATE: i32 = 1;
/// 事件被其他应用占用时 `RegisterEventHotKey` 返回 `eventHotKeyExistsErr`。
const EVENT_HOTKEY_EXISTS_ERR: OSStatus = -9878;

/// 热键句柄：改键/退出时先反注册热键，再移除事件处理器。
pub struct HotkeyHandle {
    hotkey_ref: EventHotKeyRef,
    handler_ref: EventHandlerRef,
}

// 句柄里只有 Carbon 的不透明指针，内部只在主线程使用；AppState 需要把它放进 Mutex，
// 因此必须显式声明 Send（不会跨线程并发访问，stop 也在主线程调用）。
unsafe impl Send for HotkeyHandle {}

impl HotkeyHandle {
    pub fn stop(&mut self) {
        unsafe {
            if !self.hotkey_ref.is_null() {
                UnregisterEventHotKey(self.hotkey_ref);
                self.hotkey_ref = ptr::null_mut();
            }
            if !self.handler_ref.is_null() {
                RemoveEventHandler(self.handler_ref);
                self.handler_ref = ptr::null_mut();
            }
        }
        if let Ok(mut slot) = PRESS_HANDLER.lock() {
            *slot = None;
        }
    }
}

impl Drop for HotkeyHandle {
    fn drop(&mut self) {
        self.stop();
    }
}

/// 注册全局热键；`on_press` 在 Carbon 事件回调（主线程）里被调用。
pub fn start(
    hotkey: &bead_core::Hotkey,
    on_press: Arc<dyn Fn() + Send + Sync>,
) -> Result<HotkeyHandle, String> {
    let key_code =
        key_code(hotkey.key).ok_or_else(|| "macOS 暂不支持该按键作为划词热键".to_string())?;
    let modifiers = modifiers(hotkey);

    unsafe {
        let target = GetApplicationEventTarget();
        if target.is_null() {
            return Err("无法取得应用事件目标".into());
        }
        let spec = EventTypeSpec {
            event_class: KEY_EVENT_CLASS,
            event_kind: EVENT_HOTKEY_PRESSED,
        };
        let mut handler_ref: EventHandlerRef = ptr::null_mut();
        let status = InstallEventHandler(
            target,
            Some(on_hotkey_event),
            1,
            &spec,
            ptr::null_mut(),
            &mut handler_ref,
        );
        if status != 0 {
            return Err(format!("安装热键处理器失败（{status}）"));
        }

        let mut hotkey_ref: EventHotKeyRef = ptr::null_mut();
        let hotkey_id = EventHotKeyID {
            signature: HOTKEY_SIGNATURE,
            id: HOTKEY_ID,
        };
        let status =
            RegisterEventHotKey(key_code, modifiers, hotkey_id, target, 0, &mut hotkey_ref);
        if status != 0 {
            RemoveEventHandler(handler_ref);
            return Err(hotkey_failure_message(status));
        }

        if let Ok(mut slot) = PRESS_HANDLER.lock() {
            *slot = Some(on_press);
        }
        Ok(HotkeyHandle {
            hotkey_ref,
            handler_ref,
        })
    }
}

unsafe extern "C" fn on_hotkey_event(
    _call_ref: EventHandlerCallRef,
    event: EventRef,
    _user_data: *mut c_void,
) -> OSStatus {
    let mut hotkey_id = EventHotKeyID {
        signature: 0,
        id: 0,
    };
    let mut actual_type: u32 = 0;
    let mut actual_size: usize = 0;
    let status = GetEventParameter(
        event,
        PARAM_DIRECT_OBJECT,
        TYPE_EVENT_HOTKEY_ID,
        &mut actual_type,
        std::mem::size_of::<EventHotKeyID>(),
        &mut actual_size,
        &mut hotkey_id as *mut EventHotKeyID as *mut c_void,
    );
    if status == 0 && hotkey_id.signature == HOTKEY_SIGNATURE && hotkey_id.id == HOTKEY_ID {
        let handler = PRESS_HANDLER.lock().ok().and_then(|slot| slot.clone());
        if let Some(handler) = handler {
            handler();
        }
    }
    0
}

fn hotkey_failure_message(status: OSStatus) -> String {
    if status == EVENT_HOTKEY_EXISTS_ERR {
        "快捷键被其他程序占用，请改键".into()
    } else {
        format!("注册快捷键失败（错误 {status}）")
    }
}

fn modifiers(hotkey: &bead_core::Hotkey) -> u32 {
    let mut modifiers = 0;
    if hotkey.ctrl {
        modifiers |= MOD_CONTROL;
    }
    if hotkey.alt {
        modifiers |= MOD_OPTION;
    }
    if hotkey.shift {
        modifiers |= MOD_SHIFT;
    }
    // Mac 键盘没有 Win 键；设置里的 win 位映射到 Command，语义与「系统键」一致。
    if hotkey.win {
        modifiers |= MOD_COMMAND;
    }
    modifiers
}

/// 字母/数字/功能键 → macOS 虚拟键码（HIToolbox 的 `kVK_*`）。
fn key_code(key: bead_core::HotkeyKey) -> Option<u32> {
    use bead_core::HotkeyKey;
    Some(match key {
        HotkeyKey::Letter(letter) => match letter.to_ascii_uppercase() {
            'A' => 0,
            'S' => 1,
            'D' => 2,
            'F' => 3,
            'H' => 4,
            'G' => 5,
            'Z' => 6,
            'X' => 7,
            'C' => 8,
            'V' => 9,
            'B' => 11,
            'Q' => 12,
            'W' => 13,
            'E' => 14,
            'R' => 15,
            'Y' => 16,
            'T' => 17,
            'O' => 31,
            'U' => 32,
            'I' => 34,
            'P' => 35,
            'L' => 37,
            'J' => 38,
            'K' => 40,
            'N' => 45,
            'M' => 46,
            _ => return None,
        },
        HotkeyKey::Digit(digit) => match digit {
            0 => 29,
            1 => 18,
            2 => 19,
            3 => 20,
            4 => 21,
            5 => 23,
            6 => 22,
            7 => 26,
            8 => 28,
            9 => 25,
            _ => return None,
        },
        HotkeyKey::Function(index) => match index {
            1 => 122,
            2 => 120,
            3 => 99,
            4 => 118,
            5 => 96,
            6 => 97,
            7 => 98,
            8 => 100,
            9 => 101,
            10 => 109,
            11 => 103,
            12 => 111,
            _ => return None,
        },
    })
}

/// 当前进程是否已获得辅助功能权限。未授权时 AX 读取与模拟按键都会被系统拒绝。
pub fn is_trusted() -> bool {
    unsafe { AXIsProcessTrusted() != 0 }
}

/// 读当前焦点控件的选中文本；不写剪贴板。失败或未授权时返回 `None`。
pub fn selected_text() -> Option<String> {
    unsafe {
        let system = AXUIElementCreateSystemWide();
        if system.is_null() {
            return None;
        }

        // 先取系统级焦点控件，再读它的 AXSelectedText；个别应用只在元素级暴露选区。
        let focused = copy_attribute(system, "AXFocusedUIElement");
        let text = match focused {
            Some(focused) => copy_attribute(focused, "AXSelectedText").and_then(cfstring_to_string),
            None => copy_attribute(system, "AXSelectedText").and_then(cfstring_to_string),
        };

        if let Some(focused) = focused {
            CFRelease(focused);
        }
        CFRelease(system);
        text
    }
}

/// 模拟 Cmd+C 把当前选区复制进剪贴板。未授权时直接返回 false，不产生半个按键。
pub fn copy_selection_via_shortcut() -> bool {
    if !is_trusted() {
        return false;
    }
    unsafe {
        let source = CGEventSourceCreate(K_CG_EVENT_SOURCE_STATE_HID_SYSTEM_STATE);
        // kVK_ANSI_C = 0x08
        let down = CGEventCreateKeyboardEvent(source, 0x08, true);
        let up = CGEventCreateKeyboardEvent(source, 0x08, false);
        let posted = !down.is_null() && !up.is_null();
        if posted {
            CGEventSetFlags(down, K_CG_EVENT_FLAG_MASK_COMMAND);
            CGEventSetFlags(up, K_CG_EVENT_FLAG_MASK_COMMAND);
            CGEventPost(K_CG_HID_EVENT_TAP, down);
            CGEventPost(K_CG_HID_EVENT_TAP, up);
        }
        if !down.is_null() {
            CFRelease(down);
        }
        if !up.is_null() {
            CFRelease(up);
        }
        if !source.is_null() {
            CFRelease(source);
        }
        posted
    }
}

/// 读一个 AX 属性；调用方负责释放成功返回的值。
unsafe fn copy_attribute(element: AXUIElementRef, name: &str) -> Option<CFTypeRef> {
    let attribute = cfstring(name)?;
    let mut value: CFTypeRef = ptr::null();
    let status = AXUIElementCopyAttributeValue(element, attribute, &mut value);
    CFRelease(attribute);
    if status == 0 && !value.is_null() {
        Some(value)
    } else {
        None
    }
}

unsafe fn cfstring(text: &str) -> Option<CFStringRef> {
    let c_text = std::ffi::CString::new(text).ok()?;
    let string = CFStringCreateWithCString(ptr::null(), c_text.as_ptr(), K_CF_STRING_ENCODING_UTF8);
    if string.is_null() {
        None
    } else {
        Some(string)
    }
}

/// 只读 CF 对象的安全包装：`Option::and_then` 要求可安全调用的函数项。
fn cfstring_to_string(value: CFTypeRef) -> Option<String> {
    unsafe {
        if CFGetTypeID(value) != CFStringGetTypeID() {
            return None;
        }
        let string = value as CFStringRef;
        let length = CFStringGetLength(string);
        if length <= 0 {
            return None;
        }
        let capacity = CFStringGetMaximumSizeForEncoding(length, K_CF_STRING_ENCODING_UTF8) + 1;
        if capacity <= 1 {
            return None;
        }
        let mut buffer = vec![0u8; capacity as usize];
        if CFStringGetCString(
            string,
            buffer.as_mut_ptr() as *mut c_char,
            capacity,
            K_CF_STRING_ENCODING_UTF8,
        ) == 0
        {
            return None;
        }
        let end = buffer
            .iter()
            .position(|byte| *byte == 0)
            .unwrap_or(buffer.len());
        String::from_utf8(buffer[..end].to_vec()).ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bead_core::{Hotkey, HotkeyKey};

    fn hotkey(ctrl: bool, alt: bool, shift: bool, win: bool, key: HotkeyKey) -> Hotkey {
        Hotkey {
            ctrl,
            alt,
            shift,
            win,
            key,
        }
    }

    #[test]
    fn modifiers_map_win_to_command_and_keep_other_keys() {
        let all = hotkey(true, true, true, true, HotkeyKey::Letter('B'));
        assert_eq!(
            modifiers(&all),
            MOD_CONTROL | MOD_OPTION | MOD_SHIFT | MOD_COMMAND
        );
        let b = hotkey(true, true, true, false, HotkeyKey::Letter('B'));
        assert_eq!(modifiers(&b), MOD_CONTROL | MOD_OPTION | MOD_SHIFT);
    }

    #[test]
    fn letters_and_digits_use_mac_virtual_key_codes() {
        assert_eq!(key_code(HotkeyKey::Letter('B')), Some(11));
        assert_eq!(key_code(HotkeyKey::Letter('c')), Some(8));
        assert_eq!(key_code(HotkeyKey::Digit(1)), Some(18));
        assert_eq!(key_code(HotkeyKey::Function(1)), Some(122));
    }

    #[test]
    fn fourcc_matches_carbon_event_names() {
        assert_eq!(KEY_EVENT_CLASS, 0x6B65_7962); // 'keyb'
        assert_eq!(TYPE_EVENT_HOTKEY_ID, 0x686B_6964); // 'hkid'
        assert_eq!(PARAM_DIRECT_OBJECT, 0x2D2D_2D2D); // '----'
    }
}
