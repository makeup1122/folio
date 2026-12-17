/// 列表字段：名称以外还能显示哪些列、什么顺序、窄的时候藏哪些。
///
/// 列的集合只有一份：没选自定义视图时用设置里的「列表字段」，选了自定义视图就用视图里的列。
/// 两边存的都是列名（中文标签），所以旧的自定义视图照样能读。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Field {
    Name,
    Size,
    Modified,
    Kind,
    Created,
    Accessed,
    Perms,
    Owner,
    Items,
    Path,
    /// 修改时间距今多久的彩色小标签（2分、4天、6月、3年），仿 OneCommander。
    Age,
}

impl Field {
    pub const ALL: [Field; 11] = [
        Field::Name,
        Field::Size,
        Field::Modified,
        Field::Kind,
        Field::Created,
        Field::Accessed,
        Field::Perms,
        Field::Owner,
        Field::Items,
        Field::Path,
        Field::Age,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Field::Name => "名称",
            Field::Size => "大小",
            Field::Modified => "修改时间",
            Field::Kind => "类型",
            Field::Created => "创建时间",
            Field::Accessed => "访问时间",
            Field::Perms => "权限",
            Field::Owner => "所有者",
            Field::Items => "文件数",
            Field::Path => "所在位置",
            Field::Age => "距今",
        }
    }

    pub fn from_label(text: &str) -> Option<Field> {
        let text = text.trim();
        Field::ALL.into_iter().find(|field| field.label() == text).or(match text {
            "扩展名" => Some(Field::Kind),
            "路径" => Some(Field::Path),
            _ => None,
        })
    }

    /// 列宽，按正文字号缩放。大小和修改时间沿用原来的胶囊宽度。
    pub fn width(self, body: f32, size_w: f32, date_w: f32) -> f32 {
        let em = body.max(10.0);
        match self {
            Field::Name => 0.0,
            Field::Size => size_w,
            Field::Modified | Field::Created | Field::Accessed => date_w,
            Field::Kind => (em * 7.0).round().clamp(90.0, 140.0),
            Field::Perms => (em * 7.4).round().clamp(96.0, 150.0),
            Field::Owner => (em * 5.6).round().clamp(70.0, 120.0),
            Field::Items => (em * 4.6).round().clamp(60.0, 100.0),
            Field::Path => (em * 13.0).round().clamp(150.0, 280.0),
            Field::Age => (em * 4.2).round().clamp(54.0, 80.0),
        }
    }
}

/// 默认列，照 OneCommander 4 的详细列表排：名称、文件数、类型、距今、修改时间、大小。
pub fn default_fields() -> Vec<Field> {
    vec![Field::Name, Field::Items, Field::Kind, Field::Age, Field::Modified, Field::Size]
}

/// 0.1.117 及以前的默认列。存档里还是这一组（用户没动过）就换成新的默认列。
pub fn old_default_fields() -> Vec<Field> {
    vec![Field::Name, Field::Size, Field::Modified]
}

/// 读会话时用：没改过的旧默认列升级成新默认列，改过的原样保留。
pub fn migrate(fields: Vec<Field>) -> Vec<Field> {
    if fields == old_default_fields() {
        default_fields()
    } else {
        fields
    }
}

/// 从存档的列名读回来：不认识的、重复的丢掉，名称总在。
pub fn parse(labels: &[String]) -> Vec<Field> {
    let mut out = Vec::new();
    for label in labels {
        if let Some(field) = Field::from_label(label) {
            if !out.contains(&field) {
                out.push(field);
            }
        }
    }
    // 名称总在最左边。
    out.retain(|field| *field != Field::Name);
    out.insert(0, Field::Name);
    out
}

pub fn labels(fields: &[Field]) -> Vec<String> {
    fields.iter().map(|field| field.label().to_string()).collect()
}

/// 勾选/取消一列。名称不能去掉；新勾上的放到最后。
pub fn toggle(fields: &mut Vec<Field>, field: Field) {
    if field == Field::Name {
        return;
    }
    if let Some(at) = fields.iter().position(|item| *item == field) {
        fields.remove(at);
    } else {
        fields.push(field);
    }
}

/// 把一列往前（`delta` < 0）或往后挪一格；到头了就不动。
/// 名称固定在最左边，不参与挪动。
pub fn shift(fields: &mut [Field], field: Field, delta: isize) {
    if field == Field::Name {
        return;
    }
    let Some(at) = fields.iter().position(|item| *item == field) else {
        return;
    };
    let to = at as isize + delta;
    if to < 0 || to >= fields.len() as isize || fields[to as usize] == Field::Name {
        return;
    }
    fields.swap(at, to as usize);
}

/// 名称以外的列能不能再往前 / 往后挪。
pub fn can_shift(fields: &[Field], field: Field, delta: isize) -> bool {
    let mut probe = fields.to_vec();
    shift(&mut probe, field, delta);
    probe != fields
}

/// 拖动表头时，指针在 `x` 处松开应该插到第几个空位：
/// `cells` 是看得见的非名称列的左右边界，空位 0 在第一列前，`cells.len()` 在最后一列后。
pub fn drop_slot(cells: &[(f32, f32)], x: f32) -> usize {
    cells.iter().filter(|(left, right)| (left + right) * 0.5 < x).count()
}

/// 把 `field` 挪到看得见的列 `visible` 里的第 `slot` 个空位（见 [`drop_slot`]）。
/// 窄窗口藏起来的列保持原来的相对顺序；名称仍在最左边。返回是否真的变了。
pub fn move_to_slot(fields: &mut Vec<Field>, field: Field, visible: &[Field], slot: usize) -> bool {
    if field == Field::Name || !fields.contains(&field) {
        return false;
    }
    let before = fields.clone();
    let mut slot = slot.min(visible.len());
    if let Some(at) = visible.iter().position(|item| *item == field) {
        if slot > at {
            slot -= 1;
        }
    }
    let others: Vec<Field> = visible.iter().copied().filter(|item| *item != field && *item != Field::Name).collect();
    fields.retain(|item| *item != field);
    let at = match others.get(slot) {
        Some(anchor) => fields.iter().position(|item| item == anchor).unwrap_or(fields.len()),
        None => match others.last() {
            Some(last) => fields.iter().position(|item| item == last).map(|at| at + 1).unwrap_or(fields.len()),
            None => fields.iter().position(|item| *item == Field::Name).map(|at| at + 1).unwrap_or(0),
        },
    };
    fields.insert(at, field);
    *fields != before
}

/// F7 临时藏起其他列，再按一次恢复。
pub fn f7(hidden: bool) -> bool {
    !hidden
}

/// 名称列至少留多宽（随字号缩放）。
pub fn name_min(body: f32) -> f32 {
    250.0 * (body / 15.0).clamp(0.8, 1.6)
}

/// 窄的时候从后往前藏列，名称始终留下：按顺序放，放不下的这一列和后面的都藏起来。
/// 返回名称以外真正显示的列（保持用户的顺序）。
pub fn fit(fields: &[Field], width: f32, body: f32, widths: impl Fn(Field) -> f32, name_only: bool) -> Vec<Field> {
    if name_only {
        return Vec::new();
    }
    let room = width - name_min(body);
    let mut used = 0.0;
    let mut out = Vec::new();
    for field in fields.iter().copied().filter(|field| *field != Field::Name) {
        let w = widths(field);
        if used + w > room {
            break;
        }
        used += w;
        out.push(field);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn w(field: Field) -> f32 {
        field.width(15.0, 108.0, 132.0)
    }

    #[test]
    fn narrow_lists_drop_date_then_size_and_f7_hides_both() {
        let fields = old_default_fields();
        assert_eq!(fit(&fields, 800.0, 15.0, w, false), [Field::Size, Field::Modified]);
        assert_eq!(fit(&fields, 400.0, 15.0, w, false), [Field::Size]);
        assert!(fit(&fields, 200.0, 15.0, w, false).is_empty());
        assert!(fit(&fields, 800.0, 15.0, w, true).is_empty());
        assert!(f7(false));
        assert!(!f7(true));
    }

    #[test]
    fn fields_toggle_and_reorder_but_name_stays() {
        let mut fields = old_default_fields();
        toggle(&mut fields, Field::Name);
        assert!(fields.contains(&Field::Name));
        toggle(&mut fields, Field::Owner);
        assert_eq!(fields.last(), Some(&Field::Owner));
        shift(&mut fields, Field::Owner, -1);
        assert_eq!(fields, [Field::Name, Field::Size, Field::Owner, Field::Modified]);
        shift(&mut fields, Field::Name, 1);
        shift(&mut fields, Field::Size, -1);
        assert_eq!(fields[0], Field::Name, "名称固定在最左边");
        assert!(!can_shift(&fields, Field::Size, -1));
        assert!(can_shift(&fields, Field::Size, 1));
        toggle(&mut fields, Field::Size);
        assert_eq!(fields, [Field::Name, Field::Owner, Field::Modified]);
        assert_eq!(fit(&fields, 2000.0, 15.0, w, false), [Field::Owner, Field::Modified]);
        assert_eq!(parse(&["大小".to_string(), "名称".to_string()]), [Field::Name, Field::Size]);
    }

    #[test]
    fn stored_labels_round_trip_and_unknown_ones_are_dropped() {
        let stored = vec!["大小".to_string(), "扩展名".to_string(), "大小".to_string(), "乱写".to_string()];
        let fields = parse(&stored);
        assert_eq!(fields, [Field::Name, Field::Size, Field::Kind]);
        assert_eq!(parse(&labels(&fields)), fields);
        for field in Field::ALL {
            assert_eq!(Field::from_label(field.label()), Some(field));
        }
    }

    #[test]
    fn untouched_old_defaults_migrate_to_onecommander_columns() {
        assert_eq!(migrate(old_default_fields()), default_fields());
        let custom = vec![Field::Name, Field::Modified, Field::Size];
        assert_eq!(migrate(custom.clone()), custom, "用户自己排过的列不动");
        assert_eq!(default_fields()[0], Field::Name);
        assert!(default_fields().contains(&Field::Age));
        // 默认列在常见的半屏宽度里都放得下。
        assert_eq!(fit(&default_fields(), 950.0, 14.0, |f| f.width(14.0, 100.0, 124.0), false).len(), 5);
    }

    #[test]
    fn wide_custom_layout_drops_from_the_end_first() {
        let fields = vec![Field::Name, Field::Kind, Field::Size, Field::Path];
        let shown = fit(&fields, 600.0, 15.0, w, false);
        assert_eq!(shown, [Field::Kind, Field::Size]);
    }

    #[test]
    fn dragging_a_header_moves_it_to_the_drop_slot() {
        let cells = [(100.0, 200.0), (200.0, 300.0), (300.0, 400.0)];
        assert_eq!(drop_slot(&cells, 50.0), 0);
        assert_eq!(drop_slot(&cells, 160.0), 1);
        assert_eq!(drop_slot(&cells, 260.0), 2);
        assert_eq!(drop_slot(&cells, 999.0), 3);

        let all = vec![Field::Name, Field::Size, Field::Modified, Field::Kind, Field::Perms];
        let visible = [Field::Size, Field::Modified, Field::Kind];
        // 大小拖到最后（类型之后），藏着的权限仍排在最后。
        let mut fields = all.clone();
        assert!(move_to_slot(&mut fields, Field::Size, &visible, 3));
        assert_eq!(fields, [Field::Name, Field::Modified, Field::Kind, Field::Size, Field::Perms]);
        // 类型拖到最前，名称仍在第一。
        let mut fields = all.clone();
        assert!(move_to_slot(&mut fields, Field::Kind, &visible, 0));
        assert_eq!(fields, [Field::Name, Field::Kind, Field::Size, Field::Modified, Field::Perms]);
        // 落在自己两边的空位不算改动。
        let mut fields = all.clone();
        assert!(!move_to_slot(&mut fields, Field::Modified, &visible, 1));
        assert!(!move_to_slot(&mut fields, Field::Modified, &visible, 2));
        assert_eq!(fields, all);
        // 名称拖不动。
        assert!(!move_to_slot(&mut fields, Field::Name, &visible, 3));
        assert_eq!(fields[0], Field::Name);
    }
}
