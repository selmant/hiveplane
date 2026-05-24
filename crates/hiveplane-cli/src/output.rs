use k8s_openapi::apimachinery::pkg::apis::meta::v1::Time;

/// Print a table with headers and rows, auto-sizing columns.
pub fn print_table(headers: &[&str], rows: &[Vec<String>]) {
    print!("{}", build_table(headers, rows));
}

/// Format a Kubernetes timestamp as a human-readable age string.
pub fn format_age(timestamp: &Option<Time>) -> String {
    let Some(time) = timestamp else {
        return "<unknown>".to_string();
    };
    let now = jiff::Timestamp::now();
    let created = time.0;
    let span = now.since(created);
    let Ok(span) = span else {
        return "<unknown>".to_string();
    };

    let total_secs = span.get_seconds();
    let days = total_secs / 86400;
    let hours = total_secs / 3600;
    let minutes = total_secs / 60;

    if days > 0 {
        format!("{days}d")
    } else if hours > 0 {
        format!("{hours}h")
    } else if minutes > 0 {
        format!("{minutes}m")
    } else {
        format!("{}s", total_secs.max(0))
    }
}

/// Format an Option<T: Debug> with a fallback.
pub fn fmt_opt<T: std::fmt::Debug>(opt: &Option<T>) -> String {
    match opt {
        Some(v) => format!("{:?}", v),
        None => "<none>".to_string(),
    }
}

/// Build a table as a string (for testing).
pub fn build_table(headers: &[&str], rows: &[Vec<String>]) -> String {
    if rows.is_empty() {
        return "No resources found.\n".to_string();
    }

    let mut widths: Vec<usize> = headers.iter().map(|h| h.len()).collect();
    for row in rows {
        for (i, cell) in row.iter().enumerate() {
            if i < widths.len() {
                widths[i] = widths[i].max(cell.len());
            }
        }
    }

    let mut output = String::new();
    let header: String = headers
        .iter()
        .enumerate()
        .map(|(i, h)| format!("{:<width$}", h, width = widths[i]))
        .collect::<Vec<_>>()
        .join("   ");
    output.push_str(&header);
    output.push('\n');

    for row in rows {
        let line: String = row
            .iter()
            .enumerate()
            .map(|(i, cell)| {
                let w = widths.get(i).copied().unwrap_or(cell.len());
                format!("{:<width$}", cell, width = w)
            })
            .collect::<Vec<_>>()
            .join("   ");
        output.push_str(&line);
        output.push('\n');
    }
    output
}

#[cfg(test)]
mod tests {
    use super::*;

    // --- fmt_opt ---

    #[test]
    fn test_fmt_opt_some_string() {
        let v: Option<String> = Some("hello".to_string());
        assert_eq!(fmt_opt(&v), "\"hello\"");
    }

    #[test]
    fn test_fmt_opt_none() {
        let v: Option<String> = None;
        assert_eq!(fmt_opt(&v), "<none>");
    }

    #[test]
    fn test_fmt_opt_some_number() {
        let v: Option<i32> = Some(42);
        assert_eq!(fmt_opt(&v), "42");
    }

    // --- format_age ---

    #[test]
    fn test_format_age_none() {
        assert_eq!(format_age(&None), "<unknown>");
    }

    #[test]
    fn test_format_age_recent() {
        let ts = jiff::Timestamp::now();
        let time = Time(ts);
        let age = format_age(&Some(time));
        assert_eq!(age, "0s");
    }

    #[test]
    fn test_format_age_minutes() {
        let ts = jiff::Timestamp::now()
            .checked_sub(jiff::SignedDuration::from_mins(5))
            .unwrap();
        let time = Time(ts);
        let age = format_age(&Some(time));
        assert_eq!(age, "5m");
    }

    #[test]
    fn test_format_age_hours() {
        let ts = jiff::Timestamp::now()
            .checked_sub(jiff::SignedDuration::from_hours(3))
            .unwrap();
        let time = Time(ts);
        let age = format_age(&Some(time));
        assert_eq!(age, "3h");
    }

    #[test]
    fn test_format_age_days() {
        let ts = jiff::Timestamp::now()
            .checked_sub(jiff::SignedDuration::from_hours(48))
            .unwrap();
        let time = Time(ts);
        let age = format_age(&Some(time));
        assert_eq!(age, "2d");
    }

    #[test]
    fn test_format_age_seconds_boundary() {
        let ts = jiff::Timestamp::now()
            .checked_sub(jiff::SignedDuration::from_secs(59))
            .unwrap();
        let time = Time(ts);
        let age = format_age(&Some(time));
        // 59 seconds is < 1 minute, should show seconds
        assert!(age.ends_with('s'), "Expected seconds, got: {age}");
    }

    #[test]
    fn test_format_age_exactly_one_hour() {
        let ts = jiff::Timestamp::now()
            .checked_sub(jiff::SignedDuration::from_hours(1))
            .unwrap();
        let time = Time(ts);
        let age = format_age(&Some(time));
        assert_eq!(age, "1h");
    }

    #[test]
    fn test_format_age_exactly_one_day() {
        let ts = jiff::Timestamp::now()
            .checked_sub(jiff::SignedDuration::from_hours(24))
            .unwrap();
        let time = Time(ts);
        let age = format_age(&Some(time));
        assert_eq!(age, "1d");
    }

    // --- build_table ---

    #[test]
    fn test_build_table_empty_rows() {
        let result = build_table(&["NAME", "AGE"], &[]);
        assert_eq!(result, "No resources found.\n");
    }

    #[test]
    fn test_build_table_single_row() {
        let rows = vec![vec!["foo".to_string(), "5m".to_string()]];
        let result = build_table(&["NAME", "AGE"], &rows);
        let lines: Vec<&str> = result.trim().lines().collect();
        assert_eq!(lines.len(), 2);
        assert!(lines[0].contains("NAME"));
        assert!(lines[0].contains("AGE"));
        assert!(lines[1].contains("foo"));
        assert!(lines[1].contains("5m"));
    }

    #[test]
    fn test_build_table_column_widths_expand() {
        let rows = vec![vec!["very-long-name".to_string(), "1d".to_string()]];
        let result = build_table(&["NAME", "AGE"], &rows);
        let lines: Vec<&str> = result.trim().lines().collect();
        // The NAME column should be at least as wide as "very-long-name"
        assert!(lines[0].starts_with("NAME"));
        assert!(lines[1].starts_with("very-long-name"));
    }

    #[test]
    fn test_build_table_multiple_rows() {
        let rows = vec![
            vec!["a".to_string(), "1".to_string()],
            vec!["b".to_string(), "2".to_string()],
            vec!["c".to_string(), "3".to_string()],
        ];
        let result = build_table(&["X", "Y"], &rows);
        let lines: Vec<&str> = result.trim().lines().collect();
        assert_eq!(lines.len(), 4); // 1 header + 3 rows
    }

    #[test]
    fn test_build_table_columns_separated() {
        let rows = vec![vec!["foo".to_string(), "bar".to_string()]];
        let result = build_table(&["A", "B"], &rows);
        // Columns should be separated by 3 spaces
        assert!(result.contains("   "));
    }
}
