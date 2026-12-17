//! 版本号。基础版本取 Cargo.toml 的「主.次」，补丁号是 git 提交数，
//! 所以每次提交自动加一，不用手动改。例：`0.1.112 (45a47f8)`，有未提交改动时是 `(45a47f8-dirty)`。

/// 只有版本号，例如 `0.1.112`。
pub fn number() -> String {
    compose_number(env!("CARGO_PKG_VERSION"), option_env!("FOLIO_GIT_COUNT"))
}

/// 短哈希，带上 `-dirty`；没有 git 信息时为 None。
pub fn commit() -> Option<String> {
    compose_commit(option_env!("FOLIO_GIT_HASH"), option_env!("FOLIO_GIT_DIRTY") == Some("1"))
}

/// `0.1.112 (45a47f8)`，没有 git 时就是 `0.1.0`。
pub fn full() -> String {
    match commit() {
        Some(commit) => format!("{} ({commit})", number()),
        None => number(),
    }
}

/// 构建时间，本地时区，例如 `2026-10-25 17:50`。
pub fn build_date() -> Option<String> {
    local_time(option_env!("FOLIO_BUILD_EPOCH"))
}

/// 最后一次提交的时间。
pub fn commit_date() -> Option<String> {
    local_time(option_env!("FOLIO_GIT_DATE"))
}

fn local_time(epoch: Option<&str>) -> Option<String> {
    let secs: i64 = epoch?.parse().ok().filter(|secs| *secs > 0)?;
    let time = chrono::DateTime::from_timestamp(secs, 0)?;
    Some(time.with_timezone(&chrono::Local).format("%Y-%m-%d %H:%M").to_string())
}

pub fn compose_number(pkg: &str, count: Option<&str>) -> String {
    let count = count.map(str::trim).filter(|count| !count.is_empty() && count.bytes().all(|b| b.is_ascii_digit()));
    let mut parts = pkg.split('.');
    match (parts.next(), parts.next(), count) {
        (Some(major), Some(minor), Some(count)) => format!("{major}.{minor}.{count}"),
        _ => pkg.to_string(),
    }
}

pub fn compose_commit(hash: Option<&str>, dirty: bool) -> Option<String> {
    let hash = hash.map(str::trim).filter(|hash| !hash.is_empty())?;
    Some(if dirty { format!("{hash}-dirty") } else { hash.to_string() })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn patch_number_is_commit_count() {
        assert_eq!(compose_number("0.1.0", Some("215")), "0.1.215");
        assert_eq!(compose_number("0.1.0", None), "0.1.0");
        assert_eq!(compose_number("0.1.0", Some("")), "0.1.0");
        assert_eq!(compose_number("0.1.0", Some("abc")), "0.1.0");
        assert_eq!(compose_commit(Some("45a47f8"), false).as_deref(), Some("45a47f8"));
        assert_eq!(compose_commit(Some("45a47f8"), true).as_deref(), Some("45a47f8-dirty"));
        assert_eq!(compose_commit(None, true), None);
    }

    #[test]
    fn this_build_has_a_consistent_version() {
        let full = full();
        assert!(full.starts_with(&number()));
        assert!(number().starts_with("0.1."));
        if let Some(commit) = commit() {
            assert_eq!(full, format!("{} ({commit})", number()));
        }
        assert!(build_date().is_some());
    }
}
