//! 宿主时长换算。 / Host duration conversions.
//!
//! Rust owns the seconds, minutes and hours conversion decisions. The host supplies the
//! concrete `total_seconds` method and numeric division protocol without narrowing arbitrary
//! host values to `f64`.

/// 宿主时长运算协议。 / Host protocol for duration operations.
pub trait HostDurationRuntime<T> {
    /// 宿主协议错误。 / Host protocol error.
    type Error;

    /// 调用时长的 `total_seconds` 方法。 / Invoke the duration's `total_seconds` method.
    fn total_seconds(&mut self, duration: &T) -> Result<T, Self::Error>;

    /// 按宿主真除法除以整数。 / Divide through the host true-division protocol.
    fn divide_by(&mut self, value: &T, divisor: u32) -> Result<T, Self::Error>;
}

fn scaled_total_seconds<T, R>(duration: &T, divisor: u32, runtime: &mut R) -> Result<T, R::Error>
where
    R: HostDurationRuntime<T>,
{
    let total_seconds = runtime.total_seconds(duration)?;
    runtime.divide_by(&total_seconds, divisor)
}

/// 返回总秒数。 / Return total seconds.
pub fn total_seconds<T, R>(duration: &T, runtime: &mut R) -> Result<T, R::Error>
where
    R: HostDurationRuntime<T>,
{
    runtime.total_seconds(duration)
}

/// 将总秒数换算为分钟。 / Convert total seconds to minutes.
pub fn total_minutes<T, R>(duration: &T, runtime: &mut R) -> Result<T, R::Error>
where
    R: HostDurationRuntime<T>,
{
    scaled_total_seconds(duration, 60, runtime)
}

/// 将总秒数换算为小时。 / Convert total seconds to hours.
pub fn total_hours<T, R>(duration: &T, runtime: &mut R) -> Result<T, R::Error>
where
    R: HostDurationRuntime<T>,
{
    scaled_total_seconds(duration, 3_600, runtime)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct Runtime {
        events: Vec<String>,
        seconds: i32,
    }

    impl HostDurationRuntime<i32> for Runtime {
        type Error = &'static str;

        fn total_seconds(&mut self, duration: &i32) -> Result<i32, Self::Error> {
            self.events.push(format!("total_seconds:{duration}"));
            Ok(self.seconds)
        }

        fn divide_by(&mut self, value: &i32, divisor: u32) -> Result<i32, Self::Error> {
            self.events.push(format!("divide:{value}:{divisor}"));
            Ok(value / i32::try_from(divisor).map_err(|_| "divisor overflow")?)
        }
    }

    #[test]
    fn total_seconds_reads_the_host_once() {
        let mut runtime = Runtime {
            seconds: 7_200,
            ..Runtime::default()
        };

        assert_eq!(total_seconds(&19, &mut runtime), Ok(7_200));
        assert_eq!(runtime.events, ["total_seconds:19"]);
    }

    #[test]
    fn minutes_read_seconds_before_dividing_by_sixty() {
        let mut runtime = Runtime {
            seconds: 7_200,
            ..Runtime::default()
        };

        assert_eq!(total_minutes(&19, &mut runtime), Ok(120));
        assert_eq!(runtime.events, ["total_seconds:19", "divide:7200:60"]);
    }

    #[test]
    fn hours_read_seconds_before_dividing_by_thirty_six_hundred() {
        let mut runtime = Runtime {
            seconds: 7_200,
            ..Runtime::default()
        };

        assert_eq!(total_hours(&19, &mut runtime), Ok(2));
        assert_eq!(runtime.events, ["total_seconds:19", "divide:7200:3600"]);
    }
}
