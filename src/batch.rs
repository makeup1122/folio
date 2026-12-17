use std::fs;
use std::path::{Path, PathBuf};

use crate::model::valid_file_name;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pair {
    pub from: PathBuf,
    pub old_name: String,
    pub new_name: String,
    pub conflict: Option<String>,
}

/// 规则是 `查找=替换`。查找里 `*`、`?` 通配整个文件名；替换里 `$n` 是从 1 开始的序号。
/// 这里只算出旧名和新名，不写磁盘。
pub fn preview(dir: &Path, names: &[String], rule: &str) -> Result<Vec<Pair>, String> {
    let (find, repl) = split_rule(rule)?;
    let existing = read_names(dir)?;
    let mut pairs = Vec::new();
    for (index, name) in names.iter().enumerate() {
        let new_name = transform(name, &find, &repl, index + 1);
        pairs.push(Pair {
            from: dir.join(name),
            old_name: name.clone(),
            new_name,
            conflict: None,
        });
    }
    for index in 0..pairs.len() {
        let new_name = pairs[index].new_name.clone();
        let old_name = pairs[index].old_name.clone();
        if let Err(err) = valid_file_name(&new_name) {
            pairs[index].conflict = Some(err);
            continue;
        }
        let duplicated = pairs
            .iter()
            .enumerate()
            .any(|(other, pair)| other != index && pair.new_name == new_name);
        if duplicated {
            pairs[index].conflict = Some(format!("多个文件都会变成 {new_name}"));
            continue;
        }
        let taken = existing.iter().any(|name| name == &new_name)
            && !names.iter().any(|name| name == &new_name && name != &old_name);
        if taken && new_name != old_name {
            let renamed_away = pairs.iter().any(|pair| {
                pair.old_name == new_name && pair.new_name != new_name && pair.conflict.is_none()
            });
            if !renamed_away {
                pairs[index].conflict = Some(format!("{new_name} 已经存在"));
            }
        }
    }
    Ok(pairs)
}

pub fn apply(pairs: &[Pair]) -> Vec<Result<PathBuf, String>> {
    pairs
        .iter()
        .map(|pair| {
            if let Some(conflict) = &pair.conflict {
                return Err(format!("{}：{conflict}", pair.old_name));
            }
            if pair.old_name == pair.new_name {
                return Ok(pair.from.clone());
            }
            let dest = pair
                .from
                .parent()
                .unwrap_or_else(|| Path::new("."))
                .join(&pair.new_name);
            fs::rename(&pair.from, &dest).map_err(|err| format!("{}：{err}", pair.old_name))?;
            Ok(dest)
        })
        .collect()
}

fn split_rule(rule: &str) -> Result<(String, String), String> {
    let Some((find, repl)) = rule.split_once('=') else {
        return Err("规则要写成 查找=替换".to_string());
    };
    Ok((find.to_string(), repl.to_string()))
}

fn transform(name: &str, find: &str, repl: &str, index: usize) -> String {
    let repl = repl.replace("$n", &index.to_string());
    if find.is_empty() {
        return repl;
    }
    if find.contains('*') || find.contains('?') {
        if glob_match(find, name) {
            repl
        } else {
            name.to_string()
        }
    } else {
        name.replace(find, &repl)
    }
}

fn glob_match(pat: &str, text: &str) -> bool {
    fn rec(pat: &[char], text: &[char]) -> bool {
        if pat.is_empty() {
            return text.is_empty();
        }
        if pat[0] == '*' {
            rec(&pat[1..], text) || (!text.is_empty() && rec(pat, &text[1..]))
        } else if !text.is_empty() && (pat[0] == '?' || pat[0] == text[0]) {
            rec(&pat[1..], &text[1..])
        } else {
            false
        }
    }
    rec(
        &pat.chars().collect::<Vec<_>>(),
        &text.chars().collect::<Vec<_>>(),
    )
}

fn read_names(dir: &Path) -> Result<Vec<String>, String> {
    let read = fs::read_dir(dir).map_err(|err| format!("无法打开 {}：{err}", dir.display()))?;
    let mut names = Vec::new();
    for item in read.flatten() {
        names.push(item.file_name().to_string_lossy().into_owned());
    }
    Ok(names)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preview_pairs_do_not_touch_disk_and_conflicts_stay_on_the_item() {
        let dir = std::env::temp_dir().join(format!("folio-batch-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("a.txt"), "a").unwrap();
        fs::write(dir.join("b.txt"), "b").unwrap();
        fs::write(dir.join("taken.txt"), "keep").unwrap();
        let names = vec!["a.txt".to_string(), "b.txt".to_string()];
        let pairs = preview(&dir, &names, "txt=log").unwrap();
        assert_eq!(pairs[0].old_name, "a.txt");
        assert_eq!(pairs[0].new_name, "a.log");
        assert!(pairs[0].conflict.is_none());
        assert_eq!(pairs[1].new_name, "b.log");
        assert!(fs::read_to_string(dir.join("a.txt")).unwrap() == "a");
        assert!(dir.join("a.log").exists() == false);

        let clash = preview(&dir, &names, "*=taken.txt").unwrap();
        assert!(clash.iter().all(|pair| pair.conflict.is_some()));
        assert!(fs::read_to_string(dir.join("taken.txt")).unwrap() == "keep");

        let numbered = preview(&dir, &["a.txt".to_string()], "a.txt=item-$n.txt").unwrap();
        assert_eq!(numbered[0].new_name, "item-1.txt");
        assert!(numbered[0].conflict.is_none());
        let applied = apply(&numbered);
        assert!(applied[0].as_ref().unwrap().ends_with("item-1.txt"));
        assert!(!dir.join("a.txt").exists());
        assert_eq!(fs::read_to_string(dir.join("item-1.txt")).unwrap(), "a");
        let _ = fs::remove_dir_all(dir);
    }
}
