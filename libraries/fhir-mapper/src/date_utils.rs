use chrono::{NaiveDate, NaiveTime};

pub fn parse_date(date_str: &str) -> Result<String, String> {
    NaiveDate::parse_from_str(date_str, "%d/%m/%Y")
        .map(|d| d.format("%Y-%m-%d").to_string())
        .map_err(|e| e.to_string())
}

pub fn parse_time(time_str: &str) -> Result<String, String> {
    NaiveTime::parse_from_str(time_str, "%H:%M")
        .map(|t| t.format("%H:%M:%S").to_string())
        .map_err(|e| e.to_string())
}
