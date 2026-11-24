//! Python datetime 序列化控制流。
//! Control flow for Python datetime serialization.
//!
//! Rust 唯一决定 ISO、时间戳和反向转换入口；宿主只执行既有
//! `datetime` 协议。该边界保留 Python 的宽 ISO 语法、时区、
//! fold、平台时间戳范围、子类分派和原始异常身份。
//! Rust alone decides the ISO, timestamp, and reverse-conversion entries. The host only
//! executes the existing `datetime` protocols. This boundary preserves Python's broad ISO
//! grammar, time zones, fold behavior, platform timestamp range, subclass dispatch, and
//! original exception identity.

/// Python `datetime` 协议边界。
/// Python `datetime` protocol boundary.
pub trait PythonDateTimeRuntime<Input> {
    /// 宿主错误。
    /// Host error.
    type Error;

    /// `datetime.isoformat()` 的原始返回值。
    /// Original return value of `datetime.isoformat()`.
    type IsoText;

    /// `datetime.timestamp()` 的原始返回值。
    /// Original return value of `datetime.timestamp()`.
    type Timestamp;

    /// 反序列化得到的原始 `datetime` 对象。
    /// Original deserialized `datetime` object.
    type DateTime;

    /// 执行 `dt.isoformat()`。
    /// Execute `dt.isoformat()`.
    fn isoformat(&mut self, value: &Input) -> Result<Self::IsoText, Self::Error>;

    /// 执行 `datetime.fromisoformat(value)`。
    /// Execute `datetime.fromisoformat(value)`.
    fn from_isoformat(&mut self, value: &Input) -> Result<Self::DateTime, Self::Error>;

    /// 执行 `dt.timestamp()`。
    /// Execute `dt.timestamp()`.
    fn timestamp(&mut self, value: &Input) -> Result<Self::Timestamp, Self::Error>;

    /// 执行 `datetime.fromtimestamp(value, tz=UTC)`。
    /// Execute `datetime.fromtimestamp(value, tz=UTC)`.
    fn from_timestamp_utc(&mut self, value: &Input) -> Result<Self::DateTime, Self::Error>;
}

/// 按既有 Python 表达式序列化 ISO 日期时间。
/// Serialize an ISO datetime with the existing Python expression.
pub fn serialize_datetime<Input, Runtime>(
    runtime: &mut Runtime,
    value: &Input,
) -> Result<Runtime::IsoText, Runtime::Error>
where
    Runtime: PythonDateTimeRuntime<Input>,
{
    runtime.isoformat(value)
}

/// 按既有 Python 表达式反序列化 ISO 日期时间。
/// Deserialize an ISO datetime with the existing Python expression.
pub fn deserialize_datetime<Input, Runtime>(
    runtime: &mut Runtime,
    value: &Input,
) -> Result<Runtime::DateTime, Runtime::Error>
where
    Runtime: PythonDateTimeRuntime<Input>,
{
    runtime.from_isoformat(value)
}

/// 按既有 Python 表达式序列化 Unix 时间戳。
/// Serialize a Unix timestamp with the existing Python expression.
pub fn serialize_timestamp<Input, Runtime>(
    runtime: &mut Runtime,
    value: &Input,
) -> Result<Runtime::Timestamp, Runtime::Error>
where
    Runtime: PythonDateTimeRuntime<Input>,
{
    runtime.timestamp(value)
}

/// 按既有 Python 表达式从 UTC Unix 时间戳反序列化。
/// Deserialize a UTC Unix timestamp with the existing Python expression.
pub fn deserialize_timestamp<Input, Runtime>(
    runtime: &mut Runtime,
    value: &Input,
) -> Result<Runtime::DateTime, Runtime::Error>
where
    Runtime: PythonDateTimeRuntime<Input>,
{
    runtime.from_timestamp_utc(value)
}

/// Python `datetime` 与 `date` 工具协议边界。
/// Protocol boundary for Python `datetime` and `date` utilities.
pub trait PythonTimeRuntime {
    /// 宿主错误。
    /// Host error.
    type Error;

    /// 宿主输入对象。
    /// Host input object.
    type Input;

    /// `datetime.now()` 的原始返回值。
    /// Original return value of `datetime.now()`.
    type DateTime;

    /// `date.today()` 的原始返回值。
    /// Original return value of `date.today()`.
    type Date;

    /// `strftime` 或 `strptime` 的原始返回值。
    /// Original return value of `strftime` or `strptime`.
    type Text;

    /// 执行 `datetime.now()`。
    /// Execute `datetime.now()`.
    fn now(&mut self) -> Result<Self::DateTime, Self::Error>;

    /// 执行 `date.today()`。
    /// Execute `date.today()`.
    fn today(&mut self) -> Result<Self::Date, Self::Error>;

    /// 执行 `value.strftime(pattern)`。
    /// Execute `value.strftime(pattern)`.
    fn strftime(
        &mut self,
        value: &Self::Input,
        pattern: &Self::Input,
    ) -> Result<Self::Text, Self::Error>;

    /// 执行 `datetime.strptime(value, pattern)`。
    /// Execute `datetime.strptime(value, pattern)`.
    fn strptime(
        &mut self,
        value: &Self::Input,
        pattern: &Self::Input,
    ) -> Result<Self::Text, Self::Error>;
}

/// 按既有 Python 表达式读取当前本地日期时间。
/// Read the current local datetime with the existing Python expression.
pub fn now<Runtime>(runtime: &mut Runtime) -> Result<Runtime::DateTime, Runtime::Error>
where
    Runtime: PythonTimeRuntime,
{
    runtime.now()
}

/// 按既有 Python 表达式读取当前本地日期。
/// Read the current local date with the existing Python expression.
pub fn today<Runtime>(runtime: &mut Runtime) -> Result<Runtime::Date, Runtime::Error>
where
    Runtime: PythonTimeRuntime,
{
    runtime.today()
}

/// 按既有 Python 表达式格式化日期时间。
/// Format a datetime with the existing Python expression.
pub fn format_datetime<Runtime>(
    runtime: &mut Runtime,
    value: &Runtime::Input,
    pattern: &Runtime::Input,
) -> Result<Runtime::Text, Runtime::Error>
where
    Runtime: PythonTimeRuntime,
{
    runtime.strftime(value, pattern)
}

/// 按既有 Python 表达式解析日期时间。
/// Parse a datetime with the existing Python expression.
pub fn parse_datetime<Runtime>(
    runtime: &mut Runtime,
    value: &Runtime::Input,
    pattern: &Runtime::Input,
) -> Result<Runtime::Text, Runtime::Error>
where
    Runtime: PythonTimeRuntime,
{
    runtime.strptime(value, pattern)
}

#[cfg(test)]
mod tests {
    use super::{
        deserialize_datetime, deserialize_timestamp, serialize_datetime, serialize_timestamp,
    };

    #[derive(Debug, Eq, PartialEq)]
    enum Call {
        Isoformat,
        FromIsoformat,
        Timestamp,
        FromTimestampUtc,
    }

    #[derive(Default)]
    struct Runtime {
        calls: Vec<Call>,
    }

    impl super::PythonDateTimeRuntime<i32> for Runtime {
        type Error = &'static str;
        type IsoText = &'static str;
        type Timestamp = &'static str;
        type DateTime = &'static str;

        fn isoformat(&mut self, _value: &i32) -> Result<Self::IsoText, Self::Error> {
            self.calls.push(Call::Isoformat);
            Ok("iso")
        }

        fn from_isoformat(&mut self, _value: &i32) -> Result<Self::DateTime, Self::Error> {
            self.calls.push(Call::FromIsoformat);
            Ok("parsed")
        }

        fn timestamp(&mut self, _value: &i32) -> Result<Self::Timestamp, Self::Error> {
            self.calls.push(Call::Timestamp);
            Ok("timestamp")
        }

        fn from_timestamp_utc(&mut self, _value: &i32) -> Result<Self::DateTime, Self::Error> {
            self.calls.push(Call::FromTimestampUtc);
            Ok("timestamp-datetime")
        }
    }

    #[test]
    fn each_entry_selects_only_its_protocol_operation() {
        let mut runtime = Runtime::default();
        assert_eq!(serialize_datetime(&mut runtime, &1), Ok("iso"));
        assert_eq!(deserialize_datetime(&mut runtime, &2), Ok("parsed"));
        assert_eq!(serialize_timestamp(&mut runtime, &3), Ok("timestamp"));
        assert_eq!(
            deserialize_timestamp(&mut runtime, &4),
            Ok("timestamp-datetime")
        );
        assert_eq!(
            runtime.calls,
            vec![
                Call::Isoformat,
                Call::FromIsoformat,
                Call::Timestamp,
                Call::FromTimestampUtc,
            ]
        );
    }

    #[test]
    fn protocol_errors_propagate_without_fallback() {
        struct FailingRuntime;

        impl super::PythonDateTimeRuntime<()> for FailingRuntime {
            type Error = &'static str;
            type IsoText = ();
            type Timestamp = ();
            type DateTime = ();

            fn isoformat(&mut self, _value: &()) -> Result<(), Self::Error> {
                Err("iso failed")
            }

            fn from_isoformat(&mut self, _value: &()) -> Result<(), Self::Error> {
                Err("parse failed")
            }

            fn timestamp(&mut self, _value: &()) -> Result<(), Self::Error> {
                Err("timestamp failed")
            }

            fn from_timestamp_utc(&mut self, _value: &()) -> Result<(), Self::Error> {
                Err("fromtimestamp failed")
            }
        }

        let mut runtime = FailingRuntime;
        assert_eq!(serialize_datetime(&mut runtime, &()), Err("iso failed"));
        assert_eq!(deserialize_datetime(&mut runtime, &()), Err("parse failed"));
        assert_eq!(
            serialize_timestamp(&mut runtime, &()),
            Err("timestamp failed")
        );
        assert_eq!(
            deserialize_timestamp(&mut runtime, &()),
            Err("fromtimestamp failed")
        );
    }

    #[derive(Debug, Eq, PartialEq)]
    enum TimeCall {
        Now,
        Today,
        Strftime,
        Strptime,
    }

    #[derive(Default)]
    struct TimeRuntime {
        calls: Vec<TimeCall>,
    }

    impl super::PythonTimeRuntime for TimeRuntime {
        type Error = &'static str;
        type Input = u32;
        type DateTime = &'static str;
        type Date = &'static str;
        type Text = &'static str;

        fn now(&mut self) -> Result<Self::DateTime, Self::Error> {
            self.calls.push(TimeCall::Now);
            Ok("now")
        }

        fn today(&mut self) -> Result<Self::Date, Self::Error> {
            self.calls.push(TimeCall::Today);
            Ok("today")
        }

        fn strftime(&mut self, _value: &u32, _pattern: &u32) -> Result<Self::Text, Self::Error> {
            self.calls.push(TimeCall::Strftime);
            Ok("formatted")
        }

        fn strptime(&mut self, _value: &u32, _pattern: &u32) -> Result<Self::Text, Self::Error> {
            self.calls.push(TimeCall::Strptime);
            Ok("parsed")
        }
    }

    #[test]
    fn time_entries_select_only_their_protocol_operations() {
        let mut runtime = TimeRuntime::default();
        assert_eq!(super::now(&mut runtime), Ok("now"));
        assert_eq!(super::today(&mut runtime), Ok("today"));
        assert_eq!(
            super::format_datetime(&mut runtime, &1, &2),
            Ok("formatted")
        );
        assert_eq!(super::parse_datetime(&mut runtime, &3, &4), Ok("parsed"));
        assert_eq!(
            runtime.calls,
            vec![
                TimeCall::Now,
                TimeCall::Today,
                TimeCall::Strftime,
                TimeCall::Strptime,
            ]
        );
    }
}
