// Copyright (c) KhulnaSoft, Ltd. All rights reserved.

//! Global settings for prompt behavior.
//!
//! ```
//! use std::collections::HashMap;
//!
//! use termask::settings::{is_action_key, update_settings, Action, TermaskSettings};
//!
//! let mut aliases = HashMap::new();
//! aliases.insert("g".to_string(), Action::Up);
//! update_settings(TermaskSettings {
//!     aliases: Some(aliases),
//!     ..TermaskSettings::default()
//! });
//!
//! assert!(is_action_key(["g"], Action::Up));
//! ```

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, OnceLock, RwLock};

use chrono::{DateTime, Utc};

/// Actions that can be bound to keys.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Action {
    Up,
    Down,
    Left,
    Right,
    Space,
    Enter,
    Cancel,
}

impl Action {
    /// All actions, in declaration order.
    pub const ALL: [Action; 7] = [
        Action::Up,
        Action::Down,
        Action::Left,
        Action::Right,
        Action::Space,
        Action::Enter,
        Action::Cancel,
    ];

    /// The key name this action is emitted under (`'up'`, `'space'`, ...).
    pub fn name(self) -> &'static str {
        match self {
            Action::Up => "up",
            Action::Down => "down",
            Action::Left => "left",
            Action::Right => "right",
            Action::Space => "space",
            Action::Enter => "enter",
            Action::Cancel => "cancel",
        }
    }

    /// Parse an action from a key name. Only exact action names match.
    pub fn from_key_name(name: &str) -> Option<Action> {
        Some(match name {
            "up" => Action::Up,
            "down" => Action::Down,
            "left" => Action::Left,
            "right" => Action::Right,
            "space" => Action::Space,
            "enter" => Action::Enter,
            "cancel" => Action::Cancel,
            _ => return None,
        })
    }
}

/// `(days, month) => message` for an invalid day.
pub type InvalidDayFn = Arc<dyn Fn(i32, &str) -> String + Send + Sync>;
/// `(bound) => message` for min/max date violations (`afterMin`/`beforeMax`).
pub type DateBoundFn = Arc<dyn Fn(&DateTime<Utc>) -> String + Send + Sync>;

/// Localization for the date prompt's messages.
#[derive(Clone)]
pub struct DateMessages {
    pub required: String,
    pub invalid_month: String,
    pub invalid_day: InvalidDayFn,
    pub after_min: DateBoundFn,
    pub before_max: DateBoundFn,
}

impl Default for DateMessages {
    fn default() -> Self {
        DateMessages {
            required: "Please enter a valid date".to_string(),
            invalid_month: "There are only 12 months in a year".to_string(),
            invalid_day: Arc::new(|days, month| format!("There are only {days} days in {month}")),
            after_min: Arc::new(|min| {
                format!("Date must be on or after {}", min.format("%Y-%m-%d"))
            }),
            before_max: Arc::new(|max| {
                format!("Date must be on or before {}", max.format("%Y-%m-%d"))
            }),
        }
    }
}

#[derive(Clone)]
pub struct DateSettings {
    pub month_names: Vec<String>,
    pub messages: DateMessages,
}

impl Default for DateSettings {
    fn default() -> Self {
        DateSettings {
            month_names: [
                "January",
                "February",
                "March",
                "April",
                "May",
                "June",
                "July",
                "August",
                "September",
                "October",
                "November",
                "December",
            ]
            .iter()
            .map(|s| s.to_string())
            .collect(),
            messages: DateMessages::default(),
        }
    }
}

/// Internal global settings.
pub struct InternalSettings {
    pub actions: HashSet<Action>,
    pub aliases: HashMap<String, Action>,
    pub messages: Messages,
    pub with_guide: bool,
    /// `None` = unset (falls through to the `ACCESSIBLE` env var).
    pub accessible: Option<bool>,
    pub date: DateSettings,
}

#[derive(Clone)]
pub struct Messages {
    pub cancel: String,
    pub error: String,
}

impl Default for Messages {
    fn default() -> Self {
        Messages {
            cancel: "Canceled".to_string(),
            error: "Something went wrong".to_string(),
        }
    }
}

impl Default for InternalSettings {
    fn default() -> Self {
        let mut aliases = HashMap::new();
        // vim support
        aliases.insert("k".to_string(), Action::Up);
        aliases.insert("j".to_string(), Action::Down);
        aliases.insert("h".to_string(), Action::Left);
        aliases.insert("l".to_string(), Action::Right);
        aliases.insert("\x03".to_string(), Action::Cancel);
        // opinionated defaults!
        aliases.insert("escape".to_string(), Action::Cancel);

        InternalSettings {
            actions: Action::ALL.iter().copied().collect(),
            aliases,
            messages: Messages::default(),
            with_guide: true,
            accessible: None,
            date: DateSettings::default(),
        }
    }
}

fn global() -> &'static RwLock<InternalSettings> {
    static SETTINGS: OnceLock<RwLock<InternalSettings>> = OnceLock::new();
    SETTINGS.get_or_init(|| RwLock::new(InternalSettings::default()))
}

/// Read-locked access to the global settings.
pub fn settings() -> std::sync::RwLockReadGuard<'static, InternalSettings> {
    global().read().unwrap()
}

/// Write-locked access to the global settings (prefer [`update_settings`]).
pub fn settings_mut() -> std::sync::RwLockWriteGuard<'static, InternalSettings> {
    global().write().unwrap()
}

/// User-facing settings update. Every field is optional; `None` leaves
/// the current value unchanged.
#[derive(Default)]
pub struct TermaskSettings {
    /// Additional aliases; existing aliases are never overwritten.
    pub aliases: Option<HashMap<String, Action>>,
    pub messages: Option<MessagesUpdate>,
    pub with_guide: Option<bool>,
    pub accessible: Option<bool>,
    pub date: Option<DateSettingsUpdate>,
}

#[derive(Default)]
pub struct MessagesUpdate {
    pub cancel: Option<String>,
    pub error: Option<String>,
}

#[derive(Default)]
pub struct DateSettingsUpdate {
    pub month_names: Option<Vec<String>>,
    pub messages: Option<DateMessagesUpdate>,
}

#[derive(Default)]
pub struct DateMessagesUpdate {
    pub required: Option<String>,
    pub invalid_month: Option<String>,
    pub invalid_day: Option<InvalidDayFn>,
    pub after_min: Option<DateBoundFn>,
    pub before_max: Option<DateBoundFn>,
}

/// Apply settings updates.
pub fn update_settings(updates: TermaskSettings) {
    let mut s = settings_mut();

    if let Some(aliases) = updates.aliases {
        for (alias, action) in aliases {
            // Skip unknown actions and actions not in settings.actions;
            // never overwrite existing aliases.
            if !s.actions.contains(&action) {
                continue;
            }
            s.aliases.entry(alias).or_insert(action);
        }
    }

    if let Some(messages) = updates.messages {
        if let Some(cancel) = messages.cancel {
            s.messages.cancel = cancel;
        }
        if let Some(error) = messages.error {
            s.messages.error = error;
        }
    }

    if let Some(with_guide) = updates.with_guide {
        s.with_guide = with_guide;
    }

    if let Some(accessible) = updates.accessible {
        s.accessible = Some(accessible);
    }

    if let Some(date) = updates.date {
        if let Some(month_names) = date.month_names {
            s.date.month_names = month_names;
        }
        if let Some(messages) = date.messages {
            if let Some(required) = messages.required {
                s.date.messages.required = required;
            }
            if let Some(invalid_month) = messages.invalid_month {
                s.date.messages.invalid_month = invalid_month;
            }
            if let Some(invalid_day) = messages.invalid_day {
                s.date.messages.invalid_day = invalid_day;
            }
            if let Some(after_min) = messages.after_min {
                s.date.messages.after_min = after_min;
            }
            if let Some(before_max) = messages.before_max {
                s.date.messages.before_max = before_max;
            }
        }
    }
}

/// Resolve whether accessible output is enabled.
///
/// Order: per-call option > global setting > `ACCESSIBLE` env var
/// (any non-empty value except `0` and `false`).
pub fn is_accessible(accessible: Option<bool>) -> bool {
    if let Some(value) = accessible {
        return value;
    }
    if let Some(value) = settings().accessible {
        return value;
    }
    match std::env::var("ACCESSIBLE") {
        Ok(value) => !value.is_empty() && value != "0" && value != "false",
        Err(_) => false,
    }
}

/// Check whether any of `keys` aliases to `action`.
pub fn is_action_key<I, S>(keys: I, action: Action) -> bool
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    let s = settings();
    keys.into_iter().any(|key| {
        let key = key.as_ref();
        !key.is_empty() && s.aliases.get(key) == Some(&action)
    })
}

/// Single-string convenience form of [`is_action_key`].
pub fn is_action_key_str(key: &str, action: Action) -> bool {
    is_action_key([key], action)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_aliases() {
        let s = settings();
        assert_eq!(s.aliases.get("k"), Some(&Action::Up));
        assert_eq!(s.aliases.get("\x03"), Some(&Action::Cancel));
        assert_eq!(s.aliases.get("escape"), Some(&Action::Cancel));
    }

    #[test]
    fn action_from_key_name() {
        assert_eq!(Action::from_key_name("up"), Some(Action::Up));
        assert_eq!(Action::from_key_name("space"), Some(Action::Space));
        assert_eq!(Action::from_key_name("return"), None);
        assert_eq!(Action::from_key_name("enter"), Some(Action::Enter));
    }
}
