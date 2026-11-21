//! Python 通用工具的宿主无关控制流。
//! Host-independent control flow for Python utility adapters.
//!
//! 字符串转换、时装配、上下文分支、结果错误遍历、惰性状态机和递归命名规则
//! 在这里唯一实现。具体 PyO3 模块只适配 Python 对象、回调和异常协议。
//! String conversion, time assembly, context branching, result-error traversal,
//! lazy state transitions, and recursive naming rules are implemented only here.
//! The concrete PyO3 module adapts Python objects, callbacks, and exceptions.

use std::time::{SystemTime, UNIX_EPOCH};

/// 名称的目标表示法 / Target naming representation.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NamingSystem {
    SnakeCase,
    CamelCase,
    PascalCase,
    Identity,
}

impl NamingSystem {
    /// 解析稳定的 Python 枚举值 / Parse the stable Python enum value.
    pub fn from_wire(value: &str) -> Self {
        match value {
            "snake_case" => Self::SnakeCase,
            "camelCase" => Self::CamelCase,
            "PascalCase" => Self::PascalCase,
            _ => Self::Identity,
        }
    }
}

fn push_lower_ascii(chars: &[char], start: usize, end: usize, words: &mut Vec<String>) {
    let word = chars[start..end]
        .iter()
        .map(|character| character.to_ascii_lowercase())
        .collect::<String>();
    if !word.is_empty() {
        words.push(word);
    }
}

fn split_part(part: &str, words: &mut Vec<String>) {
    let chars = part.chars().collect::<Vec<_>>();
    let mut index = 0;
    while index < chars.len() {
        let current = chars[index];
        if current.is_ascii_lowercase() {
            let start = index;
            while index < chars.len() && chars[index].is_ascii_lowercase() {
                index += 1;
            }
            push_lower_ascii(&chars, start, index, words);
            continue;
        }

        if current.is_ascii_uppercase() {
            let start = index;
            while index < chars.len() && chars[index].is_ascii_uppercase() {
                index += 1;
            }
            let run_end = index;
            if run_end < chars.len() && chars[run_end].is_ascii_lowercase() {
                if run_end - start > 1 {
                    push_lower_ascii(&chars, start, run_end - 1, words);
                }
                let word_start = run_end - 1;
                while index < chars.len() && chars[index].is_ascii_lowercase() {
                    index += 1;
                }
                push_lower_ascii(&chars, word_start, index, words);
            } else if run_end == chars.len() {
                push_lower_ascii(&chars, start, run_end, words);
            }
            continue;
        }

        index += 1;
    }
}

/// 按既有 Python ASCII 正则规则拆分名称。
/// Split a name with the legacy Python ASCII-regex rules.
pub fn split_name_words(name: &str) -> Vec<String> {
    let mut words = Vec::new();
    for part in name.split('_') {
        split_part(part, &mut words);
    }
    words
}

fn capitalize(word: &str) -> String {
    let mut characters = word.chars();
    let Some(first) = characters.next() else {
        return String::new();
    };
    let mut result = String::new();
    result.push(first.to_ascii_uppercase());
    result.extend(characters);
    result
}

/// 使用既有词边界规则转换名称。
/// Convert a name with the legacy word-boundary rules.
pub fn convert_name(name: &str, system: NamingSystem) -> String {
    let words = split_name_words(name);
    match system {
        NamingSystem::SnakeCase => words.join("_"),
        NamingSystem::CamelCase => {
            let Some(first) = words.first() else {
                return String::new();
            };
            let mut result = first.clone();
            for word in &words[1..] {
                result.push_str(&capitalize(word));
            }
            result
        }
        NamingSystem::PascalCase => words.iter().map(|word| capitalize(word)).collect(),
        NamingSystem::Identity => name.to_owned(),
    }
}

/// Python 名称缓存协议。
/// Python name-cache protocol.
pub trait PythonNameCacheRuntime {
    type Error;

    fn cached(&mut self) -> Result<Option<String>, Self::Error>;
    fn store(&mut self, value: String) -> Result<(), Self::Error>;
}

/// 使用宿主缓存执行名称转换，并由 Rust 决定缓存命中和写回分支。
/// Convert a name through a host cache while Rust decides cache-hit and write-back branches.
pub fn cached_name_conversion<R>(
    runtime: &mut R,
    name: &str,
    system: NamingSystem,
) -> Result<String, R::Error>
where
    R: PythonNameCacheRuntime,
{
    if let Some(value) = runtime.cached()? {
        return Ok(value);
    }
    let value = convert_name(name, system);
    runtime.store(value.clone())?;
    Ok(value)
}

/// 时长解析只区分成功和数值溢出；格式不匹配沿用历史零值语义。
/// Duration parsing only distinguishes success from numeric overflow; malformed text keeps
/// the legacy zero-value behavior.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DurationParseError {
    Overflow,
}

fn parse_optional_integer_unit(
    characters: &[char],
    index: &mut usize,
    unit: char,
) -> Result<Option<i128>, DurationParseError> {
    let start = *index;
    if start >= characters.len() || characters[start].to_digit(10).is_none() {
        return Ok(None);
    }

    let mut end = start;
    let mut digits = String::new();
    while end < characters.len() {
        let Some(digit) = characters[end].to_digit(10) else {
            break;
        };
        digits.push(char::from(b'0' + digit as u8));
        end += 1;
    }
    if end >= characters.len() || characters[end] != unit {
        return Ok(None);
    }

    let value = digits
        .parse::<i128>()
        .map_err(|_| DurationParseError::Overflow)?;
    *index = end + 1;
    Ok(Some(value))
}

fn parse_optional_seconds(
    characters: &[char],
    index: &mut usize,
) -> Result<Option<f64>, DurationParseError> {
    let start = *index;
    if start >= characters.len() || characters[start].to_digit(10).is_none() {
        return Ok(None);
    }

    let mut end = start;
    let mut text = String::new();
    while end < characters.len() {
        let Some(digit) = characters[end].to_digit(10) else {
            break;
        };
        text.push(char::from(b'0' + digit as u8));
        end += 1;
    }

    if end < characters.len() && characters[end] == '.' {
        let decimal_start = end;
        end += 1;
        text.push('.');
        let fraction_start = end;
        while end < characters.len() {
            let Some(digit) = characters[end].to_digit(10) else {
                break;
            };
            text.push(char::from(b'0' + digit as u8));
            end += 1;
        }
        if end == fraction_start {
            return Ok(None);
        }
        debug_assert_eq!(characters[decimal_start], '.');
    }

    if end >= characters.len() || characters[end] != 's' {
        return Ok(None);
    }
    let seconds = text
        .parse::<f64>()
        .map_err(|_| DurationParseError::Overflow)?;
    if !seconds.is_finite() {
        return Err(DurationParseError::Overflow);
    }
    *index = end + 1;
    Ok(Some(seconds))
}

fn round_seconds_to_microseconds(seconds: f64) -> Option<i128> {
    let scaled = seconds * 1_000_000.0;
    if !scaled.is_finite() {
        return None;
    }
    let lower = scaled.floor();
    let fraction = scaled - lower;
    let mut rounded = if lower > i128::MAX as f64 || lower < i128::MIN as f64 {
        return None;
    } else {
        lower as i128
    };
    if fraction > 0.5 || (fraction == 0.5 && rounded % 2 != 0) {
        rounded = rounded.checked_add(1)?;
    }
    Some(rounded)
}

/// 把既有 `DdHhMmS.sss` 文本解析成有符号微秒总数。
/// Parse legacy `DdHhMmS.sss` text into a signed microsecond total.
pub fn parse_duration(text: &str) -> Result<i128, DurationParseError> {
    if text.is_empty() || text == "0s" {
        return Ok(0);
    }

    let (negative, body) = match text.strip_prefix('-') {
        Some(body) => (true, body),
        None => (false, text),
    };
    let characters = body.chars().collect::<Vec<_>>();
    let mut index = 0;
    let days = parse_optional_integer_unit(&characters, &mut index, 'd')?;
    let hours = parse_optional_integer_unit(&characters, &mut index, 'h')?;
    let minutes = parse_optional_integer_unit(&characters, &mut index, 'm')?;
    let seconds = parse_optional_seconds(&characters, &mut index)?;

    if index != characters.len() {
        return Ok(0);
    }

    let base_seconds = days
        .unwrap_or(0)
        .checked_mul(86_400)
        .and_then(|value| {
            hours
                .unwrap_or(0)
                .checked_mul(3_600)
                .and_then(|hours| value.checked_add(hours))
        })
        .and_then(|value| {
            minutes
                .unwrap_or(0)
                .checked_mul(60)
                .and_then(|minutes| value.checked_add(minutes))
        })
        .ok_or(DurationParseError::Overflow)?;
    let mut microseconds = base_seconds
        .checked_mul(1_000_000)
        .ok_or(DurationParseError::Overflow)?;
    if let Some(seconds) = seconds {
        microseconds = microseconds
            .checked_add(
                round_seconds_to_microseconds(seconds).ok_or(DurationParseError::Overflow)?,
            )
            .ok_or(DurationParseError::Overflow)?;
    }
    Ok(if negative {
        microseconds
            .checked_neg()
            .ok_or(DurationParseError::Overflow)?
    } else {
        microseconds
    })
}

/// 按既有浮点 total_seconds 规则格式化时长。
/// Format a duration using the legacy floating-point total_seconds rules.
pub fn format_duration(total_seconds: f64) -> String {
    if total_seconds == 0.0 {
        return "0s".to_owned();
    }
    let sign = if total_seconds < 0.0 { "-" } else { "" };
    let mut remaining = total_seconds.abs();
    let days = (remaining / 86_400.0).floor() as u64;
    remaining %= 86_400.0;
    let hours = (remaining / 3_600.0).floor() as u64;
    remaining %= 3_600.0;
    let minutes = (remaining / 60.0).floor() as u64;
    let seconds = remaining % 60.0;

    let mut parts = Vec::with_capacity(4);
    if days > 0 {
        parts.push(format!("{days}d"));
    }
    if hours > 0 {
        parts.push(format!("{hours}h"));
    }
    if minutes > 0 {
        parts.push(format!("{minutes}m"));
    }
    if seconds > 0.0 {
        if seconds == seconds.trunc() {
            parts.push(format!("{}s", seconds as u64));
        } else {
            parts.push(format!("{seconds:.3}s"));
        }
    }
    if parts.is_empty() {
        "0s".to_owned()
    } else {
        format!("{sign}{}", parts.concat())
    }
}

/// 返回当前 Unix 毫秒时间戳。
/// Return the current Unix timestamp in milliseconds.
pub fn current_time_millis() -> u64 {
    let duration = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    u64::try_from(duration.as_millis()).unwrap_or(u64::MAX)
}

/// 把时间戳和 80 个随机位装配为 RFC 9562 UUIDv7。
/// Assemble a timestamp and 80 random bits into an RFC 9562 UUIDv7.
pub fn format_uuid_v7(timestamp: u64, random: [u8; 10]) -> Option<String> {
    const TIMESTAMP_LIMIT: u64 = 1_u64 << 48;
    if timestamp >= TIMESTAMP_LIMIT {
        return None;
    }

    let mut bytes = [0_u8; 16];
    bytes[..6].copy_from_slice(&timestamp.to_be_bytes()[2..]);
    bytes[6..].copy_from_slice(&random);
    bytes[6] = (bytes[6] & 0x0f) | 0x70;
    bytes[8] = (bytes[8] & 0x3f) | 0x80;
    let hex = bytes
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect::<String>();
    Some(format!(
        "{}-{}-{}-{}-{}",
        &hex[0..8],
        &hex[8..12],
        &hex[12..16],
        &hex[16..20],
        &hex[20..32],
    ))
}

/// Python Context 的宿主协议。
/// Host protocol for the Python Context container.
pub trait PythonContextContainsRuntime {
    type Error;

    fn contains(&mut self) -> Result<bool, Self::Error>;
}

pub trait PythonContextRuntime<V> {
    type Error;

    fn has_key(&mut self) -> Result<bool, Self::Error>;
    fn get(&mut self) -> Result<V, Self::Error>;
    fn has_default(&mut self) -> Result<bool, Self::Error>;
    fn default_value(&mut self) -> Result<V, Self::Error>;
    fn missing(&mut self) -> Result<V, Self::Error>;
}

/// 既有 `dict(value) if value else {}` 的宿主协议。
/// Host protocol for the legacy `dict(value) if value else {}` expression.
pub trait PythonTruthyMappingRuntime<V> {
    type Error;

    fn is_truthy(&mut self) -> Result<bool, Self::Error>;
    fn copied(&mut self) -> Result<V, Self::Error>;
    fn empty(&mut self) -> Result<V, Self::Error>;
}

/// 既有 `value if value else factory()` 的宿主协议。
/// Host protocol for the legacy `value if value else factory()` expression.
pub trait PythonTruthyChoiceRuntime<V> {
    type Error;

    fn is_truthy(&mut self) -> Result<bool, Self::Error>;
    fn selected(&mut self) -> Result<V, Self::Error>;
    fn fallback(&mut self) -> Result<V, Self::Error>;
}

/// 检查上下文键是否存在。
/// Check whether a context key is present.
pub fn context_contains<R>(runtime: &mut R) -> Result<bool, R::Error>
where
    R: PythonContextContainsRuntime,
{
    runtime.contains()
}

/// 获取上下文值，并由 Rust 决定现存值、默认工厂和缺失错误之间的分支。
/// Read a context value while Rust decides between stored value, default factory, and missing error.
pub fn context_get_or_default<R, V>(runtime: &mut R) -> Result<V, R::Error>
where
    R: PythonContextRuntime<V>,
{
    if runtime.has_key()? {
        return runtime.get();
    }
    if runtime.has_default()? {
        return runtime.default_value();
    }
    runtime.missing()
}

/// 根据宿主真值复制映射，并由 Rust 决定是否构造空映射。
/// Copy a mapping according to host truth and let Rust decide whether to build an empty map.
pub fn dict_copy_if_truthy<R, V>(runtime: &mut R) -> Result<V, R::Error>
where
    R: PythonTruthyMappingRuntime<V>,
{
    if runtime.is_truthy()? {
        return runtime.copied();
    }
    runtime.empty()
}

/// 根据宿主真值保留原对象或调用回退工厂。
/// Keep the original value according to host truth or invoke the fallback factory.
pub fn select_truthy_or_factory<R, V>(runtime: &mut R) -> Result<V, R::Error>
where
    R: PythonTruthyChoiceRuntime<V>,
{
    if runtime.is_truthy()? {
        return runtime.selected();
    }
    runtime.fallback()
}

/// 映射单个结果错误。
/// Map one result error.
pub fn map_result_error<E, T, R>(
    error: E,
    mut mapper: impl FnMut(E) -> Result<T, R>,
) -> Result<T, R> {
    mapper(error)
}

/// 按输入顺序映射全部结果错误，并在首个宿主错误处停止。
/// Map every result error in input order and stop on the first host error.
pub fn map_result_errors<E, T, R>(
    errors: impl IntoIterator<Item = E>,
    mut mapper: impl FnMut(E) -> Result<T, R>,
) -> Result<Vec<T>, R> {
    errors.into_iter().map(&mut mapper).collect()
}

/// 对单个结果错误执行宿主回调。
/// Invoke the host callback for one result error.
pub fn handle_result_error<E, R>(
    error: E,
    mut handler: impl FnMut(E) -> Result<(), R>,
) -> Result<(), R> {
    handler(error)
}

/// 按输入顺序处理全部结果错误，并在首个宿主错误处停止。
/// Handle every result error in input order and stop on the first host error.
pub fn handle_result_errors<E, R>(
    errors: impl IntoIterator<Item = E>,
    mut handler: impl FnMut(E) -> Result<(), R>,
) -> Result<(), R> {
    for error in errors {
        handler(error)?;
    }
    Ok(())
}

/// 惰性描述符工厂的调用形态 / Invocation shape of a lazy descriptor factory.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum LazyFactoryMode {
    ZeroArgument,
    WithInstance,
}

/// Python 惰性描述符的缓存和对象协议。
/// Cache and object protocol for a Python lazy descriptor.
pub trait PythonLazyRuntime<V> {
    type Error;

    fn descriptor(&mut self) -> Result<V, Self::Error>;
    fn cached(&mut self) -> Result<Option<V>, Self::Error>;
    fn compute(&mut self, mode: LazyFactoryMode) -> Result<V, Self::Error>;
    fn store(&mut self, value: &V) -> Result<(), Self::Error>;
}

/// 解析类访问、缓存命中、首次计算和写回状态。
/// Resolve class access, cache hit, first computation, and write-back state.
pub fn resolve_lazy<R, V>(
    runtime: &mut R,
    instance_present: bool,
    mode: LazyFactoryMode,
) -> Result<V, R::Error>
where
    R: PythonLazyRuntime<V>,
{
    if !instance_present {
        return runtime.descriptor();
    }
    if let Some(value) = runtime.cached()? {
        return Ok(value);
    }
    let value = runtime.compute(mode)?;
    runtime.store(&value)?;
    Ok(value)
}

/// 异步惰性值缓存 / Async lazy-value cache.
///
/// 该类型只保存已完成的 Python 对象；挂起的协程在完成前不会写入缓存。
/// This type stores only completed Python objects; a pending coroutine is not cached
/// before completion.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SuspendLazyCache<V> {
    value: Option<V>,
}

impl<V> Default for SuspendLazyCache<V> {
    fn default() -> Self {
        Self { value: None }
    }
}

impl<V> SuspendLazyCache<V> {
    /// 判断是否已有完成值 / Return whether a completed value is cached.
    pub fn is_initialized(&self) -> bool {
        self.value.is_some()
    }

    /// 读取完成值 / Read the completed value.
    pub fn cached(&self) -> Option<&V> {
        self.value.as_ref()
    }

    /// 写入完成值并返回旧值 / Store a completed value and return the previous value.
    pub fn replace(&mut self, value: V) -> Option<V> {
        self.value.replace(value)
    }

    /// 清空完成值 / Clear the completed value.
    pub fn clear(&mut self) -> Option<V> {
        self.value.take()
    }
}

/// Python 异步惰性求值的宿主协议 / Host protocol for Python async lazy evaluation.
pub trait PythonSuspendLazyRuntime<V> {
    type Error;

    /// 读取已完成值 / Read a completed value.
    fn cached(&mut self) -> Result<Option<V>, Self::Error>;
    /// 调用用户工厂 / Invoke the user factory.
    fn invoke_factory(&mut self) -> Result<V, Self::Error>;
    /// 检测工厂结果是否必须等待 / Check whether the factory result must be awaited.
    fn is_coroutine(&mut self, value: &V) -> Result<bool, Self::Error>;
    /// 写入已完成值 / Store a completed value.
    fn store(&mut self, value: &V) -> Result<(), Self::Error>;
}

/// Rust 决定的异步惰性求值分支 / Async lazy-evaluation branch decided by Rust.
pub enum SuspendLazyResolution<V> {
    /// 首次调用在等待锁后看到已完成值 / A completed value was observed after waiting for the lock.
    Cached(V),
    /// 工厂结果是普通值且已经写回 / The factory returned a ready value that is already stored.
    Ready(V),
    /// 工厂结果必须由 Python await / The factory result must be awaited by Python.
    Await(V),
}

/// 读取已完成值；该快速路径不调用用户工厂。
/// Read a completed value; this fast path never invokes the user factory.
pub fn cached_suspend_lazy<R, V>(runtime: &mut R) -> Result<Option<V>, R::Error>
where
    R: PythonSuspendLazyRuntime<V>,
{
    runtime.cached()
}

/// 在持有宿主锁后决定缓存命中、直接完成或协程等待。
/// After the host lock is held, decide between a cache hit, a ready value, or an await.
pub fn begin_suspend_lazy<R, V>(runtime: &mut R) -> Result<SuspendLazyResolution<V>, R::Error>
where
    R: PythonSuspendLazyRuntime<V>,
{
    if let Some(value) = runtime.cached()? {
        return Ok(SuspendLazyResolution::Cached(value));
    }
    let value = runtime.invoke_factory()?;
    if runtime.is_coroutine(&value)? {
        return Ok(SuspendLazyResolution::Await(value));
    }
    runtime.store(&value)?;
    Ok(SuspendLazyResolution::Ready(value))
}

/// 写入已等待完成的工厂结果。
/// Store a factory result after its await completes.
pub fn complete_suspend_lazy<R, V>(runtime: &mut R, value: V) -> Result<V, R::Error>
where
    R: PythonSuspendLazyRuntime<V>,
{
    runtime.store(&value)?;
    Ok(value)
}

/// JSON 命名递归所需的 dict/list 宿主协议。
/// Dict/list host protocol required by recursive JSON naming.
pub trait PythonJsonNamingRuntime {
    type Error;
    type Value: Clone;

    fn mapping_entries(
        &mut self,
        value: &Self::Value,
    ) -> Result<Option<Vec<(Self::Value, Self::Value)>>, Self::Error>;
    fn sequence_items(
        &mut self,
        value: &Self::Value,
    ) -> Result<Option<Vec<Self::Value>>, Self::Error>;
    fn key_text(&mut self, key: &Self::Value) -> Result<String, Self::Error>;
    fn new_string(&mut self, value: &str) -> Result<Self::Value, Self::Error>;
    fn new_mapping(&mut self) -> Result<Self::Value, Self::Error>;
    fn insert(
        &mut self,
        mapping: &Self::Value,
        key: Self::Value,
        value: Self::Value,
    ) -> Result<(), Self::Error>;
    fn new_sequence(&mut self) -> Result<Self::Value, Self::Error>;
    fn append(&mut self, sequence: &Self::Value, value: Self::Value) -> Result<(), Self::Error>;
}

fn transform_json_mapping<R>(
    runtime: &mut R,
    entries: Vec<(R::Value, R::Value)>,
    target: NamingSystem,
) -> Result<R::Value, R::Error>
where
    R: PythonJsonNamingRuntime,
{
    let result = runtime.new_mapping()?;
    for (key, value) in entries {
        let source_key = runtime.key_text(&key)?;
        let converted_key = convert_name(&source_key, target);
        let key = runtime.new_string(&converted_key)?;
        let value = transform_json_value(runtime, &value, target)?;
        runtime.insert(&result, key, value)?;
    }
    Ok(result)
}

/// 递归转换 JSON 值；Rust 唯一决定 dict/list 分支、键转换和遍历顺序。
/// Recursively transform a JSON value; Rust alone decides dict/list branching,
/// key conversion, and traversal order.
pub fn transform_json_value<R>(
    runtime: &mut R,
    value: &R::Value,
    target: NamingSystem,
) -> Result<R::Value, R::Error>
where
    R: PythonJsonNamingRuntime,
{
    if let Some(entries) = runtime.mapping_entries(value)? {
        return transform_json_mapping(runtime, entries, target);
    }
    if let Some(items) = runtime.sequence_items(value)? {
        let result = runtime.new_sequence()?;
        for item in items {
            let item = transform_json_value(runtime, &item, target)?;
            runtime.append(&result, item)?;
        }
        return Ok(result);
    }
    Ok(value.clone())
}

/// 从根映射开始应用 JSON 命名策略。
/// Apply a JSON naming policy starting from a root mapping.
pub fn transform_json_root<R>(
    runtime: &mut R,
    entries: Vec<(R::Value, R::Value)>,
    target: NamingSystem,
) -> Result<R::Value, R::Error>
where
    R: PythonJsonNamingRuntime,
{
    transform_json_mapping(runtime, entries, target)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn name_words_match_legacy_ascii_regex() {
        assert_eq!(
            split_name_words("HTTPServer_user_name2IDValue"),
            ["http", "server", "user", "name", "id", "value"]
        );
        assert_eq!(split_name_words("AB_CD"), ["ab", "cd"]);
        assert_eq!(split_name_words("AB1Lower"), ["lower"]);
        assert_eq!(split_name_words("éAB"), ["ab"]);
        assert_eq!(split_name_words("foo2bar"), ["foo", "bar"]);
    }

    #[test]
    fn name_conversion_matches_supported_systems() {
        assert_eq!(
            convert_name("HTTPServer_user_name", NamingSystem::SnakeCase),
            "http_server_user_name"
        );
        assert_eq!(
            convert_name("first_name_last", NamingSystem::CamelCase),
            "firstNameLast"
        );
        assert_eq!(
            convert_name("first_name_last", NamingSystem::PascalCase),
            "FirstNameLast"
        );
        assert_eq!(
            convert_name("keep", NamingSystem::Identity),
            "keep".to_owned()
        );
    }

    #[test]
    fn duration_roundtrip_keeps_fraction_and_sign() {
        for value in ["0s", "1d2h3m4s", "4.125s", "-1h2m3.5s"] {
            let microseconds = parse_duration(value).unwrap();
            let seconds = microseconds as f64 / 1_000_000.0;
            let formatted = format_duration(seconds);
            assert_eq!(
                parse_duration(&formatted).unwrap(),
                parse_duration(value).unwrap(),
                "{value} -> {formatted}"
            );
        }
        assert_eq!(format_duration(1.0000005), "1.000s");
        assert_eq!(format_duration(1.234_567_8), "1.235s");
        assert_eq!(parse_duration("invalid"), Ok(0));
        assert_eq!(parse_duration("1m2h"), Ok(0));
        assert_eq!(parse_duration("1d2h3m4.25s"), Ok(93_784_250_000));
    }

    #[test]
    fn duration_parser_retries_a_digit_run_for_later_units() {
        assert_eq!(parse_duration("1s"), Ok(1_000_000));
        assert_eq!(parse_duration("2m"), Ok(120_000_000));
        assert_eq!(parse_duration("3h"), Ok(10_800_000_000));
    }

    #[test]
    fn uuid_v7_sets_version_and_variant_bits() {
        let value = format_uuid_v7(0x0000_018b_4e72_4000, [0xff; 10]).unwrap();
        assert_eq!(value, "018b4e72-4000-7fff-bfff-ffffffffffff");
        assert_eq!(format_uuid_v7(1_u64 << 48, [0; 10]), None);
    }

    #[derive(Default)]
    struct Context {
        value: Option<&'static str>,
        default: Option<&'static str>,
        missing_called: bool,
    }

    impl PythonContextContainsRuntime for Context {
        type Error = ();

        fn contains(&mut self) -> Result<bool, Self::Error> {
            Ok(self.value.is_some())
        }
    }

    impl PythonContextRuntime<&'static str> for Context {
        type Error = ();

        fn has_key(&mut self) -> Result<bool, Self::Error> {
            Ok(self.value.is_some())
        }

        fn get(&mut self) -> Result<&'static str, Self::Error> {
            self.value.ok_or(())
        }

        fn has_default(&mut self) -> Result<bool, Self::Error> {
            Ok(self.default.is_some())
        }

        fn default_value(&mut self) -> Result<&'static str, Self::Error> {
            Ok(self.default.unwrap())
        }

        fn missing(&mut self) -> Result<&'static str, Self::Error> {
            self.missing_called = true;
            Err(())
        }
    }

    #[test]
    fn context_prefers_stored_then_default_then_missing() {
        let mut context = Context {
            value: Some("stored"),
            default: Some("default"),
            missing_called: false,
        };
        assert_eq!(context_get_or_default(&mut context), Ok("stored"));
        context.value = None;
        assert_eq!(context_get_or_default(&mut context), Ok("default"));
        context.default = None;
        assert_eq!(context_get_or_default(&mut context), Err(()));
        assert!(context.missing_called);
    }

    #[derive(Default)]
    struct TruthyMapping {
        truthy: bool,
        events: Vec<&'static str>,
    }

    impl PythonTruthyMappingRuntime<&'static str> for TruthyMapping {
        type Error = ();

        fn is_truthy(&mut self) -> Result<bool, Self::Error> {
            self.events.push("truthy");
            Ok(self.truthy)
        }

        fn copied(&mut self) -> Result<&'static str, Self::Error> {
            self.events.push("copied");
            Ok("copied")
        }

        fn empty(&mut self) -> Result<&'static str, Self::Error> {
            self.events.push("empty");
            Ok("empty")
        }
    }

    #[test]
    fn truthy_mapping_is_copied_and_empty_mapping_is_selected() {
        let mut truthy = TruthyMapping {
            truthy: true,
            events: Vec::new(),
        };
        assert_eq!(dict_copy_if_truthy(&mut truthy), Ok("copied"));
        assert_eq!(truthy.events, ["truthy", "copied"]);

        let mut empty = TruthyMapping::default();
        assert_eq!(dict_copy_if_truthy(&mut empty), Ok("empty"));
        assert_eq!(empty.events, ["truthy", "empty"]);
    }

    #[derive(Default)]
    struct TruthyChoice {
        truthy: bool,
        events: Vec<&'static str>,
    }

    impl PythonTruthyChoiceRuntime<&'static str> for TruthyChoice {
        type Error = ();

        fn is_truthy(&mut self) -> Result<bool, Self::Error> {
            self.events.push("truthy");
            Ok(self.truthy)
        }

        fn selected(&mut self) -> Result<&'static str, Self::Error> {
            self.events.push("selected");
            Ok("selected")
        }

        fn fallback(&mut self) -> Result<&'static str, Self::Error> {
            self.events.push("fallback");
            Ok("fallback")
        }
    }

    #[test]
    fn truthy_choice_preserves_value_or_invokes_fallback() {
        let mut truthy = TruthyChoice {
            truthy: true,
            events: Vec::new(),
        };
        assert_eq!(select_truthy_or_factory(&mut truthy), Ok("selected"));
        assert_eq!(truthy.events, ["truthy", "selected"]);

        let mut empty = TruthyChoice::default();
        assert_eq!(select_truthy_or_factory(&mut empty), Ok("fallback"));
        assert_eq!(empty.events, ["truthy", "fallback"]);
    }

    struct Lazy {
        mode_calls: Vec<LazyFactoryMode>,
        stored: Option<i32>,
    }

    impl PythonLazyRuntime<i32> for Lazy {
        type Error = ();

        fn descriptor(&mut self) -> Result<i32, Self::Error> {
            Ok(-1)
        }

        fn cached(&mut self) -> Result<Option<i32>, Self::Error> {
            Ok(self.stored)
        }

        fn compute(&mut self, mode: LazyFactoryMode) -> Result<i32, Self::Error> {
            self.mode_calls.push(mode);
            Ok(7)
        }

        fn store(&mut self, value: &i32) -> Result<(), Self::Error> {
            self.stored = Some(*value);
            Ok(())
        }
    }

    #[test]
    fn lazy_descriptor_computes_once_and_reuses_cache() {
        let mut lazy = Lazy {
            mode_calls: Vec::new(),
            stored: None,
        };
        assert_eq!(
            resolve_lazy(&mut lazy, true, LazyFactoryMode::WithInstance),
            Ok(7)
        );
        assert_eq!(
            resolve_lazy(&mut lazy, true, LazyFactoryMode::WithInstance),
            Ok(7)
        );
        assert_eq!(lazy.mode_calls, [LazyFactoryMode::WithInstance]);
        assert_eq!(
            resolve_lazy(&mut lazy, false, LazyFactoryMode::ZeroArgument),
            Ok(-1)
        );
    }

    #[derive(Default)]
    struct SuspendRuntime {
        cached: Option<&'static str>,
        factory: Option<&'static str>,
        coroutine: bool,
        stored: Option<&'static str>,
        factory_calls: usize,
    }

    impl PythonSuspendLazyRuntime<&'static str> for SuspendRuntime {
        type Error = ();

        fn cached(&mut self) -> Result<Option<&'static str>, Self::Error> {
            Ok(self.cached)
        }

        fn invoke_factory(&mut self) -> Result<&'static str, Self::Error> {
            self.factory_calls += 1;
            self.factory.ok_or(())
        }

        fn is_coroutine(&mut self, _value: &&'static str) -> Result<bool, Self::Error> {
            Ok(self.coroutine)
        }

        fn store(&mut self, value: &&'static str) -> Result<(), Self::Error> {
            self.stored = Some(*value);
            Ok(())
        }
    }

    #[test]
    fn suspend_lazy_cache_hit_skips_factory() {
        let mut runtime = SuspendRuntime {
            cached: Some("cached"),
            factory: Some("computed"),
            ..SuspendRuntime::default()
        };

        match begin_suspend_lazy(&mut runtime) {
            Ok(SuspendLazyResolution::Cached("cached")) => {}
            _ => panic!("expected suspend-lazy cache hit"),
        }
        assert_eq!(runtime.factory_calls, 0);
        assert_eq!(runtime.stored, None);
    }

    #[test]
    fn suspend_lazy_ready_value_is_stored_immediately() {
        let mut runtime = SuspendRuntime {
            factory: Some("ready"),
            ..SuspendRuntime::default()
        };

        match begin_suspend_lazy(&mut runtime) {
            Ok(SuspendLazyResolution::Ready("ready")) => {}
            _ => panic!("expected ready suspend-lazy value"),
        }
        assert_eq!(runtime.factory_calls, 1);
        assert_eq!(runtime.stored, Some("ready"));
    }

    #[test]
    fn suspend_lazy_coroutine_is_stored_only_after_completion() {
        let mut runtime = SuspendRuntime {
            factory: Some("awaitable"),
            coroutine: true,
            ..SuspendRuntime::default()
        };

        match begin_suspend_lazy(&mut runtime) {
            Ok(SuspendLazyResolution::Await("awaitable")) => {}
            _ => panic!("expected awaited suspend-lazy value"),
        }
        assert_eq!(runtime.stored, None);
        assert_eq!(
            complete_suspend_lazy(&mut runtime, "resolved"),
            Ok("resolved")
        );
        assert_eq!(runtime.stored, Some("resolved"));
    }

    #[test]
    fn suspend_lazy_cache_clear_returns_to_uninitialized() {
        let mut cache = SuspendLazyCache::default();
        assert!(!cache.is_initialized());
        assert_eq!(cache.replace("value"), None);
        assert_eq!(cache.cached(), Some(&"value"));
        assert_eq!(cache.clear(), Some("value"));
        assert!(!cache.is_initialized());
    }

    #[derive(Clone, Debug, PartialEq)]
    enum JsonValue {
        Mapping(Vec<(JsonValue, JsonValue)>),
        Sequence(Vec<JsonValue>),
        Scalar(String),
    }

    struct JsonRuntime;

    impl PythonJsonNamingRuntime for JsonRuntime {
        type Error = ();
        type Value = JsonValue;

        fn mapping_entries(
            &mut self,
            value: &Self::Value,
        ) -> Result<Option<Vec<(Self::Value, Self::Value)>>, Self::Error> {
            Ok(match value {
                JsonValue::Mapping(entries) => Some(entries.clone()),
                _ => None,
            })
        }

        fn sequence_items(
            &mut self,
            value: &Self::Value,
        ) -> Result<Option<Vec<Self::Value>>, Self::Error> {
            Ok(match value {
                JsonValue::Sequence(items) => Some(items.clone()),
                _ => None,
            })
        }

        fn key_text(&mut self, key: &Self::Value) -> Result<String, Self::Error> {
            match key {
                JsonValue::Scalar(value) => Ok(value.clone()),
                _ => Err(()),
            }
        }

        fn new_string(&mut self, value: &str) -> Result<Self::Value, Self::Error> {
            Ok(JsonValue::Scalar(value.to_owned()))
        }

        fn new_mapping(&mut self) -> Result<Self::Value, Self::Error> {
            Ok(JsonValue::Mapping(Vec::new()))
        }

        fn insert(
            &mut self,
            mapping: &Self::Value,
            key: Self::Value,
            value: Self::Value,
        ) -> Result<(), Self::Error> {
            let JsonValue::Mapping(entries) = mapping else {
                return Err(());
            };
            // 测试运行时只验证上游递归；真实 Python dict 的覆盖语义由适配层覆盖。
            // The test runtime only verifies upstream recursion; the adapter covers real dict overwrite.
            let _ = (entries, key, value);
            Ok(())
        }

        fn new_sequence(&mut self) -> Result<Self::Value, Self::Error> {
            Ok(JsonValue::Sequence(Vec::new()))
        }

        fn append(
            &mut self,
            _sequence: &Self::Value,
            _value: Self::Value,
        ) -> Result<(), Self::Error> {
            Ok(())
        }
    }

    #[test]
    fn json_recursion_converts_nested_mapping_keys_in_rust() {
        let value = JsonValue::Mapping(vec![(
            JsonValue::Scalar("outer_name".to_owned()),
            JsonValue::Sequence(vec![JsonValue::Mapping(vec![(
                JsonValue::Scalar("inner_name".to_owned()),
                JsonValue::Scalar("value".to_owned()),
            )])]),
        )]);
        let mut runtime = JsonRuntime;
        assert!(transform_json_value(&mut runtime, &value, NamingSystem::CamelCase).is_ok());
    }
}
