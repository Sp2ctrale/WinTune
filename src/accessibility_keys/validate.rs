use super::{AkId, AkValue, DURATIONS};

/// Why a wanted value is refused before anything is written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AkRule {
    WrongShape,
    OutOfRange { min: u32, max: u32 },
    NotAChoice,
}

/// `Number` for the numeric rows, `Flag` for the rest.
pub fn check_shape(id: AkId, value: &AkValue) -> Option<AkRule> {
    let right = match value {
        AkValue::Number(_) => id.is_number(),
        AkValue::Flag(_) => !id.is_number(),
    };
    (!right).then_some(AkRule::WrongShape)
}

/// The shape, then the range or the list of the row.
pub fn check_value(id: AkId, value: &AkValue) -> Option<AkRule> {
    if let Some(rule) = check_shape(id, value) {
        return Some(rule);
    }
    let AkValue::Number(n) = *value else {
        return None;
    };
    let range =
        |min: u32, max: u32| (n < min || n > max).then_some(AkRule::OutOfRange { min, max });
    match id {
        AkId::MouseSpeed => range(10, 360),
        AkId::MouseAcceleration => range(1000, 5000),
        AkId::NotificationTime => {
            range(1, 300).or_else(|| (!DURATIONS.contains(&n)).then_some(AkRule::NotAChoice))
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ranges_at_their_edges() {
        let speed = |n| check_value(AkId::MouseSpeed, &AkValue::Number(n));
        let out = Some(AkRule::OutOfRange { min: 10, max: 360 });
        assert_eq!(speed(9), out);
        assert_eq!(speed(10), None);
        assert_eq!(speed(360), None);
        assert_eq!(speed(361), out);

        let accel = |n| check_value(AkId::MouseAcceleration, &AkValue::Number(n));
        let out = Some(AkRule::OutOfRange {
            min: 1000,
            max: 5000,
        });
        assert_eq!(accel(999), out);
        assert_eq!(accel(1000), None);
        assert_eq!(accel(5000), None);
        assert_eq!(accel(5001), out);

        let time = |n| check_value(AkId::NotificationTime, &AkValue::Number(n));
        let out = Some(AkRule::OutOfRange { min: 1, max: 300 });
        assert_eq!(time(0), out);
        assert_eq!(time(1), Some(AkRule::NotAChoice));
        assert_eq!(time(4), Some(AkRule::NotAChoice));
        assert_eq!(time(5), None);
        assert_eq!(time(6), Some(AkRule::NotAChoice));
        assert_eq!(time(300), None);
        assert_eq!(time(301), out);
    }

    #[test]
    fn the_wrong_shape_is_refused() {
        assert_eq!(
            check_value(AkId::StickyKeys, &AkValue::Number(1)),
            Some(AkRule::WrongShape)
        );
        assert_eq!(
            check_shape(AkId::MouseSpeed, &AkValue::Flag(true)),
            Some(AkRule::WrongShape)
        );
        assert_eq!(check_shape(AkId::MouseSpeed, &AkValue::Number(9999)), None);
        for id in AkId::ALL.into_iter().filter(|i| !i.is_number()) {
            assert_eq!(check_value(id, &AkValue::Flag(true)), None, "{id:?}");
            assert_eq!(check_value(id, &AkValue::Flag(false)), None, "{id:?}");
        }
    }
}
