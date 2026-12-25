//! Odbieranie zdjęć z telefonu przez domowe Wi-Fi: kod QR i mały serwer, bez aplikacji w telefonie.
#![cfg_attr(not(test), warn(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::todo, clippy::unimplemented, clippy::dbg_macro))]
pub mod inbox;
pub mod net;
pub mod peek;
pub mod qr;
pub mod server;

/// Sekundy → „2026-12-25 18:04”.
pub fn day(t: i64) -> String {
    let (d, s) = (t.div_euclid(86_400) + 719_468, t.rem_euclid(86_400));
    let era = d.div_euclid(146_097);
    let doe = d.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    format!("{}-{m:02}-{:02} {:02}:{:02}", yoe + era * 400 + i64::from(m <= 2), doy - (153 * mp + 2) / 5 + 1, s / 3600, s % 3600 / 60)
}

/// Sam system i przeglądarka, bez reszty opisu telefonu.
pub fn system(agent: &str) -> String {
    let after = |key: &str| {
        agent.split_once(key).map(|(_, r)| r.chars().take_while(|c| c.is_ascii_digit() || matches!(c, '.' | '_')).collect::<String>().replace('_', "."))
    };
    let os = if agent.contains("iPhone") || agent.contains("iPad") {
        format!("iOS {}", after(" OS ").unwrap_or_default())
    } else if agent.contains("Android") {
        "Android".into()
    } else {
        "inny system".to_string()
    };
    let app = [
        ("SamsungBrowser/", "Samsung Internet"),
        ("Firefox/", "Firefox"),
        ("EdgA/", "Edge"),
        ("OPR/", "Opera"),
        ("CriOS/", "Chrome"),
        ("Chrome/", "Chrome"),
        ("Version/", "Safari"),
    ]
    .iter()
    .find_map(|(k, n)| Some(format!("{n} {}", after(k)?)));
    format!("{os}, {}", app.unwrap_or_else(|| "inna przeglądarka".into()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words() {
        assert_eq!((day(1_782_041_808), day(0)), ("2026-06-21 11:36".into(), "1970-01-01 00:00".into()));
        assert_eq!(
            system("Mozilla/5.0 (Linux; Android 10; K) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/142.0.0.0 Mobile Safari/537.36"),
            "Android, Chrome 142.0.0.0"
        );
        assert_eq!(
            system("Mozilla/5.0 (iPhone; CPU iPhone OS 18_5 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/18.5 Mobile/15E148 Safari/604.1"),
            "iOS 18.5, Safari 18.5"
        );
    }
}
