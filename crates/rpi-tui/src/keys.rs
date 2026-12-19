//! Keyboard input handling for terminal applications.
//!
//! Supports both legacy terminal sequences and Kitty keyboard protocol.
//! See: https://sw.kovidgoyal.net/kitty/keyboard-protocol/

use std::sync::atomic::{AtomicBool, Ordering};

/// Global Kitty protocol state.
static KITTY_PROTOCOL_ACTIVE: AtomicBool = AtomicBool::new(false);

/// Set the global Kitty keyboard protocol state.
pub fn set_kitty_protocol_active(active: bool) {
    KITTY_PROTOCOL_ACTIVE.store(active, Ordering::SeqCst);
}

/// Query whether Kitty keyboard protocol is currently active.
pub fn is_kitty_protocol_active() -> bool {
    KITTY_PROTOCOL_ACTIVE.load(Ordering::SeqCst)
}

/// Key identifier type.
pub type KeyId = String;

/// Modifier names.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Modifier {
    Ctrl,
    Shift,
    Alt,
    Super,
}

impl Modifier {
    pub fn as_str(&self) -> &'static str {
        match self {
            Modifier::Ctrl => "ctrl",
            Modifier::Shift => "shift",
            Modifier::Alt => "alt",
            Modifier::Super => "super",
        }
    }
}

/// A parsed key event.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Key {
    /// The base key (e.g., "a", "enter", "f1").
    pub key: String,
    /// Modifiers pressed.
    pub modifiers: Vec<Modifier>,
    /// Event type (press, release, repeat).
    pub event_type: KeyEventType,
}

impl Key {
    /// Create a new key with no modifiers.
    pub fn new(key: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            modifiers: Vec::new(),
            event_type: KeyEventType::Press,
        }
    }

    /// Add a modifier.
    pub fn with_modifier(mut self, modifier: Modifier) -> Self {
        self.modifiers.push(modifier);
        self
    }

    /// Set the event type.
    pub fn with_event_type(mut self, event_type: KeyEventType) -> Self {
        self.event_type = event_type;
        self
    }

    /// Convert to key identifier string.
    pub fn to_key_id(&self) -> KeyId {
        let mut parts: Vec<&str> = self.modifiers.iter().map(|m| m.as_str()).collect();
        parts.sort(); // Sort for consistency
        parts.push(&self.key);
        parts.join("+")
    }

    /// Check if this key matches a key identifier.
    pub fn matches(&self, key_id: &str) -> bool {
        self.to_key_id() == key_id
    }
}

/// Key event type.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum KeyEventType {
    Press,
    Release,
    Repeat,
}

/// Helper struct for creating typed key identifiers.
pub struct KeyHelper;

impl KeyHelper {
    // Special keys
    pub const ESCAPE: &'static str = "escape";
    pub const ESC: &'static str = "esc";
    pub const ENTER: &'static str = "enter";
    pub const RETURN: &'static str = "return";
    pub const TAB: &'static str = "tab";
    pub const SPACE: &'static str = "space";
    pub const BACKSPACE: &'static str = "backspace";
    pub const DELETE: &'static str = "delete";
    pub const INSERT: &'static str = "insert";
    pub const CLEAR: &'static str = "clear";
    pub const HOME: &'static str = "home";
    pub const END: &'static str = "end";
    pub const PAGE_UP: &'static str = "pageUp";
    pub const PAGE_DOWN: &'static str = "pageDown";
    pub const UP: &'static str = "up";
    pub const DOWN: &'static str = "down";
    pub const LEFT: &'static str = "left";
    pub const RIGHT: &'static str = "right";

    // Function keys
    pub const F1: &'static str = "f1";
    pub const F2: &'static str = "f2";
    pub const F3: &'static str = "f3";
    pub const F4: &'static str = "f4";
    pub const F5: &'static str = "f5";
    pub const F6: &'static str = "f6";
    pub const F7: &'static str = "f7";
    pub const F8: &'static str = "f8";
    pub const F9: &'static str = "f9";
    pub const F10: &'static str = "f10";
    pub const F11: &'static str = "f11";
    pub const F12: &'static str = "f12";

    // Symbol keys
    pub const BACKTICK: &'static str = "`";
    pub const HYPHEN: &'static str = "-";
    pub const EQUALS: &'static str = "=";
    pub const LEFT_BRACKET: &'static str = "[";
    pub const RIGHT_BRACKET: &'static str = "]";
    pub const BACKSLASH: &'static str = "\\";
    pub const SEMICOLON: &'static str = ";";
    pub const QUOTE: &'static str = "'";
    pub const COMMA: &'static str = ",";
    pub const PERIOD: &'static str = ".";
    pub const SLASH: &'static str = "/";

    // Single modifier helpers
    pub fn ctrl(key: &str) -> String {
        format!("ctrl+{}", key)
    }

    pub fn shift(key: &str) -> String {
        format!("shift+{}", key)
    }

    pub fn alt(key: &str) -> String {
        format!("alt+{}", key)
    }

    pub fn super_key(key: &str) -> String {
        format!("super+{}", key)
    }

    // Combined modifier helpers
    pub fn ctrl_shift(key: &str) -> String {
        format!("ctrl+shift+{}", key)
    }

    pub fn ctrl_alt(key: &str) -> String {
        format!("ctrl+alt+{}", key)
    }

    pub fn alt_shift(key: &str) -> String {
        format!("alt+shift+{}", key)
    }
}

/// Symbol keys set.
const SYMBOL_KEYS: &[&str] = &[
    "`", "-", "=", "[", "]", "\\", ";", "'", ",", ".", "/", "!", "@", "#", "$", "%", "^", "&", "*",
    "(", ")", "_", "+", "|", "~", "{", "}", ":", "<", ">", "?",
];

/// Check if a key is a symbol key.
pub fn is_symbol_key(key: &str) -> bool {
    SYMBOL_KEYS.contains(&key)
}

/// Parse a key event from terminal input data.
/// Returns the parsed key if the data represents a key event.
pub fn parse_key(data: &str) -> Option<Key> {
    if data.is_empty() {
        return None;
    }

    // Single character (including control characters)
    if data.len() == 1 {
        let c = data.chars().next()?;
        return parse_single_char(c);
    }

    // Check for escape sequences
    if data.starts_with('\x1b') {
        return parse_escape_sequence(data);
    }

    None
}

/// Parse a single character key.
fn parse_single_char(c: char) -> Option<Key> {
    let code = c as u32;

    // Control characters
    match code {
        0x00 => return Some(Key::new("ctrl+space")),
        0x01..=0x07 => {
            // Ctrl+A to Ctrl+G
            let letter = (b'a' + (code - 1) as u8) as char;
            return Some(Key::new(KeyHelper::ctrl(&letter.to_string())));
        }
        0x08 => return Some(Key::new(KeyHelper::BACKSPACE)), // Ctrl+H = Backspace
        0x09 => return Some(Key::new(KeyHelper::TAB)),       // Ctrl+I = Tab
        0x0a | 0x0d => return Some(Key::new(KeyHelper::ENTER)), // Ctrl+J/M = Enter
        0x0b..=0x1a => {
            // Ctrl+K to Ctrl+Z
            let letter = (b'k' + (code - 0x0b) as u8) as char;
            return Some(Key::new(KeyHelper::ctrl(&letter.to_string())));
        }
        0x1b => return Some(Key::new(KeyHelper::ESCAPE)),
        0x7f => return Some(Key::new(KeyHelper::BACKSPACE)), // DEL
        _ => {}
    }

    // Regular printable character
    if c >= ' ' && c != '\x7f' {
        let key_str = c.to_string();
        if key_str.chars().all(|c| c.is_uppercase()) {
            Some(Key::new(key_str.to_lowercase()).with_modifier(Modifier::Shift))
        } else {
            Some(Key::new(key_str))
        }
    } else {
        None
    }
}

/// Parse an escape sequence.
fn parse_escape_sequence(data: &str) -> Option<Key> {
    let bytes = data.as_bytes();

    // CSI sequence: ESC [
    if bytes.len() >= 3 && bytes[1] == b'[' {
        return parse_csi_sequence(data);
    }

    // SS3 sequence: ESC O
    if bytes.len() >= 3 && bytes[1] == b'O' {
        return parse_ss3_sequence(data);
    }

    // Alt + key (ESC followed by single char)
    if bytes.len() == 2 {
        let c = bytes[1] as char;
        let mut key = parse_single_char(c)?;
        key.modifiers.push(Modifier::Alt);
        return Some(key);
    }

    None
}

/// Decode an xterm/kitty modifier parameter (`1 + bitmask`: 1 shift, 2 alt,
/// 4 ctrl, 8 super) into [`Modifier`]s.
fn decode_modifier_param(value: u32) -> Vec<Modifier> {
    let mask = value.saturating_sub(1);
    let mut modifiers = Vec::new();
    if mask & 1 != 0 {
        modifiers.push(Modifier::Shift);
    }
    if mask & 2 != 0 {
        modifiers.push(Modifier::Alt);
    }
    if mask & 4 != 0 {
        modifiers.push(Modifier::Ctrl);
    }
    if mask & 8 != 0 {
        modifiers.push(Modifier::Super);
    }
    modifiers
}

/// Parse a CSI sequence (arrows with modifiers, Home/End variants, tilde keys,
/// Kitty CSI-u printable keys).
fn parse_csi_sequence(data: &str) -> Option<Key> {
    let bytes = data.as_bytes();
    if bytes.len() < 3 {
        return None;
    }

    // Find the final byte (0x40-0x7E) after the parameters.
    let final_idx = bytes.iter().rposition(|&b| (0x40..=0x7E).contains(&b))?;
    if final_idx < 2 {
        return None;
    }
    let final_byte = bytes[final_idx];

    // Parse semicolon-separated parameters; each may carry colon subparams
    // (Kitty `code;mod:kindu`), so keep the first component of each.
    let params_str = &data[2..final_idx];
    let params: Vec<u32> = params_str
        .split(';')
        .map(|part| part.split(':').next().unwrap_or("").parse().unwrap_or(0))
        .collect();
    let raw_parts: Vec<&str> = params_str.split(';').collect();

    // Modifier is the second parameter in legacy xterm form and for arrows /
    // Home / End / tilde keys. Kitty CSI-u also carries the event kind as a
    // colon subparam.
    let modifier_param = if final_byte == b'u' || final_byte == b'~' {
        params.get(1).copied()
    } else {
        params.get(1).copied()
    };
    let modifiers = modifier_param
        .filter(|value| *value > 1)
        .map(decode_modifier_param)
        .unwrap_or_default();

    let mut event_type = KeyEventType::Press;
    if final_byte == b'u' {
        if let Some(second) = raw_parts.get(1) {
            let mut sub = second.split(':');
            let _mod = sub.next();
            if let Some(kind) = sub.next().and_then(|value| value.parse::<u32>().ok()) {
                event_type = match kind {
                    2 => KeyEventType::Repeat,
                    3 => KeyEventType::Release,
                    _ => KeyEventType::Press,
                };
            }
        }
    }

    let key = match final_byte {
        b'~' => parse_csi_tilde_key(&params)?,
        b'A' => Key::new(KeyHelper::UP),
        b'B' => Key::new(KeyHelper::DOWN),
        b'C' => Key::new(KeyHelper::RIGHT),
        b'D' => Key::new(KeyHelper::LEFT),
        b'E' => Key::new("begin"),
        b'F' => Key::new(KeyHelper::END),
        b'H' => Key::new(KeyHelper::HOME),
        b'P' => Key::new(KeyHelper::F1),
        b'Q' => Key::new(KeyHelper::F2),
        b'R' => Key::new(KeyHelper::F3),
        b'S' => Key::new(KeyHelper::F4),
        b'Z' => Key::new(KeyHelper::TAB).with_modifier(Modifier::Shift),
        b'u' => decode_kitty_printable(&params)?,
        _ => return None,
    };

    Some(key).map(|mut k| {
        // Shift already implied by uppercase / BackTab must not be duplicated.
        for modifier in modifiers {
            if !k.modifiers.contains(&modifier) {
                k.modifiers.push(modifier);
            }
        }
        k.event_type = event_type;
        k
    })
}

/// Parse CSI tilde key (~ sequences). Terminal variants differ across emulators
/// (Termux, VT220, xterm): both 1~/7~ mean Home and 4~/8~ mean End.
fn parse_csi_tilde_key(params: &[u32]) -> Option<Key> {
    let code = params.first().copied().unwrap_or(0);
    match code {
        1 | 7 => Some(Key::new(KeyHelper::HOME)),
        2 => Some(Key::new(KeyHelper::INSERT)),
        3 => Some(Key::new(KeyHelper::DELETE)),
        4 | 8 => Some(Key::new(KeyHelper::END)),
        5 => Some(Key::new(KeyHelper::PAGE_UP)),
        6 => Some(Key::new(KeyHelper::PAGE_DOWN)),
        11 => Some(Key::new(KeyHelper::F1)),
        12 => Some(Key::new(KeyHelper::F2)),
        13 => Some(Key::new(KeyHelper::F3)),
        14 => Some(Key::new(KeyHelper::F4)),
        15 => Some(Key::new(KeyHelper::F5)),
        17 => Some(Key::new(KeyHelper::F6)),
        18 => Some(Key::new(KeyHelper::F7)),
        19 => Some(Key::new(KeyHelper::F8)),
        20 => Some(Key::new(KeyHelper::F9)),
        21 => Some(Key::new(KeyHelper::F10)),
        23 => Some(Key::new(KeyHelper::F11)),
        24 => Some(Key::new(KeyHelper::F12)),
        _ => None,
    }
}

/// Parse SS3 sequence (ESC O sequences).
fn parse_ss3_sequence(data: &str) -> Option<Key> {
    let final_char = data.chars().nth(2)?;
    match final_char {
        'A' => Some(Key::new(KeyHelper::UP)),
        'B' => Some(Key::new(KeyHelper::DOWN)),
        'C' => Some(Key::new(KeyHelper::RIGHT)),
        'D' => Some(Key::new(KeyHelper::LEFT)),
        'E' => Some(Key::new("begin")),
        'F' => Some(Key::new(KeyHelper::END)),
        'H' => Some(Key::new(KeyHelper::HOME)),
        'P' => Some(Key::new(KeyHelper::F1)),
        'Q' => Some(Key::new(KeyHelper::F2)),
        'R' => Some(Key::new(KeyHelper::F3)),
        'S' => Some(Key::new(KeyHelper::F4)),
        _ => None,
    }
}

/// Decode Kitty printable character (CSI-u).
fn decode_kitty_printable(params: &[u32]) -> Option<Key> {
    let code = params.first().copied().unwrap_or(0);

    // Printable ASCII
    if (32..127).contains(&code) {
        let c = code as u8 as char;
        return Some(Key::new(c.to_string()));
    }

    // Decode special characters
    match code {
        57399 => Some(Key::new(KeyHelper::INSERT)),
        57414 => Some(Key::new(KeyHelper::DELETE)),
        57415 => Some(Key::new(KeyHelper::PAGE_UP)),
        57416 => Some(Key::new(KeyHelper::PAGE_DOWN)),
        57399..=57428 => {
            let offset = code - 57399;
            let fn_key = match offset {
                0 => "f1",
                1 => "f2",
                2 => "f3",
                3 => "f4",
                4 => "f5",
                5 => "f6",
                6 => "f7",
                7 => "f8",
                8 => "f9",
                9 => "f10",
                10 => "f11",
                11 => "f12",
                _ => return None,
            };
            Some(Key::new(fn_key))
        }
        _ => None,
    }
}

/// Check if input data matches a key identifier.
pub fn matches_key(data: &str, key_id: &str) -> bool {
    parse_key(data).map(|k| k.matches(key_id)).unwrap_or(false)
}

/// Check if this is a key release event.
pub fn is_key_release(data: &str) -> bool {
    parse_key(data)
        .map(|k| k.event_type == KeyEventType::Release)
        .unwrap_or(false)
}

/// Check if this is a key repeat event.
pub fn is_key_repeat(data: &str) -> bool {
    parse_key(data)
        .map(|k| k.event_type == KeyEventType::Repeat)
        .unwrap_or(false)
}

/// Decode Kitty printable character from raw input.
/// Returns the printable character if this is a Kitty CSI-u sequence.
pub fn decode_kitty_printable_from_str(data: &str) -> Option<String> {
    let bytes = data.as_bytes();

    // Must be a CSI sequence ending with 'u'
    if data.starts_with("\x1b[") && bytes.last()? == &b'u' {
        // Parse parameters
        let params_str = &data[2..data.len() - 1];
        let params: Vec<u32> = params_str
            .split(';')
            .filter_map(|s| s.parse().ok())
            .collect();

        let code = params.first().copied().unwrap_or(0);

        // Printable ASCII
        if (32..127).contains(&code) {
            let c = code as u8 as char;
            return Some(c.to_string());
        }
    }

    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_single_char() {
        let key = parse_key("a").unwrap();
        assert_eq!(key.key, "a");
        assert_eq!(key.to_key_id(), "a");
    }

    #[test]
    fn test_ctrl_char() {
        let key = parse_key("\x01").unwrap(); // Ctrl+A
        assert_eq!(key.to_key_id(), "ctrl+a");
    }

    #[test]
    fn test_escape() {
        let key = parse_key("\x1b").unwrap();
        assert_eq!(key.key, KeyHelper::ESCAPE);
    }

    #[test]
    fn test_arrow_keys() {
        let key = parse_key("\x1b[A").unwrap();
        assert_eq!(key.key, KeyHelper::UP);

        let key = parse_key("\x1b[B").unwrap();
        assert_eq!(key.key, KeyHelper::DOWN);
    }

    #[test]
    fn test_key_helper() {
        assert_eq!(KeyHelper::ctrl("c"), "ctrl+c");
        assert_eq!(KeyHelper::ctrl_shift("p"), "ctrl+shift+p");
    }

    #[test]
    fn test_matches_key() {
        assert!(matches_key("a", "a"));
        assert!(matches_key("\x01", "ctrl+a"));
        assert!(matches_key("\x1b[A", "up"));
    }

    #[test]
    fn raw_termux_arrow_home_end_and_page_sequences_map() {
        for (bytes, expected) in [
            ("\x1b[A", "up"),
            ("\x1b[B", "down"),
            ("\x1b[C", "right"),
            ("\x1b[D", "left"),
            ("\x1bOA", "up"),
            ("\x1bOB", "down"),
            ("\x1bOC", "right"),
            ("\x1bOD", "left"),
            ("\x1b[H", "home"),
            ("\x1b[1~", "home"),
            ("\x1b[7~", "home"),
            ("\x1bOH", "home"),
            ("\x1b[F", "end"),
            ("\x1b[4~", "end"),
            ("\x1b[8~", "end"),
            ("\x1bOF", "end"),
            ("\x1b[5~", "pageUp"),
            ("\x1b[6~", "pageDown"),
        ] {
            let key = parse_key(bytes).unwrap_or_else(|| panic!("unparsed {bytes:?}"));
            assert_eq!(key.to_key_id(), expected, "{bytes:?}");
        }
    }

    #[test]
    fn modified_arrows_and_end_decode_xterm_modifier_encoding() {
        assert_eq!(parse_key("\x1b[1;5A").unwrap().to_key_id(), "up+ctrl");
        assert_eq!(parse_key("\x1b[1;2A").unwrap().to_key_id(), "up+shift");
        assert_eq!(parse_key("\x1b[1;3B").unwrap().to_key_id(), "alt+down");
        assert_eq!(
            parse_key("\x1b[1;4C").unwrap().to_key_id(),
            "alt+shift+right"
        );
        assert_eq!(parse_key("\x1b[1;5D").unwrap().to_key_id(), "left+ctrl");
        assert_eq!(parse_key("\x1b[1;5F").unwrap().to_key_id(), "end+ctrl");
        assert_eq!(parse_key("\x1b[1;5H").unwrap().to_key_id(), "home+ctrl");
        assert_eq!(
            parse_key("\x1b[4;5~").unwrap().to_key_id(),
            "end+ctrl"
        );
        assert_eq!(
            parse_key("\x1b[5;5~").unwrap().to_key_id(),
            "pageUp+ctrl"
        );
        assert_eq!(
            parse_key("\x1b[6;5~").unwrap().to_key_id(),
            "pageDown+ctrl"
        );
    }

    #[test]
    fn kitty_csi_u_release_event_is_recognized() {
        let key = parse_key("\x1b[97;1:3u").unwrap();
        assert_eq!(key.key, "a");
        assert_eq!(key.event_type, KeyEventType::Release);
        assert!(is_key_release("\x1b[97;1:3u"));
        let ctrl = parse_key("\x1b[99;5u").unwrap();
        assert_eq!(ctrl.to_key_id(), "ctrl+c");
    }
}
