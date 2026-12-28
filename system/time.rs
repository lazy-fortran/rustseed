// Days and hours. The time zone is that of Greenwich: no program here needs another one

#[repr(C)]
pub struct Date {
    second: i32,
    minute: i32,
    hour: i32,
    day: i32,
    month: i32,
    year: i32,
    week_day: i32,
    year_day: i32,
    summer: i32,
    east: i64,
    zone: *const u8,
}

// The days from 1970 to the first of January of a year
fn days_before(year: i64) -> i64 {
    let y = year - 1;
    365 * (year - 1970) + y.div_euclid(4) - y.div_euclid(100) + y.div_euclid(400) - 477
}
fn length(month: i64, year: i64) -> i64 {
    let leap = year.rem_euclid(4) == 0 && year.rem_euclid(100) != 0 || year.rem_euclid(400) == 0;
    match month {
        1 => 28 + leap as i64,
        3 | 5 | 8 | 10 => 30,
        _ => 31,
    }
}

#[no_mangle]
pub unsafe extern "C" fn gmtime_r(time: *const i64, to: *mut Date) -> *mut Date {
    let (days, rest) = ((*time).div_euclid(86400), (*time).rem_euclid(86400));
    // a year that is not too late
    let mut year = 1970 + days.div_euclid(if days < 0 { 365 } else { 366 });
    while days_before(year + 1) <= days {
        year += 1;
    }
    let year_day = days - days_before(year);
    let (mut month, mut day) = (0, year_day);
    while day >= length(month, year) {
        day -= length(month, year);
        month += 1;
    }
    *to = Date {
        second: (rest % 60) as i32,
        minute: (rest / 60 % 60) as i32,
        hour: (rest / 3600) as i32,
        day: day as i32 + 1,
        month: month as i32,
        year: (year - 1900) as i32,
        week_day: (days + 4).rem_euclid(7) as i32,
        year_day: year_day as i32,
        summer: 0,
        east: 0,
        zone: b"UTC\0".as_ptr(),
    };
    to
}
#[no_mangle]
pub unsafe extern "C" fn localtime_r(time: *const i64, to: *mut Date) -> *mut Date {
    gmtime_r(time, to)
}

// The parts may be outside their usual ranges and are put right
#[no_mangle]
pub unsafe extern "C" fn timegm(date: *mut Date) -> i64 {
    let d = &*date;
    let year = d.year as i64 + 1900 + (d.month as i64).div_euclid(12);
    let mut days = days_before(year) + d.day as i64 - 1;
    for month in 0..(d.month as i64).rem_euclid(12) {
        days += length(month, year);
    }
    let time = ((days * 24 + d.hour as i64) * 60 + d.minute as i64) * 60 + d.second as i64;
    gmtime_r(&time, date);
    time
}
#[no_mangle]
pub unsafe extern "C" fn mktime(date: *mut Date) -> i64 {
    timegm(date)
}
#[no_mangle]
pub extern "C" fn tzset() {}
