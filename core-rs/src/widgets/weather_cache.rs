use super::http_client::{http_get, url_encode};
use super::storage::{widgets_store_dir, write_json_atomic};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashMap;
use std::fs;
use std::time::{SystemTime, UNIX_EPOCH};

const CACHE_FILE: &str = "weather_cache.json";
const MAX_CACHE_AGE_SEC: u64 = 1_800; // 30 minutes

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HourlyPoint {
    pub hour_label: String,
    pub temp_c: f64,
    pub wmo_code: u16,
    pub precip_prob: u8,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DailyPoint {
    pub day_label: String,
    pub wmo_code: u16,
    pub hi_c: f64,
    pub lo_c: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WeatherData {
    pub key: String,
    pub city: String,
    pub lat: f64,
    pub lon: f64,
    pub temp_c: f64,
    pub feels_like_c: f64,
    pub humidity: u32,
    pub wind_kph: f64,
    pub uv_index: f32,
    pub wmo_code: u16,
    pub condition: String,
    pub is_day: bool,
    pub sunrise_min: u32,
    pub sunset_min: u32,
    pub sunrise_label: String,
    pub sunset_label: String,
    pub hi_c: f64,
    pub lo_c: f64,
    pub hourly: Vec<HourlyPoint>,
    pub daily: Vec<DailyPoint>,
    pub fetched_epoch_sec: u64,
    #[serde(default)]
    pub stale: bool,
}

impl Default for WeatherData {
    fn default() -> Self {
        Self {
            key: "13.08,80.27".to_string(),
            city: "Chennai".to_string(),
            lat: 13.0827,
            lon: 80.2707,
            temp_c: 0.0,
            feels_like_c: 0.0,
            humidity: 0,
            wind_kph: 0.0,
            uv_index: 0.0,
            wmo_code: 0,
            condition: "Loading...".to_string(),
            is_day: true,
            sunrise_min: 360,
            sunset_min: 1095,
            sunrise_label: "06:00".to_string(),
            sunset_label: "18:15".to_string(),
            hi_c: 0.0,
            lo_c: 0.0,
            hourly: Vec::new(),
            daily: Vec::new(),
            fetched_epoch_sec: 0,
            stale: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GeocodeCity {
    pub name: String,
    pub country: String,
    pub admin1: String,
    pub lat: f64,
    pub lon: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
struct WeatherDiskCache {
    entries: HashMap<String, WeatherData>,
}

pub fn now_epoch_sec() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

pub fn coord_key(lat: f64, lon: f64) -> String {
    format!("{:.2},{:.2}", lat, lon)
}

pub fn load_cached_weather(lat: f64, lon: f64, city_fallback: &str) -> WeatherData {
    let key = coord_key(lat, lon);
    let path = widgets_store_dir().join(CACHE_FILE);
    if let Ok(raw) = fs::read_to_string(&path) {
        if let Ok(disk) = serde_json::from_str::<WeatherDiskCache>(&raw) {
            if let Some(mut found) = disk.entries.get(&key).cloned() {
                let age = now_epoch_sec().saturating_sub(found.fetched_epoch_sec);
                found.stale = age > MAX_CACHE_AGE_SEC;
                if !city_fallback.trim().is_empty() && found.city.is_empty() {
                    found.city = city_fallback.to_string();
                }
                return found;
            }
        }
    }
    WeatherData {
        key,
        city: if city_fallback.trim().is_empty() {
            "Chennai".to_string()
        } else {
            city_fallback.to_string()
        },
        lat,
        lon,
        ..Default::default()
    }
}

pub fn save_cached_weather(entry: &WeatherData) {
    let path = widgets_store_dir().join(CACHE_FILE);
    let mut disk = fs::read_to_string(&path)
        .ok()
        .and_then(|s| serde_json::from_str::<WeatherDiskCache>(&s).ok())
        .unwrap_or_default();
    disk.entries.insert(entry.key.clone(), entry.clone());
    while disk.entries.len() > 8 {
        if let Some(oldest_k) = disk
            .entries
            .iter()
            .min_by_key(|(_, v)| v.fetched_epoch_sec)
            .map(|(k, _)| k.clone())
        {
            disk.entries.remove(&oldest_k);
        } else {
            break;
        }
    }
    write_json_atomic(&path, &disk);
}

pub fn is_fresh(data: &WeatherData) -> bool {
    if data.fetched_epoch_sec == 0 {
        return false;
    }
    now_epoch_sec().saturating_sub(data.fetched_epoch_sec) < MAX_CACHE_AGE_SEC
}

pub fn fetch_open_meteo(lat: f64, lon: f64, city: &str) -> Result<WeatherData, String> {
    let url = format!(
        "https://api.open-meteo.com/v1/forecast?latitude={lat:.4}&longitude={lon:.4}&current=temperature_2m,apparent_temperature,relative_humidity_2m,weather_code,wind_speed_10m,is_day&hourly=temperature_2m,weather_code,precipitation_probability&daily=weather_code,temperature_2m_max,temperature_2m_min,uv_index_max,sunrise,sunset&timezone=auto&forecast_days=5"
    );
    let (status, body) = http_get(&url, 384 * 1024)?;
    if !(200..300).contains(&status) {
        return Err(format!("Open-Meteo HTTP {status}"));
    }
    let v: Value = serde_json::from_str(&body).map_err(|e| format!("JSON: {e}"))?;

    let cur_time = v
        .pointer("/current/time")
        .and_then(|x| x.as_str())
        .unwrap_or("");
    let temp_c = v
        .pointer("/current/temperature_2m")
        .and_then(|x| x.as_f64())
        .unwrap_or(0.0);
    let feels_like_c = v
        .pointer("/current/apparent_temperature")
        .and_then(|x| x.as_f64())
        .unwrap_or(temp_c);
    let humidity = v
        .pointer("/current/relative_humidity_2m")
        .and_then(|x| x.as_u64())
        .unwrap_or(0) as u32;
    let wmo_code = v
        .pointer("/current/weather_code")
        .and_then(|x| x.as_u64())
        .unwrap_or(0) as u16;
    let wind_kph = v
        .pointer("/current/wind_speed_10m")
        .and_then(|x| x.as_f64())
        .unwrap_or(0.0);
    let is_day = v
        .pointer("/current/is_day")
        .and_then(|x| x.as_u64())
        .unwrap_or(1)
        != 0;

    let uv_index = v
        .pointer("/daily/uv_index_max/0")
        .and_then(|x| x.as_f64())
        .unwrap_or(0.0) as f32;
    let hi_c = v
        .pointer("/daily/temperature_2m_max/0")
        .and_then(|x| x.as_f64())
        .unwrap_or(temp_c);
    let lo_c = v
        .pointer("/daily/temperature_2m_min/0")
        .and_then(|x| x.as_f64())
        .unwrap_or(temp_c);

    let sr_str = v
        .pointer("/daily/sunrise/0")
        .and_then(|x| x.as_str())
        .unwrap_or("2026-01-01T06:00");
    let ss_str = v
        .pointer("/daily/sunset/0")
        .and_then(|x| x.as_str())
        .unwrap_or("2026-01-01T18:15");
    let (sunrise_min, sunrise_label) = parse_iso_hhmm(sr_str).unwrap_or((360, "06:00".to_string()));
    let (sunset_min, sunset_label) = parse_iso_hhmm(ss_str).unwrap_or((1095, "18:15".to_string()));

    // Hourly: find first slot >= current hour prefix (YYYY-MM-DDTHH)
    let mut hourly = Vec::new();
    if let (Some(times), Some(temps), Some(codes)) = (
        v.pointer("/hourly/time").and_then(|x| x.as_array()),
        v.pointer("/hourly/temperature_2m").and_then(|x| x.as_array()),
        v.pointer("/hourly/weather_code").and_then(|x| x.as_array()),
    ) {
        let probs = v
            .pointer("/hourly/precipitation_probability")
            .and_then(|x| x.as_array());
        let cur_prefix = cur_time.get(..13).unwrap_or("");
        let start_idx = times
            .iter()
            .position(|t| {
                let ts = t.as_str().unwrap_or("");
                ts.get(..13).unwrap_or("") >= cur_prefix
            })
            .unwrap_or(0);
        for i in start_idx..(start_idx + 8).min(times.len()) {
            let ts = times[i].as_str().unwrap_or("");
            let hour_label = ts.split('T').nth(1).unwrap_or(ts).get(..5).unwrap_or("--:--").to_string();
            let tc = temps.get(i).and_then(|x| x.as_f64()).unwrap_or(temp_c);
            let wc = codes.get(i).and_then(|x| x.as_u64()).unwrap_or(0) as u16;
            let pp = probs
                .and_then(|arr| arr.get(i))
                .and_then(|x| x.as_u64())
                .unwrap_or(0)
                .min(100) as u8;
            hourly.push(HourlyPoint {
                hour_label,
                temp_c: tc,
                wmo_code: wc,
                precip_prob: pp,
            });
        }
    }

    // Daily (up to 5 days)
    let mut daily = Vec::new();
    if let (Some(dates), Some(dcodes), Some(his), Some(los)) = (
        v.pointer("/daily/time").and_then(|x| x.as_array()),
        v.pointer("/daily/weather_code").and_then(|x| x.as_array()),
        v.pointer("/daily/temperature_2m_max").and_then(|x| x.as_array()),
        v.pointer("/daily/temperature_2m_min").and_then(|x| x.as_array()),
    ) {
        for i in 0..dates.len().min(5) {
            let ds = dates[i].as_str().unwrap_or("");
            let day_label = if i == 0 {
                "Today".to_string()
            } else {
                weekday_from_iso(ds)
            };
            daily.push(DailyPoint {
                day_label,
                wmo_code: dcodes.get(i).and_then(|x| x.as_u64()).unwrap_or(0) as u16,
                hi_c: his.get(i).and_then(|x| x.as_f64()).unwrap_or(hi_c),
                lo_c: los.get(i).and_then(|x| x.as_f64()).unwrap_or(lo_c),
            });
        }
    }

    let data = WeatherData {
        key: coord_key(lat, lon),
        city: if city.trim().is_empty() {
            "Local".to_string()
        } else {
            city.trim().to_string()
        },
        lat,
        lon,
        temp_c,
        feels_like_c,
        humidity,
        wind_kph,
        uv_index,
        wmo_code,
        condition: wmo_condition(wmo_code).to_string(),
        is_day,
        sunrise_min,
        sunset_min,
        sunrise_label,
        sunset_label,
        hi_c,
        lo_c,
        hourly,
        daily,
        fetched_epoch_sec: now_epoch_sec(),
        stale: false,
    };
    save_cached_weather(&data);
    Ok(data)
}

pub fn geocode_city(query: &str) -> Result<Vec<GeocodeCity>, String> {
    let q = query.trim();
    if q.is_empty() {
        return Ok(Vec::new());
    }
    let url = format!(
        "https://geocoding-api.open-meteo.com/v1/search?name={}&count=6&language=en&format=json",
        url_encode(q)
    );
    let (status, body) = http_get(&url, 128 * 1024)?;
    if !(200..300).contains(&status) {
        return Err(format!("Geocode HTTP {status}"));
    }
    let v: Value = serde_json::from_str(&body).map_err(|e| format!("JSON: {e}"))?;
    let mut out = Vec::new();
    if let Some(arr) = v.get("results").and_then(|x| x.as_array()) {
        for item in arr {
            let Some(name) = item.get("name").and_then(|x| x.as_str()) else {
                continue;
            };
            let Some(lat) = item.get("latitude").and_then(|x| x.as_f64()) else {
                continue;
            };
            let Some(lon) = item.get("longitude").and_then(|x| x.as_f64()) else {
                continue;
            };
            let country = item
                .get("country")
                .and_then(|x| x.as_str())
                .unwrap_or("")
                .to_string();
            let admin1 = item
                .get("admin1")
                .and_then(|x| x.as_str())
                .unwrap_or("")
                .to_string();
            out.push(GeocodeCity {
                name: name.to_string(),
                country,
                admin1,
                lat,
                lon,
            });
        }
    }
    Ok(out)
}

pub fn temp_in_unit(temp_c: f64, unit: &str) -> i32 {
    if unit.eq_ignore_ascii_case("F") || unit.eq_ignore_ascii_case("fahrenheit") {
        ((temp_c * 9.0 / 5.0) + 32.0).round() as i32
    } else {
        temp_c.round() as i32
    }
}

pub fn unit_symbol(unit: &str) -> &'static str {
    if unit.eq_ignore_ascii_case("F") || unit.eq_ignore_ascii_case("fahrenheit") {
        "°F"
    } else {
        "°C"
    }
}

pub fn wmo_condition(code: u16) -> &'static str {
    match code {
        0 => "Clear",
        1 => "Mainly Clear",
        2 => "Partly Cloudy",
        3 => "Overcast",
        45 | 48 => "Fog",
        51 | 53 | 55 => "Drizzle",
        56 | 57 => "Freezing Drizzle",
        61 | 63 | 65 => "Rain",
        66 | 67 => "Freezing Rain",
        71 | 73 | 75 | 77 => "Snow",
        80..=82 => "Showers",
        85 | 86 => "Snow Showers",
        95 | 96 | 99 => "Thunderstorm",
        _ => "Cloudy",
    }
}

fn parse_iso_hhmm(raw: &str) -> Option<(u32, String)> {
    let time = raw.split('T').nth(1)?;
    let mut parts = time.split(':');
    let h: u32 = parts.next()?.get(..2)?.parse().ok()?;
    let m: u32 = parts.next()?.get(..2)?.parse().ok()?;
    Some((h * 60 + m, format!("{:02}:{:02}", h, m)))
}

fn weekday_from_iso(iso_date: &str) -> String {
    let parts: Vec<&str> = iso_date.split('-').collect();
    if parts.len() != 3 {
        return iso_date.to_string();
    }
    let (Ok(y), Ok(m), Ok(d)) = (
        parts[0].parse::<i32>(),
        parts[1].parse::<u32>(),
        parts[2].parse::<u32>(),
    ) else {
        return iso_date.to_string();
    };
    // Sakamoto algorithm: 0 = Sun
    const T: [i32; 12] = [0, 3, 2, 5, 0, 3, 5, 1, 4, 6, 2, 4];
    let adj_y = if m < 3 { y - 1 } else { y };
    let dow = (adj_y + adj_y / 4 - adj_y / 100 + adj_y / 400 + T[(m.clamp(1, 12) - 1) as usize] + d as i32)
        .rem_euclid(7);
    match dow {
        0 => "Sun",
        1 => "Mon",
        2 => "Tue",
        3 => "Wed",
        4 => "Thu",
        5 => "Fri",
        _ => "Sat",
    }
    .to_string()
}
