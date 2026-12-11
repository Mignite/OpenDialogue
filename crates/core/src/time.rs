pub fn format_time(seconds: f64) -> String {
    // Centésimas totales redondeadas: truncar la parte fraccionaria imprimía
    // 0.29 como 00:00:00.28 por representación IEEE 754, y un tiempo negativo
    // salía como "-1:-1:-1.-50".
    let total_centesimas = if seconds.is_finite() {
        (seconds.max(0.0) * 100.0).round() as u64
    } else {
        0
    };
    let centesimas = total_centesimas % 100;
    let total_segundos = total_centesimas / 100;
    let segundos = total_segundos % 60;
    let minutos = (total_segundos / 60) % 60;
    let horas = total_segundos / 3600;

    format!("{horas:02}:{minutos:02}:{segundos:02}.{centesimas:02}")
}

pub fn parse_time_input(input: &str) -> Option<f64> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return None;
    }

    let parts: Vec<_> = trimmed.split(':').collect();
    if !(1..=3).contains(&parts.len()) {
        return None;
    }

    let numbers: Option<Vec<f64>> = parts
        .iter()
        .map(|part| {
            let value = part.trim();
            if value.is_empty() {
                return None;
            }
            let number = value.parse::<f64>().ok()?;
            (number >= 0.0).then_some(number)
        })
        .collect();
    let numbers = numbers?;

    Some(match numbers.as_slice() {
        [seconds] => *seconds,
        [minutes, seconds] => minutes * 60.0 + seconds,
        [hours, minutes, seconds] => hours * 3600.0 + minutes * 60.0 + seconds,
        _ => unreachable!("the number of parts was checked above"),
    })
}

#[cfg(test)]
mod tests {
    use super::{format_time, parse_time_input};

    #[test]
    fn parses_the_supported_forms() {
        assert_eq!(parse_time_input("90"), Some(90.0));
        assert_eq!(parse_time_input("90.5"), Some(90.5));
        assert_eq!(parse_time_input("01:30"), Some(90.0));
        assert_eq!(parse_time_input("1:30.5"), Some(90.5));
        // Los dos casos del oráculo que faltaban (time.test.ts).
        assert_eq!(parse_time_input("00:01:30"), Some(90.0));
        assert_eq!(parse_time_input("01:01:01"), Some(3661.0));
        assert_eq!(parse_time_input("01:01:01.001"), Some(3661.001));
    }

    #[test]
    fn rejects_empty_and_invalid_input() {
        for input in ["", "   ", "abc", "01:", ":01", "01:02:03:04"] {
            assert_eq!(parse_time_input(input), None, "{input:?}");
        }
    }

    #[test]
    fn roundtrips_displayed_times() {
        for seconds in [0.0, 1.5, 90.5, 3661.001] {
            let formatted = format_time(seconds);
            let parsed = parse_time_input(&formatted).expect("formatted time parses");
            assert!((parsed - seconds).abs() < 0.01, "{seconds} -> {formatted}");
        }
    }

    #[test]
    fn keeps_decimal_seconds_as_seconds() {
        assert_eq!(parse_time_input("1.5"), Some(1.5));
        assert_eq!(parse_time_input("00:01:30.50"), Some(90.5));
    }

    #[test]
    fn redondea_las_centesimas_en_vez_de_truncarlas() {
        assert_eq!(format_time(0.29), "00:00:00.29");
        assert_eq!(format_time(0.57), "00:00:00.57");
        assert_eq!(format_time(59.999), "00:01:00.00");
    }

    #[test]
    fn un_tiempo_negativo_o_no_finito_no_rompe_el_formato() {
        assert_eq!(format_time(-1.5), "00:00:00.00");
        assert_eq!(format_time(f64::NAN), "00:00:00.00");
    }
}
