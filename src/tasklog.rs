use std::fs;
use std::path::PathBuf;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Task {
    pub id: u64,
    pub label: String,
    pub undoable: bool,
    pub undone: bool,
    pub from: PathBuf,
    pub to: PathBuf,
}

pub fn push(log: &mut Vec<Task>, task: Task) {
    log.push(task);
    if log.len() > 40 {
        log.remove(0);
    }
}

/// 只撤销标记为可撤销、且还没撤销过的那一项。其他记录保持不动。
pub fn undo(log: &mut [Task], id: u64) -> Result<PathBuf, String> {
    let task = log
        .iter_mut()
        .find(|task| task.id == id)
        .ok_or_else(|| "没有这项任务".to_string())?;
    if !task.undoable {
        return Err("这项不能撤销".to_string());
    }
    if task.undone {
        return Err("已经撤销".to_string());
    }
    if !task.to.exists() {
        return Err("撤销时找不到文件".to_string());
    }
    if task.from.exists() {
        return Err("原位置已经有文件，没有覆盖".to_string());
    }
    fs::rename(&task.to, &task.from).map_err(|err| format!("无法撤销：{err}"))?;
    task.undone = true;
    Ok(task.from.clone())
}

pub fn remembers_arbitrary_restore() -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn undo_restores_only_the_undoable_rename() {
        let dir = std::env::temp_dir().join(format!("folio-undo-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let from_a = dir.join("a.txt");
        let to_a = dir.join("a-new.txt");
        let from_b = dir.join("b.txt");
        let to_b = dir.join("b-new.txt");
        fs::write(&to_a, "A").unwrap();
        fs::write(&to_b, "B").unwrap();
        let mut log = vec![
            Task {
                id: 1,
                label: "重命名".to_string(),
                undoable: true,
                undone: false,
                from: from_a.clone(),
                to: to_a.clone(),
            },
            Task {
                id: 2,
                label: "复制".to_string(),
                undoable: false,
                undone: false,
                from: from_b.clone(),
                to: to_b.clone(),
            },
        ];
        let restored = undo(&mut log, 1).unwrap();
        assert_eq!(restored, from_a);
        assert_eq!(fs::read_to_string(&from_a).unwrap(), "A");
        assert!(!to_a.exists());
        assert!(log[0].undone);
        let err = undo(&mut log, 2).unwrap_err();
        assert!(err.contains("不能撤销"));
        assert!(to_b.is_file());
        assert!(!from_b.exists());
        assert!(!log[1].undone);
        assert!(!remembers_arbitrary_restore());
        let _ = fs::remove_dir_all(dir);
    }
}
