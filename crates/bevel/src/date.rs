//! A small proleptic-Gregorian date and time of day, written out because bevel takes no
//! date crate (DESIGN.md §12).
//!
//! [`Date`] is a civil date: month and day are normalized on construction, so
//! `Date::new(2002, 1, 32)` is 1 February 2002. The day count uses Howard Hinnant's
//! `days_from_civil`/`civil_from_days`, which are exact for every year in `1..=9999` and
//! cheap enough to call while painting. There is no time zone database: [`Date::today`]
//! and [`Time::now`] apply the computer's current local UTC offset.

/// A weekday, Sunday first as Win32's `SYSTEMTIME.wDayOfWeek`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Weekday {
    /// Sunday.
    Sunday,
    /// Monday.
    Monday,
    /// Tuesday.
    Tuesday,
    /// Wednesday.
    Wednesday,
    /// Thursday.
    Thursday,
    /// Friday.
    Friday,
    /// Saturday.
    Saturday,
}

impl Weekday {
    /// The weekday for `index`, where 0 is Sunday.
    pub const fn from_index(index: u32) -> Self {
        match index % 7 {
            0 => Weekday::Sunday,
            1 => Weekday::Monday,
            2 => Weekday::Tuesday,
            3 => Weekday::Wednesday,
            4 => Weekday::Thursday,
            5 => Weekday::Friday,
            _ => Weekday::Saturday,
        }
    }

    /// 0 for Sunday through 6 for Saturday.
    pub const fn index(self) -> u32 {
        self as u32
    }

    /// The short name a month calendar's header shows: `S`, `M`, ... on Classic/XP and
    /// `Su`, `Mo`, ... on Vista.
    pub const fn short_name(self, two_letters: bool) -> &'static str {
        let index = self.index() as usize;
        if two_letters {
            crate::strings::WEEKDAY_SHORT_NAMES[index]
        } else {
            crate::strings::WEEKDAY_NARROW_NAMES[index]
        }
    }

    /// The full name used by the long date format.
    pub const fn name(self) -> &'static str {
        crate::strings::WEEKDAY_NAMES[self.index() as usize]
    }
}

/// Whether `year` is a leap year in the proleptic Gregorian calendar.
pub const fn is_leap_year(year: i32) -> bool {
    (year % 4 == 0 && year % 100 != 0) || year % 400 == 0
}

/// The number of days in `month` (1–12) of `year`.
pub const fn days_in_month(year: i32, month: u32) -> u32 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if is_leap_year(year) => 29,
        _ => 28,
    }
}

/// The month's name, 1–12 (out-of-range values wrap into the year).
pub const fn month_name(month: u32) -> &'static str {
    let month = if month < 1 {
        1
    } else if month > 12 {
        12
    } else {
        month
    };
    crate::strings::MONTH_NAMES[(month - 1) as usize]
}

/// A civil date: a year, a month (1–12) and a day (1–31).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Date {
    /// The year, 1–9999.
    pub year: i32,
    /// The month, 1–12.
    pub month: u32,
    /// The day of the month, 1–31.
    pub day: u32,
}

impl Date {
    /// A date, normalized: the year is clamped to `1..=9999`, the month wraps into the year
    /// and the day clamps to the month's length.
    pub const fn new(year: i32, month: i32, day: i32) -> Self {
        let year = if year < 1 {
            1
        } else if year > 9999 {
            9999
        } else {
            year
        };
        let month = if month < 1 {
            1
        } else if month > 12 {
            12
        } else {
            month
        } as u32;
        let last = days_in_month(year, month) as i32;
        let day = if day < 1 {
            1
        } else if day > last {
            last
        } else {
            day
        } as u32;
        Self { year, month, day }
    }

    /// The date `days` after 1970-01-01 (negative before it), from Hinnant's
    /// `civil_from_days`.
    pub const fn from_days(days: i64) -> Self {
        let z = days + 719_468;
        let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
        let doe = z - era * 146_097;
        let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
        let y = yoe + era * 400;
        let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
        let mp = (5 * doy + 2) / 153;
        let d = doy - (153 * mp + 2) / 5 + 1;
        let m = if mp < 10 { mp + 3 } else { mp - 9 };
        let year = if m <= 2 { y + 1 } else { y };
        Self {
            year: year as i32,
            month: m as u32,
            day: d as u32,
        }
    }

    /// Days since 1970-01-01, from Hinnant's `days_from_civil`.
    pub const fn to_days(self) -> i64 {
        let y = self.year as i64 - if self.month <= 2 { 1 } else { 0 };
        let era = if y >= 0 { y } else { y - 399 } / 400;
        let yoe = y - era * 400;
        let m = self.month as i64;
        let doy = (153 * (m + if m > 2 { -3 } else { 9 }) + 2) / 5 + self.day as i64 - 1;
        let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
        era * 146_097 + doe - 719_468
    }

    /// The weekday this date falls on.
    pub const fn weekday(self) -> Weekday {
        // 1970-01-01 was a Thursday (index 4).
        Weekday::from_index((self.to_days() + 4).rem_euclid(7) as u32)
    }

    /// The date `days` later (or earlier, for a negative count).
    pub const fn add_days(self, days: i64) -> Self {
        Self::from_days(self.to_days() + days)
    }

    /// The same day `months` later, clamped to the target month's last day.
    pub const fn add_months(self, months: i32) -> Self {
        let total = (self.year * 12 + self.month as i32 - 1) + months;
        let year = total.div_euclid(12);
        let month = total.rem_euclid(12) as u32 + 1;
        let last = days_in_month(year, month) as i32;
        let day = if self.day as i32 > last {
            last
        } else {
            self.day as i32
        };
        Self {
            year,
            month,
            day: day as u32,
        }
    }

    /// The same day `years` later, clamped for 29 February.
    pub const fn add_years(self, years: i32) -> Self {
        self.add_months(years * 12)
    }

    /// The first day of this date's month.
    pub const fn first_of_month(self) -> Self {
        Self { day: 1, ..self }
    }

    /// The last day of this date's month.
    pub const fn last_of_month(self) -> Self {
        Self {
            day: days_in_month(self.year, self.month),
            ..self
        }
    }

    /// The US short date `M/D/YYYY`, as `DTS_SHORTDATEFORMAT` shows it.
    pub fn short(self) -> String {
        self.short_with(&crate::strings::Locale::default())
    }

    /// The short date formatted with `locale`'s order and separator.
    pub fn short_with(self, locale: &crate::strings::Locale) -> String {
        let separator = locale.date_separator.as_ref();
        match locale.date_order {
            crate::strings::DateOrder::Mdy => {
                format!(
                    "{}{separator}{}{separator}{}",
                    self.month, self.day, self.year
                )
            }
            crate::strings::DateOrder::Dmy => {
                format!(
                    "{}{separator}{}{separator}{}",
                    self.day, self.month, self.year
                )
            }
            crate::strings::DateOrder::Ymd => {
                format!(
                    "{}{separator}{}{separator}{}",
                    self.year, self.month, self.day
                )
            }
        }
    }

    /// The long date `Weekday, Month D, YYYY`, as `DTS_LONGDATEFORMAT` shows it.
    pub fn long(self) -> String {
        format!(
            "{}, {} {}, {}",
            self.weekday().name(),
            month_name(self.month),
            self.day,
            self.year
        )
    }

    /// The long date with weekday and month names from `strings`.
    pub fn long_with(self, strings: &crate::strings::Strings) -> String {
        self.long_with_calendar(&strings.calendar)
    }

    pub(crate) fn long_with_calendar(self, calendar: &crate::strings::CalendarStrings) -> String {
        format!(
            "{}, {} {}, {}",
            calendar.weekday_name(self.weekday()),
            calendar.month(self.month),
            self.day,
            self.year
        )
    }

    /// `Month YYYY`, the month calendar's title.
    pub fn month_caption(self, comma: bool) -> String {
        if comma {
            format!("{}, {}", month_name(self.month), self.year)
        } else {
            format!("{} {}", month_name(self.month), self.year)
        }
    }

    /// `Month YYYY` with the month name from `strings`.
    pub fn month_caption_with(self, strings: &crate::strings::Strings, comma: bool) -> String {
        self.month_caption_with_calendar(&strings.calendar, comma)
    }

    pub(crate) fn month_caption_with_calendar(
        self,
        calendar: &crate::strings::CalendarStrings,
        comma: bool,
    ) -> String {
        let month = calendar.month(self.month);
        if comma {
            format!("{}, {}", month, self.year)
        } else {
            format!("{} {}", month, self.year)
        }
    }

    /// Today's date from the system clock in the computer's local time zone.
    pub fn today() -> Self {
        let seconds = unix_seconds_now();
        Self::from_days((seconds + local_offset_seconds_at(seconds)).div_euclid(86_400))
    }
}

/// Seconds since the Unix epoch, from the system clock.
pub fn unix_seconds_now() -> i64 {
    web_time::SystemTime::now()
        .duration_since(web_time::UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .unwrap_or(0) as i64
}

/// The computer's local time zone offset from UTC at `utc_seconds`, in seconds
/// east of UTC (positive in Europe, negative in the Americas).
pub fn local_offset_seconds_at(utc_seconds: i64) -> i64 {
    #[cfg(all(unix, not(target_arch = "wasm32")))]
    {
        unix_local_offset(utc_seconds)
    }
    #[cfg(windows)]
    {
        let _ = utc_seconds;
        windows_local_offset()
    }
    #[cfg(target_arch = "wasm32")]
    {
        let _ = utc_seconds;
        wasm_local_offset()
    }
    #[cfg(not(any(unix, windows, target_arch = "wasm32")))]
    {
        let _ = utc_seconds;
        0
    }
}

#[cfg(all(unix, not(target_arch = "wasm32")))]
#[allow(unsafe_code)] // `localtime_r` fills a caller-owned `tm`; no pointers escape.
fn unix_local_offset(utc_seconds: i64) -> i64 {
    #[cfg(any(
        target_os = "linux",
        target_os = "android",
        target_os = "macos",
        target_os = "ios",
        target_os = "freebsd",
        target_os = "netbsd",
        target_os = "openbsd",
        target_os = "dragonfly",
    ))]
    {
        let time = utc_seconds as libc::time_t;
        let mut tm: libc::tm = unsafe { std::mem::zeroed() };
        let result = unsafe { libc::localtime_r(&time, &mut tm) };
        if result.is_null() {
            0
        } else {
            tm.tm_gmtoff as i64
        }
    }
    #[cfg(not(any(
        target_os = "linux",
        target_os = "android",
        target_os = "macos",
        target_os = "ios",
        target_os = "freebsd",
        target_os = "netbsd",
        target_os = "openbsd",
        target_os = "dragonfly",
    )))]
    {
        let _ = utc_seconds;
        0
    }
}

/// The local UTC offset in seconds from two clock readings of the same instant,
/// local first and UTC second. Both dates are included, so offsets east of
/// +12 hours (and west of -12) do not wrap into the previous or next day. The
/// two clocks are read one after the other, so round to the nearest minute.
#[cfg(any(windows, test))]
fn offset_from_clocks(local: (Date, Time), utc: (Date, Time)) -> i64 {
    let seconds = |(date, time): (Date, Time)| -> i64 {
        date.to_days() * 86_400
            + i64::from(time.hour) * 3600
            + i64::from(time.minute) * 60
            + i64::from(time.second)
    };
    let raw = seconds(local) - seconds(utc);
    (raw + 30).div_euclid(60) * 60
}

#[cfg(windows)]
#[allow(unsafe_code)] // Win32 reads the two system clocks into caller-owned structs.
fn windows_local_offset() -> i64 {
    use windows_sys::Win32::{
        Foundation::SYSTEMTIME,
        System::SystemInformation::{GetLocalTime, GetSystemTime},
    };
    let mut local: SYSTEMTIME = unsafe { std::mem::zeroed() };
    let mut utc: SYSTEMTIME = unsafe { std::mem::zeroed() };
    unsafe {
        GetLocalTime(&mut local);
        GetSystemTime(&mut utc);
    }
    let reading = |time: &SYSTEMTIME| -> (Date, Time) {
        (
            Date::new(
                i32::from(time.wYear),
                i32::from(time.wMonth),
                i32::from(time.wDay),
            ),
            Time::new(
                i32::from(time.wHour),
                i32::from(time.wMinute),
                i32::from(time.wSecond),
            ),
        )
    };
    offset_from_clocks(reading(&local), reading(&utc))
}

#[cfg(target_arch = "wasm32")]
fn wasm_local_offset() -> i64 {
    // `getTimezoneOffset` returns minutes west of UTC, the opposite sign.
    let date = js_sys::Date::new_0();
    (-(date.get_timezone_offset() * 60.0)) as i64
}

impl Default for Date {
    fn default() -> Self {
        Self::new(2000, 1, 1)
    }
}

/// A time of day, hour 0–23.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Time {
    /// The hour, 0–23.
    pub hour: u32,
    /// The minute, 0–59.
    pub minute: u32,
    /// The second, 0–59.
    pub second: u32,
}

impl Time {
    /// A time, normalizing each field into its range (24 hours, 60 minutes, 60 seconds).
    pub const fn new(hour: i32, minute: i32, second: i32) -> Self {
        Self {
            hour: hour.rem_euclid(24) as u32,
            minute: minute.rem_euclid(60) as u32,
            second: second.rem_euclid(60) as u32,
        }
    }

    /// The current time of day in the computer's local time zone.
    pub fn now() -> Self {
        let seconds = unix_seconds_now();
        let local = seconds + local_offset_seconds_at(seconds);
        let day = local.rem_euclid(86_400);
        Self::new(
            (day / 3600) as i32,
            ((day % 3600) / 60) as i32,
            (day % 60) as i32,
        )
    }

    /// The time of day at `local_seconds` on a local day (seconds since
    /// midnight, as from a UTC instant plus the local offset).
    pub const fn from_local_seconds(local_seconds: i64) -> Self {
        let day = local_seconds.rem_euclid(86_400);
        Self::new(
            (day / 3600) as i32,
            ((day % 3600) / 60) as i32,
            (day % 60) as i32,
        )
    }

    /// The 12-hour clock's hour, 12 at midnight and noon.
    pub const fn hour12(self) -> u32 {
        match self.hour % 12 {
            0 => 12,
            other => other,
        }
    }

    /// `AM` or `PM`.
    pub const fn meridiem(self) -> &'static str {
        if self.hour < 12 {
            crate::strings::AM
        } else {
            crate::strings::PM
        }
    }

    /// The time as `DTS_TIMEFORMAT` shows it: `10:04:01 PM`.
    pub fn format(self) -> String {
        format!(
            "{}:{:02}:{:02} {}",
            self.hour12(),
            self.minute,
            self.second,
            self.meridiem()
        )
    }

    /// The time formatted with `strings`' AM/PM markers and `locale`'s clock
    /// (`22:04:01` on a 24-hour clock, `10:04:01 PM` otherwise).
    pub fn format_with(
        self,
        strings: &crate::strings::Strings,
        locale: &crate::strings::Locale,
    ) -> String {
        self.format_with_calendar(&strings.calendar, locale)
    }

    pub(crate) fn format_with_calendar(
        self,
        calendar: &crate::strings::CalendarStrings,
        locale: &crate::strings::Locale,
    ) -> String {
        if locale.hour_24 {
            format!("{:02}:{:02}:{:02}", self.hour, self.minute, self.second)
        } else {
            let meridiem = if self.hour < 12 {
                &calendar.am
            } else {
                &calendar.pm
            };
            format!(
                "{}:{:02}:{:02} {}",
                self.hour12(),
                self.minute,
                self.second,
                meridiem
            )
        }
    }
}

impl Default for Time {
    fn default() -> Self {
        Self::new(0, 0, 0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn local_offset_and_time_follow_the_zone() {
        let offset = local_offset_seconds_at(1_700_000_000);
        assert!(
            (-14 * 3600..=14 * 3600).contains(&offset),
            "a real time zone is within World Time: {offset}"
        );
        assert_eq!(Time::from_local_seconds(0).format(), "12:00:00 AM");
        assert_eq!(
            Time::from_local_seconds(86_400 + 22 * 3600 + 4 * 60 + 1).format(),
            "10:04:01 PM"
        );
        let now = Time::now();
        let expected = Time::from_local_seconds(
            unix_seconds_now() + local_offset_seconds_at(unix_seconds_now()),
        );
        let difference = |a: Time, b: Time| -> i64 {
            let secs =
                |t: Time| i64::from(t.hour) * 3600 + i64::from(t.minute) * 60 + i64::from(t.second);
            let mut diff = (secs(a) - secs(b)).rem_euclid(86_400);
            if diff > 43_200 {
                diff -= 86_400;
            }
            diff
        };
        assert!(difference(now, expected).abs() <= 2);
    }

    #[test]
    fn windows_clock_offset_handles_large_and_half_hour_zones_across_year_end() {
        let local = |year, month, day, hour, minute| {
            (Date::new(year, month, day), Time::new(hour, minute, 0))
        };
        // UTC+13, New Zealand in summer; local date is already the next year.
        assert_eq!(
            offset_from_clocks(
                local(2026, 1, 1, 0, 0),
                (Date::new(2025, 12, 31), Time::new(11, 0, 0)),
            ),
            13 * 3600
        );
        // UTC+14, Samoa/Kiritimati; nearly a full day ahead of UTC.
        assert_eq!(
            offset_from_clocks(
                local(2026, 1, 1, 0, 0),
                (Date::new(2025, 12, 31), Time::new(10, 0, 0)),
            ),
            14 * 3600
        );
        // UTC-11; local date is still the previous year while UTC crossed.
        assert_eq!(
            offset_from_clocks(
                local(2025, 12, 31, 13, 0),
                (Date::new(2026, 1, 1), Time::new(0, 0, 0)),
            ),
            -11 * 3600
        );
        // UTC+5:30, India.
        assert_eq!(
            offset_from_clocks(
                local(2026, 1, 1, 5, 30),
                (Date::new(2026, 1, 1), Time::new(0, 0, 0)),
            ),
            5 * 3600 + 30 * 60
        );
        // The clocks are read a moment apart: a one-second skew still rounds to
        // the exact minute offset instead of being off by one second.
        assert_eq!(
            offset_from_clocks(
                local(2026, 1, 1, 13, 0),
                (Date::new(2026, 1, 1), Time::new(0, 0, 1)),
            ),
            13 * 3600
        );
        assert_eq!(
            offset_from_clocks(
                (Date::new(2026, 1, 1), Time::new(12, 59, 59)),
                (Date::new(2026, 1, 1), Time::new(0, 0, 0)),
            ),
            13 * 3600
        );
    }

    #[test]
    fn leap_years_and_month_lengths() {
        assert!(is_leap_year(2000));
        assert!(is_leap_year(2024));
        assert!(!is_leap_year(1900));
        assert!(!is_leap_year(2001));
        assert_eq!(days_in_month(2000, 2), 29);
        assert_eq!(days_in_month(1900, 2), 28);
        assert_eq!(days_in_month(2002, 1), 31);
        assert_eq!(days_in_month(2002, 4), 30);
    }

    #[test]
    fn weekdays_round_trip() {
        assert_eq!(Date::new(2002, 1, 1).weekday(), Weekday::Tuesday);
        assert_eq!(Date::new(1970, 1, 1).weekday(), Weekday::Thursday);
        assert_eq!(Date::new(2000, 1, 1).weekday(), Weekday::Saturday);
        for days in [-100_000, -1, 0, 1, 99_999] {
            assert_eq!(Date::from_days(days).to_days(), days);
        }
    }

    #[test]
    fn month_arithmetic_clamps_the_day() {
        assert_eq!(Date::new(2002, 1, 31).add_months(1), Date::new(2002, 2, 28));
        assert_eq!(Date::new(2000, 2, 29).add_years(1), Date::new(2001, 2, 28));
        assert_eq!(
            Date::new(2002, 12, 31).add_months(1),
            Date::new(2003, 1, 31)
        );
        assert_eq!(Date::new(2002, 1, 1).add_months(-1), Date::new(2001, 12, 1));
    }

    #[test]
    fn formats_match_the_control() {
        let date = Date::new(2026, 12, 12);
        assert_eq!(date.short(), "12/12/2026");
        assert_eq!(date.long(), "Saturday, December 12, 2026");
        assert_eq!(date.month_caption(false), "December 2026");
        assert_eq!(date.month_caption(true), "December, 2026");
        assert_eq!(Time::new(22, 4, 1).format(), "10:04:01 PM");
        assert_eq!(Time::new(0, 0, 0).format(), "12:00:00 AM");
        assert_eq!(Time::new(12, 0, 0).format(), "12:00:00 PM");
    }
}
