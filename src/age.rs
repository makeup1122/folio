use std::time::{Duration, SystemTime};

/// 距最后修改的时间，0 是刚刚改过，1 是一年或更久。和体积热度不是同一个函数。
pub fn heat(modified: SystemTime, now: SystemTime) -> f32 {
    let age = now.duration_since(modified).unwrap_or(Duration::ZERO);
    (age.as_secs_f32() / (365.0 * 24.0 * 3600.0)).clamp(0.0, 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::size_heat;

    #[test]
    fn age_heat_is_not_size_heat() {
        let now = SystemTime::UNIX_EPOCH + Duration::from_secs(2_000_000_000);
        let recent = now - Duration::from_secs(30);
        let old = now - Duration::from_secs(400 * 24 * 3600);
        assert!(heat(recent, now) < 0.01);
        assert!(heat(old, now) > 0.99);
        assert!(size_heat(10_000_000_000) > 0.9);
        assert!(heat(recent, now) < size_heat(10_000_000_000));
        assert_ne!(heat(old, now), size_heat(1024));
    }
}
