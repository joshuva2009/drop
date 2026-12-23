use drop_shared::{FocusSettings, ReminderItem};
use serde::Serialize;
use std::time::{SystemTime, UNIX_EPOCH};
use windows::Win32::Foundation::HWND;
use windows::Win32::System::SystemInformation::{GetLocalTime, GetTickCount64};
use windows::Win32::UI::WindowsAndMessaging::{KillTimer, SetTimer};

pub const REMINDER_DUE_TIMER_ID: usize = 3011;
pub const POMODORO_TIMER_ID: usize = 3012;
pub const STOPWATCH_TIMER_ID: usize = 3013;
pub const HYDRATION_TIMER_ID: usize = 3014;

#[derive(Debug, Clone, Serialize)]
pub struct FocusSnapshot {
    pub pomodoro_running: bool,
    pub pomodoro_phase: String,
    pub remaining_sec: u32,
    pub focus_min: u32,
    pub break_min: u32,
    pub stopwatch_running: bool,
    pub stopwatch_ms: u64,
    pub laps: Vec<u64>,
    pub hydration_interval_min: u32,
    pub pending_reminders: usize,
    pub active_reminder_alert: Option<ReminderItem>,
}

pub struct FocusHub {
    controller_hwnd: HWND,
    reminders: Vec<ReminderItem>,
    next_reminder_id: u64,
    active_alert: Option<ReminderItem>,

    settings: FocusSettings,
    pomodoro_running: bool,
    pomodoro_phase: String, // "focus" | "break"
    remaining_sec: u32,

    stopwatch_running: bool,
    sw_accum_ms: u64,
    sw_start_tick: u64,
    laps: Vec<u64>,
}

impl FocusHub {
    pub fn new(reminders: Vec<ReminderItem>, settings: FocusSettings) -> Self {
        let max_id = reminders.iter().map(|r| r.id).max().unwrap_or(0);
        let focus_sec = settings.focus_min.max(1) * 60;
        Self {
            controller_hwnd: HWND::default(),
            reminders,
            next_reminder_id: max_id.saturating_add(1),
            active_alert: None,
            settings,
            pomodoro_running: false,
            pomodoro_phase: "focus".to_string(),
            remaining_sec: focus_sec,
            stopwatch_running: false,
            sw_accum_ms: 0,
            sw_start_tick: 0,
            laps: Vec::new(),
        }
    }

    pub fn initialize(&mut self, controller_hwnd: HWND) {
        self.controller_hwnd = controller_hwnd;
        self.arm_reminder_timer();
        self.arm_hydration_timer();
    }

    pub fn shutdown(&mut self) {
        if !self.controller_hwnd.0.is_null() {
            unsafe {
                let _ = KillTimer(self.controller_hwnd, REMINDER_DUE_TIMER_ID);
                let _ = KillTimer(self.controller_hwnd, POMODORO_TIMER_ID);
                let _ = KillTimer(self.controller_hwnd, STOPWATCH_TIMER_ID);
                let _ = KillTimer(self.controller_hwnd, HYDRATION_TIMER_ID);
            }
        }
        self.controller_hwnd = HWND::default();
    }

    pub fn reminders(&self) -> &[ReminderItem] {
        &self.reminders
    }

    pub fn settings(&self) -> &FocusSettings {
        &self.settings
    }

    pub fn set_state(&mut self, reminders: Vec<ReminderItem>, settings: FocusSettings) {
        self.reminders = reminders;
        self.next_reminder_id = self
            .reminders
            .iter()
            .map(|r| r.id)
            .max()
            .unwrap_or(0)
            .saturating_add(1);
        self.settings = settings;
        if !self.pomodoro_running {
            self.remaining_sec = self.settings.focus_min.max(1) * 60;
        }
        self.arm_reminder_timer();
        self.arm_hydration_timer();
    }

    pub fn snapshot(&self) -> FocusSnapshot {
        let pending = self.reminders.iter().filter(|r| !r.done).count();
        FocusSnapshot {
            pomodoro_running: self.pomodoro_running,
            pomodoro_phase: self.pomodoro_phase.clone(),
            remaining_sec: self.remaining_sec,
            focus_min: self.settings.focus_min,
            break_min: self.settings.break_min,
            stopwatch_running: self.stopwatch_running,
            stopwatch_ms: self.stopwatch_ms(),
            laps: self.laps.clone(),
            hydration_interval_min: self.settings.hydration_interval_min,
            pending_reminders: pending,
            active_reminder_alert: self.active_alert.clone(),
        }
    }

    pub fn stopwatch_ms(&self) -> u64 {
        if self.stopwatch_running {
            let now = unsafe { GetTickCount64() };
            self.sw_accum_ms.saturating_add(now.saturating_sub(self.sw_start_tick))
        } else {
            self.sw_accum_ms
        }
    }

    pub fn add_reminder(
        &mut self,
        title: &str,
        due_epoch_ms: Option<u64>,
        in_seconds: Option<u64>,
        repeat: &str,
    ) -> ReminderItem {
        let now_ms = now_epoch_ms();
        let due = due_epoch_ms.unwrap_or_else(|| {
            now_ms.saturating_add(in_seconds.unwrap_or(300).saturating_mul(1000))
        });
        let id = self.next_reminder_id;
        self.next_reminder_id = self.next_reminder_id.saturating_add(1);
        let item = ReminderItem {
            id,
            title: title.to_string(),
            due_epoch_ms: due,
            repeat: match repeat {
                "daily" | "weekdays" | "weekly" => repeat.to_string(),
                _ => "none".to_string(),
            },
            done: false,
            snoozed_until_ms: 0,
        };
        self.reminders.push(item.clone());
        self.arm_reminder_timer();
        item
    }

    pub fn complete_reminder(&mut self, id: u64) -> bool {
        let Some(r) = self.reminders.iter_mut().find(|r| r.id == id) else {
            return false;
        };
        r.snoozed_until_ms = 0;
        let next_step_days = match r.repeat.as_str() {
            "daily" => Some(1u64),
            "weekly" => Some(7u64),
            "weekdays" => {
                let lt = unsafe { GetLocalTime() };
                // Friday (5) -> +3 days to Monday; Saturday (6) -> +2; else +1
                Some(match lt.wDayOfWeek {
                    5 => 3,
                    6 => 2,
                    _ => 1,
                })
            }
            _ => None,
        };

        if let Some(days) = next_step_days {
            r.due_epoch_ms = r.due_epoch_ms.saturating_add(days * 86_400_000);
            r.done = false;
        } else {
            r.done = true;
        }

        if self.active_alert.as_ref().map(|a| a.id) == Some(id) {
            self.active_alert = None;
        }
        self.arm_reminder_timer();
        true
    }

    pub fn snooze_reminder(&mut self, id: u64, minutes: u64) -> bool {
        let Some(r) = self.reminders.iter_mut().find(|r| r.id == id) else {
            return false;
        };
        let now_ms = now_epoch_ms();
        r.done = false;
        r.snoozed_until_ms = now_ms.saturating_add(minutes.max(1) * 60_000);
        if self.active_alert.as_ref().map(|a| a.id) == Some(id) {
            self.active_alert = None;
        }
        self.arm_reminder_timer();
        true
    }

    pub fn delete_reminder(&mut self, id: u64) -> bool {
        let before = self.reminders.len();
        self.reminders.retain(|r| r.id != id);
        if self.active_alert.as_ref().map(|a| a.id) == Some(id) {
            self.active_alert = None;
        }
        self.arm_reminder_timer();
        self.reminders.len() != before
    }

    pub fn on_reminder_timer(&mut self) -> Option<ReminderItem> {
        let now_ms = now_epoch_ms();
        let mut fired: Option<ReminderItem> = None;
        for r in &self.reminders {
            if r.done {
                continue;
            }
            let effective = if r.snoozed_until_ms > 0 {
                r.snoozed_until_ms
            } else {
                r.due_epoch_ms
            };
            if effective <= now_ms + 250 {
                if self.active_alert.as_ref().map(|a| a.id) != Some(r.id) {
                    fired = Some(r.clone());
                    break;
                }
            }
        }
        if let Some(ref f) = fired {
            self.active_alert = Some(f.clone());
        }
        self.arm_reminder_timer();
        fired
    }

    fn arm_reminder_timer(&self) {
        if self.controller_hwnd.0.is_null() {
            return;
        }
        unsafe {
            let _ = KillTimer(self.controller_hwnd, REMINDER_DUE_TIMER_ID);
        }
        let now_ms = now_epoch_ms();
        let next_due = self
            .reminders
            .iter()
            .filter(|r| !r.done && self.active_alert.as_ref().map(|a| a.id) != Some(r.id))
            .map(|r| {
                if r.snoozed_until_ms > 0 {
                    r.snoozed_until_ms
                } else {
                    r.due_epoch_ms
                }
            })
            .min();

        if let Some(due_ms) = next_due {
            let delay = due_ms.saturating_sub(now_ms).clamp(200, 3_600_000) as u32;
            unsafe {
                let _ = SetTimer(self.controller_hwnd, REMINDER_DUE_TIMER_ID, delay, None);
            }
        }
    }

    pub fn timer_action(
        &mut self,
        action: &str,
        focus_min: Option<u32>,
        break_min: Option<u32>,
        hydration_min: Option<u32>,
    ) {
        if let Some(fm) = focus_min {
            self.settings.focus_min = fm.clamp(1, 120);
        }
        if let Some(bm) = break_min {
            self.settings.break_min = bm.clamp(1, 60);
        }
        if let Some(hm) = hydration_min {
            self.settings.hydration_interval_min = hm;
            self.arm_hydration_timer();
        }

        match action {
            "start" => {
                if !self.pomodoro_running {
                    self.pomodoro_running = true;
                    if !self.controller_hwnd.0.is_null() {
                        unsafe {
                            let _ = SetTimer(self.controller_hwnd, POMODORO_TIMER_ID, 1000, None);
                        }
                    }
                }
            }
            "pause" => {
                self.pomodoro_running = false;
                if !self.controller_hwnd.0.is_null() {
                    unsafe {
                        let _ = KillTimer(self.controller_hwnd, POMODORO_TIMER_ID);
                    }
                }
            }
            "reset" => {
                self.pomodoro_running = false;
                self.pomodoro_phase = "focus".to_string();
                self.remaining_sec = self.settings.focus_min.max(1) * 60;
                if !self.controller_hwnd.0.is_null() {
                    unsafe {
                        let _ = KillTimer(self.controller_hwnd, POMODORO_TIMER_ID);
                    }
                }
            }
            "configure" => {
                if !self.pomodoro_running {
                    self.remaining_sec = if self.pomodoro_phase == "break" {
                        self.settings.break_min.max(1) * 60
                    } else {
                        self.settings.focus_min.max(1) * 60
                    };
                }
            }
            _ => {}
        }
    }

    pub fn on_pomodoro_tick(&mut self) -> Option<(&'static str, &'static str)> {
        if !self.pomodoro_running {
            return None;
        }
        if self.remaining_sec > 1 {
            self.remaining_sec -= 1;
            return None;
        }

        if self.pomodoro_phase == "focus" {
            self.pomodoro_phase = "break".to_string();
            self.remaining_sec = self.settings.break_min.max(1) * 60;
            Some(("Focus Complete", "Break Time"))
        } else {
            self.pomodoro_phase = "focus".to_string();
            self.remaining_sec = self.settings.focus_min.max(1) * 60;
            Some(("Break Complete", "Back to Focus"))
        }
    }

    pub fn stopwatch_action(&mut self, action: &str) {
        match action {
            "start" => {
                if !self.stopwatch_running {
                    self.sw_start_tick = unsafe { GetTickCount64() };
                    self.stopwatch_running = true;
                    if !self.controller_hwnd.0.is_null() {
                        unsafe {
                            let _ = SetTimer(self.controller_hwnd, STOPWATCH_TIMER_ID, 33, None);
                        }
                    }
                }
            }
            "pause" | "stop" => {
                if self.stopwatch_running {
                    self.sw_accum_ms = self.stopwatch_ms();
                    self.stopwatch_running = false;
                    if !self.controller_hwnd.0.is_null() {
                        unsafe {
                            let _ = KillTimer(self.controller_hwnd, STOPWATCH_TIMER_ID);
                        }
                    }
                }
            }
            "lap" => {
                let cur = self.stopwatch_ms();
                self.laps.insert(0, cur);
                if self.laps.len() > 10 {
                    self.laps.truncate(10);
                }
            }
            "reset" => {
                self.stopwatch_running = false;
                self.sw_accum_ms = 0;
                self.sw_start_tick = 0;
                self.laps.clear();
                if !self.controller_hwnd.0.is_null() {
                    unsafe {
                        let _ = KillTimer(self.controller_hwnd, STOPWATCH_TIMER_ID);
                    }
                }
            }
            _ => {}
        }
    }

    fn arm_hydration_timer(&self) {
        if self.controller_hwnd.0.is_null() {
            return;
        }
        unsafe {
            let _ = KillTimer(self.controller_hwnd, HYDRATION_TIMER_ID);
        }
        if self.settings.hydration_interval_min > 0 {
            let ms = self
                .settings
                .hydration_interval_min
                .saturating_mul(60_000)
                .max(60_000);
            unsafe {
                let _ = SetTimer(self.controller_hwnd, HYDRATION_TIMER_ID, ms, None);
            }
        }
    }
}

pub fn now_epoch_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

#[allow(dead_code)]
pub fn current_month_calendar() -> (String, u16, u16, u16) {
    // Returns (MONTH YYYY, today_day, first_weekday_sun0, days_in_month)
    let lt = unsafe { GetLocalTime() };
    let y = lt.wYear as i32;
    let m = lt.wMonth;
    let days_in_month = match m {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31u16,
        4 | 6 | 9 | 11 => 30u16,
        2 => {
            if (y % 4 == 0 && y % 100 != 0) || (y % 400 == 0) {
                29
            } else {
                28
            }
        }
        _ => 30,
    };

    // Tomohiko Sakamoto's algorithm for day-of-week of the 1st of month (0 = Sun .. 6 = Sat)
    let t = [0i32, 3, 2, 5, 0, 3, 5, 1, 4, 6, 2, 4];
    let yy = if m < 3 { y - 1 } else { y };
    let first_dow = ((yy + yy / 4 - yy / 100 + yy / 400 + t[(m as usize).saturating_sub(1).min(11)] + 1) % 7) as u16;

    let m_name = match m {
        1 => "JANUARY",
        2 => "FEBRUARY",
        3 => "MARCH",
        4 => "APRIL",
        5 => "MAY",
        6 => "JUNE",
        7 => "JULY",
        8 => "AUGUST",
        9 => "SEPTEMBER",
        10 => "OCTOBER",
        11 => "NOVEMBER",
        _ => "DECEMBER",
    };
    (format!("{m_name} {y}"), lt.wDay, first_dow, days_in_month)
}
