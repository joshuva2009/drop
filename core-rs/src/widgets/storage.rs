use crate::logging::{drop_data_root, log_warn};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use windows::core::PCWSTR;
use windows::Win32::Storage::FileSystem::{MoveFileExW, MOVEFILE_REPLACE_EXISTING};
use windows::Win32::System::SystemInformation::GetLocalTime;

pub fn widgets_store_dir() -> PathBuf {
    let dir = drop_data_root().join("widgets");
    let _ = fs::create_dir_all(&dir);
    dir
}

pub fn write_json_atomic<T: Serialize>(path: &Path, val: &T) {
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let tmp = path.with_extension("tmp");
    let Ok(bytes) = serde_json::to_vec_pretty(val) else {
        log_warn("widgets storage: serialize failed");
        return;
    };
    if fs::write(&tmp, &bytes).is_err() {
        log_warn(&format!("widgets storage: failed writing {}", tmp.display()));
        return;
    }
    let tmp_w: Vec<u16> = tmp
        .to_string_lossy()
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();
    let dst_w: Vec<u16> = path
        .to_string_lossy()
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();
    unsafe {
        if MoveFileExW(
            PCWSTR(tmp_w.as_ptr()),
            PCWSTR(dst_w.as_ptr()),
            MOVEFILE_REPLACE_EXISTING,
        )
        .is_err()
        {
            let _ = fs::rename(&tmp, path);
        }
    }
}

fn read_json_or_default<T: for<'de> Deserialize<'de>>(path: &Path) -> Option<T> {
    let raw = fs::read_to_string(path).ok()?;
    serde_json::from_str::<T>(raw.trim_start_matches('\u{feff}')).ok()
}

pub fn today_iso_date() -> String {
    let lt = unsafe { GetLocalTime() };
    format!("{:04}-{:02}-{:02}", lt.wYear, lt.wMonth, lt.wDay)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TaskEntry {
    pub id: u64,
    pub text: String,
    pub done: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TasksStore {
    pub next_id: u64,
    pub lists: HashMap<String, Vec<TaskEntry>>,
}

impl Default for TasksStore {
    fn default() -> Self {
        let mut lists = HashMap::new();
        lists.insert(
            "default".to_string(),
            vec![
                TaskEntry {
                    id: 1,
                    text: "Review desktop setup".to_string(),
                    done: true,
                },
                TaskEntry {
                    id: 2,
                    text: "Deep work session".to_string(),
                    done: false,
                },
                TaskEntry {
                    id: 3,
                    text: "Ship evening build".to_string(),
                    done: false,
                },
            ],
        );
        Self { next_id: 4, lists }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct NotesStore {
    pub notes: HashMap<String, NoteEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NoteEntry {
    pub title: String,
    pub content: String,
    pub tint: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HabitsStore {
    pub entries: HashMap<String, Vec<String>>,
}

impl Default for HabitsStore {
    fn default() -> Self {
        let mut entries = HashMap::new();
        let today = today_iso_date();
        entries.insert("workout".to_string(), vec![today]);
        entries.insert("build".to_string(), Vec::new());
        Self { entries }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QuoteItem {
    pub text: String,
    pub author: String,
}

pub fn builtin_quotes() -> Vec<QuoteItem> {
    let raw: &[(&str, &str)] = &[
        ("Clarity comes from removing everything unnecessary.", "Drop"),
        ("Simplicity is about subtracting the obvious and adding the meaningful.", "John Maeda"),
        ("Focus is saying no to a hundred good ideas.", "Steve Jobs"),
        ("How we spend our days is, of course, how we spend our lives.", "Annie Dillard"),
        ("Perfection is achieved when there is nothing left to take away.", "Antoine de Saint-Exupery"),
        ("Discipline equals freedom.", "Jocko Willink"),
        ("Less, but better.", "Dieter Rams"),
        ("Make it simple, make it memorable, make it inviting.", "Leo Burnett"),
        ("You do not rise to the level of your goals. You fall to the level of your systems.", "James Clear"),
        ("Waste no more time arguing what a good builder should be. Be one.", "Marcus Aurelius"),
        ("Stay hungry. Stay foolish.", "Stewart Brand"),
        ("What gets measured gets managed.", "Peter Drucker"),
        ("Details are not the details. They make the design.", "Charles Eames"),
        ("Small daily improvements over time lead to stunning results.", "Robin Sharma"),
        ("Good design is as little design as possible.", "Dieter Rams"),
        ("The obstacle is the way.", "Ryan Holiday"),
        ("Slow is smooth, smooth is fast.", "Navy SEAL Maxim"),
        ("Craft shows in the corners nobody inspects.", "Anon"),
        ("Done is better than perfect, until you polish the craft.", "Builder Note"),
        ("Quiet mornings build loud legacies.", "Drop"),
        ("Work hard in silence; let shipped artifacts speak.", "Anon"),
        ("One clean commit beats ten planned rewrites.", "Anon"),
        ("Protect your attention like your most scarce resource.", "Cal Newport"),
        ("A wealth of information creates a poverty of attention.", "Herbert Simon"),
        ("Consistency outperforms intensity.", "Anon"),
        ("Design is how it works.", "Steve Jobs"),
        ("Form follows function.", "Louis Sullivan"),
        ("Order creates space for creativity.", "Drop"),
        ("Show up every day, especially when motivation fades.", "Anon"),
        ("Breathe, prioritize one thing, execute cleanly.", "Drop"),
    ];
    raw.iter()
        .map(|&(t, a)| QuoteItem {
            text: t.to_string(),
            author: a.to_string(),
        })
        .collect()
}

pub struct WidgetStorage {
    pub tasks: TasksStore,
    pub notes: NotesStore,
    pub habits: HabitsStore,
}

impl WidgetStorage {
    pub fn load() -> Self {
        let dir = widgets_store_dir();
        let tasks_path = dir.join("tasks.json");
        let notes_path = dir.join("notes.json");
        let habits_path = dir.join("habits.json");

        let tasks = read_json_or_default(&tasks_path).unwrap_or_else(|| {
            let def = TasksStore::default();
            write_json_atomic(&tasks_path, &def);
            def
        });
        let notes = read_json_or_default(&notes_path).unwrap_or_else(|| {
            let mut n = NotesStore::default();
            n.notes.insert(
                "default".to_string(),
                NoteEntry {
                    title: "Scratchpad".to_string(),
                    content: "# Today's Focus\n- Ship clean widgets\n- Keep idle CPU at 0%".to_string(),
                    tint: "neutral".to_string(),
                },
            );
            write_json_atomic(&notes_path, &n);
            n
        });
        let habits = read_json_or_default(&habits_path).unwrap_or_else(|| {
            let def = HabitsStore::default();
            write_json_atomic(&habits_path, &def);
            def
        });

        Self {
            tasks,
            notes,
            habits,
        }
    }

    pub fn save_tasks(&self) {
        write_json_atomic(&widgets_store_dir().join("tasks.json"), &self.tasks);
    }

    pub fn save_notes(&self) {
        write_json_atomic(&widgets_store_dir().join("notes.json"), &self.notes);
    }

    pub fn save_habits(&self) {
        write_json_atomic(&widgets_store_dir().join("habits.json"), &self.habits);
    }

    pub fn tasks_for<'a>(&'a self, list_id: &str) -> &'a [TaskEntry] {
        self.tasks
            .lists
            .get(list_id)
            .map(|v| v.as_slice())
            .unwrap_or(&[])
    }

    pub fn add_task(&mut self, list_id: &str, text: &str) -> TaskEntry {
        let trimmed = text.trim();
        let entry = TaskEntry {
            id: self.tasks.next_id.max(1),
            text: if trimmed.is_empty() {
                "New task".to_string()
            } else {
                trimmed.to_string()
            },
            done: false,
        };
        self.tasks.next_id = self.tasks.next_id.saturating_add(1);
        self.tasks
            .lists
            .entry(list_id.to_string())
            .or_default()
            .push(entry.clone());
        self.save_tasks();
        entry
    }

    pub fn toggle_task(&mut self, list_id: &str, id: u64) -> bool {
        if let Some(list) = self.tasks.lists.get_mut(list_id) {
            if let Some(item) = list.iter_mut().find(|t| t.id == id) {
                item.done = !item.done;
                self.save_tasks();
                return true;
            }
        }
        false
    }

    pub fn delete_task(&mut self, list_id: &str, id: u64) -> bool {
        if let Some(list) = self.tasks.lists.get_mut(list_id) {
            let before = list.len();
            list.retain(|t| t.id != id);
            if list.len() != before {
                self.save_tasks();
                return true;
            }
        }
        false
    }

    pub fn clear_completed_tasks(&mut self, list_id: &str) -> usize {
        if let Some(list) = self.tasks.lists.get_mut(list_id) {
            let before = list.len();
            list.retain(|t| !t.done);
            let removed = before.saturating_sub(list.len());
            if removed > 0 {
                self.save_tasks();
            }
            return removed;
        }
        0
    }

    pub fn toggle_habit_date(&mut self, habit_id: &str, date: &str) -> bool {
        let dates = self.habits.entries.entry(habit_id.to_string()).or_default();
        let added = if let Some(pos) = dates.iter().position(|d| d == date) {
            dates.remove(pos);
            false
        } else {
            dates.push(date.to_string());
            dates.sort();
            dates.dedup();
            true
        };
        self.save_habits();
        added
    }

    pub fn streak_for(&self, habit_id: &str, today: &str) -> u32 {
        let Some(dates) = self.habits.entries.get(habit_id) else {
            return 0;
        };
        let mut cur = today.to_string();
        let mut streak = 0u32;
        if dates.iter().any(|d| d == &cur) {
            streak = 1;
            while let Some(prev) = prev_iso_date(&cur) {
                if dates.iter().any(|d| d == &prev) {
                    streak += 1;
                    cur = prev;
                } else {
                    break;
                }
            }
        } else if let Some(yest) = prev_iso_date(&cur) {
            let mut y = yest;
            while dates.iter().any(|d| d == &y) {
                streak += 1;
                if let Some(prev) = prev_iso_date(&y) {
                    y = prev;
                } else {
                    break;
                }
            }
        }
        streak
    }

    pub fn upsert_note(&mut self, note_id: &str, title: Option<&str>, content: Option<&str>, tint: Option<&str>) {
        let entry = self
            .notes
            .notes
            .entry(note_id.to_string())
            .or_insert_with(|| NoteEntry {
                title: "Scratchpad".to_string(),
                content: String::new(),
                tint: "neutral".to_string(),
            });
        if let Some(t) = title {
            entry.title = t.to_string();
        }
        if let Some(c) = content {
            entry.content = c.to_string();
        }
        if let Some(tn) = tint {
            entry.tint = tn.to_string();
        }
        self.save_notes();
    }
}

pub fn prev_iso_date(date: &str) -> Option<String> {
    let parts: Vec<&str> = date.split('-').collect();
    if parts.len() != 3 {
        return None;
    }
    let y: i32 = parts[0].parse().ok()?;
    let m: i32 = parts[1].parse().ok()?;
    let d: i32 = parts[2].parse().ok()?;
    if d > 1 {
        return Some(format!("{y:04}-{m:02}-{:02}", d - 1));
    }
    let (py, pm) = if m == 1 { (y - 1, 12) } else { (y, m - 1) };
    let days = days_in_month(py, pm);
    Some(format!("{py:04}-{pm:02}-{days:02}"))
}

pub fn days_in_month(year: i32, month: i32) -> i32 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => {
            if (year % 4 == 0 && year % 100 != 0) || (year % 400 == 0) {
                29
            } else {
                28
            }
        }
        _ => 30,
    }
}
