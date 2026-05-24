use anyhow::Result;

/// Parse the `WATCH_NAMESPACES` env value into a normalized, deduped, sorted
/// list. Returns an error if the input is empty after trimming.
pub fn parse_watch_namespaces(raw: &str) -> Result<Vec<String>> {
    let mut out: Vec<String> = raw
        .split(',')
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .map(|s| s.to_string())
        .collect();
    out.sort();
    out.dedup();
    if out.is_empty() {
        anyhow::bail!(
            "WATCH_NAMESPACES env is required and must list at least one namespace"
        );
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_single_namespace() {
        let out = parse_watch_namespaces("tenant-a").unwrap();
        assert_eq!(out, vec!["tenant-a".to_string()]);
    }

    #[test]
    fn parses_comma_list_with_whitespace() {
        let out = parse_watch_namespaces(" tenant-a , tenant-b ,tenant-c").unwrap();
        assert_eq!(out, vec!["tenant-a", "tenant-b", "tenant-c"]);
    }

    #[test]
    fn deduplicates_and_sorts() {
        let out = parse_watch_namespaces("b,a,b,a,c").unwrap();
        assert_eq!(out, vec!["a", "b", "c"]);
    }

    #[test]
    fn rejects_empty_input() {
        assert!(parse_watch_namespaces("").is_err());
        assert!(parse_watch_namespaces("   ").is_err());
        assert!(parse_watch_namespaces(",,,").is_err());
    }
}
