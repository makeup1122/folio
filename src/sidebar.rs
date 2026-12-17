//! 侧栏分区的顺序。会话里只存用户拖过的顺序；没存（老会话或新会话）就用默认顺序，
//! 默认把「最近」放在最下面。

/// 侧栏的几个分区。key 写进会话，改名前要兼容。
pub const DEFAULT_ORDER: [&str; 5] = ["places", "mounts", "network", "favorites", "recent"];

pub fn title(key: &str) -> &'static str {
    match key {
        "places" => "位置",
        "mounts" => "驱动器",
        "network" => "发现",
        "favorites" => "收藏",
        "recent" => "历史记录",
        _ => "",
    }
}

/// 把会话里存的顺序整理成完整顺序：去掉不认识的和重复的，缺的按默认顺序补上。
/// 空列表就是默认顺序。
pub fn normalize(saved: &[String]) -> Vec<&'static str> {
    let mut out: Vec<&'static str> = Vec::new();
    for key in saved {
        if let Some(known) = DEFAULT_ORDER.iter().find(|item| **item == key.as_str()) {
            if !out.contains(known) {
                out.push(known);
            }
        }
    }
    for (index, key) in DEFAULT_ORDER.iter().enumerate() {
        if out.contains(key) {
            continue;
        }
        // 补在默认顺序里它前一个已出现分区的后面，没有就放最前。
        let at = DEFAULT_ORDER[..index]
            .iter()
            .rev()
            .find_map(|prev| out.iter().position(|item| item == prev).map(|pos| pos + 1))
            .unwrap_or(0);
        out.insert(at, key);
    }
    out
}

/// 把 key 分区挪到 target 前面（after 为真时挪到后面），返回完整的新顺序。
pub fn move_section(saved: &[String], key: &str, target: &str, after: bool) -> Vec<String> {
    let mut order: Vec<&'static str> = normalize(saved);
    let Some(from) = order.iter().position(|item| *item == key) else {
        return order.iter().map(|item| item.to_string()).collect();
    };
    if key == target {
        return order.iter().map(|item| item.to_string()).collect();
    }
    let moved = order.remove(from);
    let at = match order.iter().position(|item| *item == target) {
        Some(pos) if after => pos + 1,
        Some(pos) => pos,
        None => order.len(),
    };
    order.insert(at, moved);
    order.iter().map(|item| item.to_string()).collect()
}

/// 拖动侧栏分区时携带的数据。
#[derive(Clone, Debug)]
pub struct SectionDrag(pub &'static str);

#[cfg(test)]
mod tests {
    use super::*;

    fn keys(list: &[&str]) -> Vec<String> {
        list.iter().map(|item| item.to_string()).collect()
    }

    #[test]
    fn titles_follow_onecommander_wording() {
        assert_eq!(title("mounts"), "驱动器");
        assert_eq!(title("recent"), "历史记录");
        assert_eq!(title("places"), "位置");
    }

    #[test]
    fn default_order_puts_recent_last() {
        let order = normalize(&[]);
        assert_eq!(order.last(), Some(&"recent"));
        assert_eq!(order, DEFAULT_ORDER.to_vec());
    }

    #[test]
    fn old_session_without_order_uses_new_default() {
        // 老会话里没有 sidebar_order 字段，读出来是空，应当得到新的默认顺序。
        let session: crate::config::Session = serde_json::from_value({
            let mut value = serde_json::to_value(crate::config::Session::default()).unwrap();
            value.as_object_mut().unwrap().remove("sidebar_order");
            value
        })
        .unwrap();
        assert!(session.sidebar_order.is_empty());
        assert_eq!(normalize(&session.sidebar_order).last(), Some(&"recent"));
    }

    #[test]
    fn normalize_drops_unknown_and_fills_missing() {
        let order = normalize(&keys(&["recent", "bogus", "favorites", "recent"]));
        assert_eq!(order.len(), DEFAULT_ORDER.len());
        // 存过的相对顺序保留（最近在收藏前面），缺的按默认位置补回。
        assert_eq!(order, vec!["places", "mounts", "network", "recent", "favorites"]);
    }

    #[test]
    fn move_section_before_and_after() {
        let order = move_section(&[], "recent", "places", false);
        assert_eq!(order[0], "recent");
        let order = move_section(&order, "recent", "favorites", true);
        assert_eq!(order.last().map(String::as_str), Some("recent"));
        let order = move_section(&order, "places", "favorites", true);
        assert_eq!(order, keys(&["mounts", "network", "favorites", "places", "recent"]));
        // 自己拖到自己上不变。
        assert_eq!(move_section(&order, "network", "network", false), order);
    }

    #[test]
    fn custom_order_survives_session_save() {
        let mut session = crate::config::Session::default();
        session.sidebar_order = move_section(&[], "recent", "places", false);
        let text = serde_json::to_string(&session).unwrap();
        let loaded: crate::config::Session = serde_json::from_str(&text).unwrap();
        assert_eq!(normalize(&loaded.sidebar_order)[0], "recent");
    }
}
