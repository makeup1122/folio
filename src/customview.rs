use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CustomView {
    pub name: String,
    pub columns: Vec<String>,
}

pub fn validate(view: &CustomView) -> Result<(), String> {
    if view.name.trim().is_empty() || view.name.contains('/') || view.name.contains('\0') {
        return Err("视图名字无效".to_string());
    }
    if view.columns.is_empty() {
        return Err("至少要有一列".to_string());
    }
    if !view.columns.iter().any(|column| column == "名称") {
        return Err("名称列不能去掉".to_string());
    }
    let mut seen = Vec::new();
    for column in &view.columns {
        if crate::columns::Field::from_label(column).is_none() {
            return Err(format!("没有这一列：{column}"));
        }
        if seen.contains(column) {
            return Err(format!("列重复了：{column}"));
        }
        seen.push(column.clone());
    }
    Ok(())
}

/// 视图里的列，换成列表字段（和设置里的「列表字段」是同一套）。
pub fn fields(view: &CustomView) -> Vec<crate::columns::Field> {
    crate::columns::parse(&view.columns)
}

pub fn store(views: &mut Vec<CustomView>, view: CustomView) -> Result<(), String> {
    validate(&view)?;
    if let Some(existing) = views.iter_mut().find(|item| item.name == view.name) {
        *existing = view;
    } else {
        views.push(view);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn custom_view_keeps_the_name_column_and_can_hide_the_others() {
        let mut views = Vec::new();
        let narrow = CustomView {
            name: "长文件名".to_string(),
            columns: vec!["名称".to_string()],
        };
        store(&mut views, narrow.clone()).unwrap();
        assert_eq!(fields(&views[0]), [crate::columns::Field::Name]);
        let err = store(
            &mut views,
            CustomView {
                name: "坏".to_string(),
                columns: vec!["大小".to_string()],
            },
        )
        .unwrap_err();
        assert!(err.contains("名称"));
        assert_eq!(views.len(), 1);
        store(
            &mut views,
            CustomView {
                name: "长文件名".to_string(),
                columns: vec!["名称".to_string(), "修改时间".to_string()],
            },
        )
        .unwrap();
        assert_eq!(views.len(), 1);
        assert_eq!(
            fields(&views[0]),
            [crate::columns::Field::Name, crate::columns::Field::Modified]
        );
        // 新加的字段也能放进自定义视图。
        store(
            &mut views,
            CustomView {
                name: "权限".to_string(),
                columns: vec!["名称".to_string(), "权限".to_string(), "所有者".to_string()],
            },
        )
        .unwrap();
        assert_eq!(views.len(), 2);
    }
}
