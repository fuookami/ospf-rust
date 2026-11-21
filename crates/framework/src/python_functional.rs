//! Python 函数式工具的控制流协议。/ Host-control protocols for Python functional utilities.
//!
//! 本模块保留 Python 入口的遍历、短路、选择、集合成员、映射和数值调用顺序。
//! Rust 负责算法控制流；宿主仅实现对象协议、回调和容器写入。
//! This module preserves traversal, short-circuiting, selection, membership, mapping and
//! numeric call order for Python entry points. Rust owns algorithm control flow; the host
//! implements only object protocols, callbacks and container writes.

/// 宿主迭代协议。/ Host iteration protocol.
pub trait PythonIteratorRuntime<Item> {
    /// 宿主错误。/ Host error.
    type Error;

    /// 读取下一项，流结束时返回 `None`。/ Read the next item, returning `None` at end.
    fn next(&mut self) -> Result<Option<Item>, Self::Error>;
}

/// 组合谓词所需协议。/ Protocol required for predicate composition.
pub trait PythonPredicateCompositionRuntime<Item> {
    /// 宿主错误。/ Host error.
    type Error;

    /// 读取下一谓词。/ Read the next predicate.
    fn next_predicate(&mut self) -> Result<Option<Item>, Self::Error>;

    /// 调用谓词并读取宿主真值。/ Invoke a predicate and read host truth.
    fn evaluate(&mut self, predicate: &Item, value: &Item) -> Result<bool, Self::Error>;
}

/// 固定谓词调用协议。/ Protocol for one predicate invocation.
pub trait PythonPredicateEvaluationRuntime<Item> {
    /// 宿主错误。/ Host error.
    type Error;

    /// 调用谓词并读取宿主真值。/ Invoke the predicate and read host truth.
    fn evaluate(&mut self, predicate: &Item, value: &Item) -> Result<bool, Self::Error>;
}

/// 按输入顺序执行 `all(predicate(value) for predicate in predicates)`。
/// Run `all(predicate(value) for predicate in predicates)` in input order.
pub fn all_of<Item, Runtime>(runtime: &mut Runtime, value: &Item) -> Result<bool, Runtime::Error>
where
    Runtime: PythonPredicateCompositionRuntime<Item>,
{
    while let Some(predicate) = runtime.next_predicate()? {
        if !runtime.evaluate(&predicate, value)? {
            return Ok(false);
        }
    }
    Ok(true)
}

/// 按输入顺序执行 `any(predicate(value) for predicate in predicates)`。
/// Run `any(predicate(value) for predicate in predicates)` in input order.
pub fn any_of<Item, Runtime>(runtime: &mut Runtime, value: &Item) -> Result<bool, Runtime::Error>
where
    Runtime: PythonPredicateCompositionRuntime<Item>,
{
    while let Some(predicate) = runtime.next_predicate()? {
        if runtime.evaluate(&predicate, value)? {
            return Ok(true);
        }
    }
    Ok(false)
}

/// 按输入顺序执行 `not any(predicate(value) for predicate in predicates)`。
/// Run `not any(predicate(value) for predicate in predicates)` in input order.
pub fn none_of<Item, Runtime>(runtime: &mut Runtime, value: &Item) -> Result<bool, Runtime::Error>
where
    Runtime: PythonPredicateCompositionRuntime<Item>,
{
    while let Some(predicate) = runtime.next_predicate()? {
        if runtime.evaluate(&predicate, value)? {
            return Ok(false);
        }
    }
    Ok(true)
}

/// 对宿主谓词结果取反。/ Negate a host predicate result.
pub fn negate<Item, Runtime>(
    runtime: &mut Runtime,
    predicate: &Item,
    value: &Item,
) -> Result<bool, Runtime::Error>
where
    Runtime: PythonPredicateEvaluationRuntime<Item>,
{
    Ok(!runtime.evaluate(predicate, value)?)
}

/// 单层惰性展平协议。/ One-level lazy flattening protocol.
pub trait PythonFlattenRuntime<Item> {
    /// 宿主错误。/ Host error.
    type Error;
    /// 内层迭代对象。/ Inner iterable.
    type Group;

    /// 读取下一内层对象。/ Read the next inner iterable.
    fn next_group(&mut self) -> Result<Option<Self::Group>, Self::Error>;

    /// 从当前内层对象读取一项。/ Read one item from the current inner iterable.
    fn next_item(&mut self, group: &mut Self::Group) -> Result<Option<Item>, Self::Error>;
}

/// 按外层和内层顺序展平一项，不改变惰性边界。
/// Flatten one level in outer and inner order without changing the lazy boundary.
pub fn flatten<Item, Runtime>(runtime: &mut Runtime) -> Result<Vec<Item>, Runtime::Error>
where
    Runtime: PythonFlattenRuntime<Item>,
{
    let mut result = Vec::new();
    while let Some(mut group) = runtime.next_group()? {
        while let Some(item) = runtime.next_item(&mut group)? {
            result.push(item);
        }
    }
    Ok(result)
}

/// 基于宿主键协议的稳定去重运行时。
/// Stable de-duplication runtime based on host key protocols.
pub trait PythonDistinctRuntime<Item, Key>: PythonIteratorRuntime<Item> {
    /// 计算当前项的键。/ Compute the current item key.
    fn key(&mut self, item: &Item) -> Result<Key, Self::Error>;
    /// 查询集合成员。/ Test set membership.
    fn contains(&mut self, key: &Key) -> Result<bool, Self::Error>;
    /// 写入集合。/ Insert into the set.
    fn insert(&mut self, key: Key) -> Result<(), Self::Error>;
}

/// 保留每个宿主键首次出现的项。/ Keep the first item for each host key.
pub fn distinct_by<Item, Key, Runtime>(runtime: &mut Runtime) -> Result<Vec<Item>, Runtime::Error>
where
    Runtime: PythonDistinctRuntime<Item, Key>,
{
    let mut result = Vec::new();
    while let Some(item) = runtime.next()? {
        let key = runtime.key(&item)?;
        if !runtime.contains(&key)? {
            runtime.insert(key)?;
            result.push(item);
        }
    }
    Ok(result)
}

/// 宿主 `range` 与切片协议驱动的分块运行时。
/// Chunking runtime driven by host `range` and slicing protocols.
pub trait PythonChunkedRuntime<Index, Item> {
    /// 宿主错误。/ Host error.
    type Error;

    /// 在读取索引前建立宿主范围。/ Establish the host range before reading indices.
    fn prepare(&mut self) -> Result<(), Self::Error>;
    /// 读取下一索引。/ Read the next index.
    fn next_index(&mut self) -> Result<Option<Index>, Self::Error>;
    /// 生成当前分块。/ Produce the chunk for one index.
    fn chunk(&mut self, index: Index) -> Result<Item, Self::Error>;
}

/// 按宿主索引顺序生成分块。/ Produce chunks in host index order.
pub fn chunked<Index, Item, Runtime>(runtime: &mut Runtime) -> Result<Vec<Item>, Runtime::Error>
where
    Runtime: PythonChunkedRuntime<Index, Item>,
{
    runtime.prepare()?;
    let mut result = Vec::new();
    while let Some(index) = runtime.next_index()? {
        result.push(runtime.chunk(index)?);
    }
    Ok(result)
}

/// 宿主索引协议驱动的相邻配对运行时。
/// Adjacent-pair runtime driven by host indexing protocols.
pub trait PythonZipWithNextRuntime<Index, Item> {
    /// 宿主错误。/ Host error.
    type Error;

    /// 在读取索引前建立宿主范围。/ Establish the host range before reading indices.
    fn prepare(&mut self) -> Result<(), Self::Error>;
    /// 读取下一索引。/ Read the next index.
    fn next_index(&mut self) -> Result<Option<Index>, Self::Error>;
    /// 按当前索引生成相邻二元组。/ Produce a pair at the current index.
    fn pair(&mut self, index: Index) -> Result<Item, Self::Error>;
}

/// 按宿主索引顺序生成相邻二元组。/ Produce adjacent pairs in host index order.
pub fn zip_with_next<Index, Item, Runtime>(
    runtime: &mut Runtime,
) -> Result<Vec<Item>, Runtime::Error>
where
    Runtime: PythonZipWithNextRuntime<Index, Item>,
{
    runtime.prepare()?;
    let mut result = Vec::new();
    while let Some(index) = runtime.next_index()? {
        result.push(runtime.pair(index)?);
    }
    Ok(result)
}

/// 范围端点和宿主比较协议。/ Range endpoints and host comparison protocol.
pub trait PythonRangeRuntime<Range, Value> {
    /// 宿主错误。/ Host error.
    type Error;

    /// 读取起点。/ Read the start endpoint.
    fn start(&mut self, range: &Range) -> Result<Value, Self::Error>;
    /// 读取终点。/ Read the end endpoint.
    fn end(&mut self, range: &Range) -> Result<Value, Self::Error>;
    /// 执行宿主 `<=`。/ Evaluate host `<=`.
    fn less_equal(&mut self, left: &Value, right: &Value) -> Result<bool, Self::Error>;
}

/// 判断闭区间是否包含值。/ Test closed-range containment.
pub fn contains<Range, Value, Runtime>(
    runtime: &mut Runtime,
    range: &Range,
    value: &Value,
) -> Result<bool, Runtime::Error>
where
    Runtime: PythonRangeRuntime<Range, Value>,
{
    let start = runtime.start(range)?;
    if !runtime.less_equal(&start, value)? {
        return Ok(false);
    }
    let end = runtime.end(range)?;
    runtime.less_equal(value, &end)
}

/// 判断两个闭区间是否重叠。/ Test whether two closed ranges overlap.
pub fn overlaps<Range, Value, Runtime>(
    runtime: &mut Runtime,
    first: &Range,
    second: &Range,
) -> Result<bool, Runtime::Error>
where
    Runtime: PythonRangeRuntime<Range, Value>,
{
    let first_start = runtime.start(first)?;
    let second_end = runtime.end(second)?;
    if !runtime.less_equal(&first_start, &second_end)? {
        return Ok(false);
    }
    let second_start = runtime.start(second)?;
    let first_end = runtime.end(first)?;
    runtime.less_equal(&second_start, &first_end)
}

/// 带宿主谓词的单迭代运行时。/ Single-iteration runtime with a host predicate.
pub trait PythonSearchRuntime<Item>: PythonIteratorRuntime<Item> {
    /// 调用宿主谓词。/ Invoke the host predicate.
    fn matches(&mut self, item: &Item) -> Result<bool, Self::Error>;
}

/// 返回首个匹配项并为后续元素保留短路。
/// Return the first match and short-circuit later elements.
pub fn first_or_none<Item, Runtime>(runtime: &mut Runtime) -> Result<Option<Item>, Runtime::Error>
where
    Runtime: PythonSearchRuntime<Item>,
{
    while let Some(item) = runtime.next()? {
        if runtime.matches(&item)? {
            return Ok(Some(item));
        }
    }
    Ok(None)
}

/// 返回最后一个匹配项。/ Return the last matching item.
pub fn last_or_none<Item, Runtime>(runtime: &mut Runtime) -> Result<Option<Item>, Runtime::Error>
where
    Runtime: PythonSearchRuntime<Item>,
{
    let mut result = None;
    while let Some(item) = runtime.next()? {
        if runtime.matches(&item)? {
            result = Some(item);
        }
    }
    Ok(result)
}

/// 返回唯一匹配项，发现第二项时立即结束。
/// Return the sole match and finish as soon as a second match appears.
pub fn single_or_none<Item, Runtime>(runtime: &mut Runtime) -> Result<Option<Item>, Runtime::Error>
where
    Runtime: PythonSearchRuntime<Item>,
{
    let mut found = None;
    while let Some(item) = runtime.next()? {
        if runtime.matches(&item)? {
            if found.is_some() {
                return Ok(None);
            }
            found = Some(item);
        }
    }
    Ok(found)
}

/// 宿主选择键与严格比较协议。/ Host key selection and strict-comparison protocols.
pub trait PythonExtremeRuntime<Item, Key>: PythonIteratorRuntime<Item> {
    /// 选择当前项的键。/ Select the current item key.
    fn select_key(&mut self, item: &Item) -> Result<Key, Self::Error>;
    /// 键是否为宿主 `None` 哨兵。/ Whether the key is the host `None` sentinel.
    fn key_is_none(&mut self, key: &Key) -> Result<bool, Self::Error>;
    /// 执行严格小于。/ Evaluate strict less-than.
    fn less(&mut self, left: &Key, right: &Key) -> Result<bool, Self::Error>;
    /// 执行严格大于。/ Evaluate strict greater-than.
    fn greater(&mut self, left: &Key, right: &Key) -> Result<bool, Self::Error>;
}

enum Extreme {
    Min,
    Max,
}

fn extreme<Item, Key, Runtime>(
    runtime: &mut Runtime,
    mode: Extreme,
) -> Result<Option<Item>, Runtime::Error>
where
    Runtime: PythonExtremeRuntime<Item, Key>,
{
    let mut best = None;
    let mut best_key = None;
    while let Some(item) = runtime.next()? {
        let key = runtime.select_key(&item)?;
        let replace = match best_key.as_ref() {
            None => true,
            Some(previous) if runtime.key_is_none(previous)? => true,
            Some(previous) => match mode {
                Extreme::Min => runtime.less(&key, previous)?,
                Extreme::Max => runtime.greater(&key, previous)?,
            },
        };
        if replace {
            best = Some(item);
            best_key = Some(key);
        }
    }
    Ok(best)
}

/// 使用宿主选择键与比较协议返回最小项。
/// Return the minimum through host key selection and comparison protocols.
pub fn min_by_or_none<Item, Key, Runtime>(
    runtime: &mut Runtime,
) -> Result<Option<Item>, Runtime::Error>
where
    Runtime: PythonExtremeRuntime<Item, Key>,
{
    extreme(runtime, Extreme::Min)
}

/// 使用宿主选择键与比较协议返回最大项。
/// Return the maximum through host key selection and comparison protocols.
pub fn max_by_or_none<Item, Key, Runtime>(
    runtime: &mut Runtime,
) -> Result<Option<Item>, Runtime::Error>
where
    Runtime: PythonExtremeRuntime<Item, Key>,
{
    extreme(runtime, Extreme::Max)
}

/// 映射值协议。/ Mapping-value protocol.
pub trait PythonMapValueRuntime<Key, Value, Output> {
    /// 宿主错误。/ Host error.
    type Error;

    /// 读取下一键值对。/ Read the next key-value pair.
    fn next_pair(&mut self) -> Result<Option<(Key, Value)>, Self::Error>;
    /// 变换值。/ Transform a value.
    fn map_value(&mut self, value: Value) -> Result<Output, Self::Error>;
    /// 写入结果映射。/ Write into the result mapping.
    fn insert(&mut self, key: Key, value: Output) -> Result<(), Self::Error>;
}

/// 按宿主 `items` 顺序变换映射值。/ Transform map values in host `items` order.
pub fn map_values<Key, Value, Output, Runtime>(runtime: &mut Runtime) -> Result<(), Runtime::Error>
where
    Runtime: PythonMapValueRuntime<Key, Value, Output>,
{
    while let Some((key, value)) = runtime.next_pair()? {
        let value = runtime.map_value(value)?;
        runtime.insert(key, value)?;
    }
    Ok(())
}

/// 映射键协议。/ Mapping-key protocol.
pub trait PythonMapKeyRuntime<Key, Value, OutputKey> {
    /// 宿主错误。/ Host error.
    type Error;

    /// 读取下一键值对。/ Read the next key-value pair.
    fn next_pair(&mut self) -> Result<Option<(Key, Value)>, Self::Error>;
    /// 变换键。/ Transform a key.
    fn map_key(&mut self, key: Key) -> Result<OutputKey, Self::Error>;
    /// 写入结果映射。/ Write into the result mapping.
    fn insert(&mut self, key: OutputKey, value: Value) -> Result<(), Self::Error>;
}

/// 按宿主 `items` 顺序变换映射键。/ Transform map keys in host `items` order.
pub fn map_keys<Key, Value, OutputKey, Runtime>(runtime: &mut Runtime) -> Result<(), Runtime::Error>
where
    Runtime: PythonMapKeyRuntime<Key, Value, OutputKey>,
{
    while let Some((key, value)) = runtime.next_pair()? {
        let key = runtime.map_key(key)?;
        runtime.insert(key, value)?;
    }
    Ok(())
}

/// 键过滤协议。/ Key-filter protocol.
pub trait PythonMapKeyFilterRuntime<Key, Value> {
    /// 宿主错误。/ Host error.
    type Error;

    /// 读取下一键值对。/ Read the next key-value pair.
    fn next_pair(&mut self) -> Result<Option<(Key, Value)>, Self::Error>;
    /// 调用键谓词。/ Invoke the key predicate.
    fn matches_key(&mut self, key: &Key) -> Result<bool, Self::Error>;
    /// 写入结果映射。/ Write into the result mapping.
    fn insert(&mut self, key: Key, value: Value) -> Result<(), Self::Error>;
}

/// 按宿主 `items` 顺序过滤映射键。/ Filter map keys in host `items` order.
pub fn filter_keys<Key, Value, Runtime>(runtime: &mut Runtime) -> Result<(), Runtime::Error>
where
    Runtime: PythonMapKeyFilterRuntime<Key, Value>,
{
    while let Some((key, value)) = runtime.next_pair()? {
        if runtime.matches_key(&key)? {
            runtime.insert(key, value)?;
        }
    }
    Ok(())
}

/// 值过滤协议。/ Value-filter protocol.
pub trait PythonMapValueFilterRuntime<Key, Value> {
    /// 宿主错误。/ Host error.
    type Error;

    /// 读取下一键值对。/ Read the next key-value pair.
    fn next_pair(&mut self) -> Result<Option<(Key, Value)>, Self::Error>;
    /// 调用值谓词。/ Invoke the value predicate.
    fn matches_value(&mut self, value: &Value) -> Result<bool, Self::Error>;
    /// 写入结果映射。/ Write into the result mapping.
    fn insert(&mut self, key: Key, value: Value) -> Result<(), Self::Error>;
}

/// 按宿主 `items` 顺序过滤映射值。/ Filter map values in host `items` order.
pub fn filter_values<Key, Value, Runtime>(runtime: &mut Runtime) -> Result<(), Runtime::Error>
where
    Runtime: PythonMapValueFilterRuntime<Key, Value>,
{
    while let Some((key, value)) = runtime.next_pair()? {
        if runtime.matches_value(&value)? {
            runtime.insert(key, value)?;
        }
    }
    Ok(())
}

/// 映射合并协议。/ Mapping-merge protocol.
pub trait PythonMapMergeRuntime<Mapping> {
    /// 宿主错误。/ Host error.
    type Error;

    /// 读取下一映射。/ Read the next mapping.
    fn next_mapping(&mut self) -> Result<Option<Mapping>, Self::Error>;
    /// 按宿主 `update` 协议写入结果。/ Write through the host `update` protocol.
    fn update(&mut self, mapping: Mapping) -> Result<(), Self::Error>;
}

/// 按输入顺序合并映射。/ Merge mappings in input order.
pub fn merge<Mapping, Runtime>(runtime: &mut Runtime) -> Result<(), Runtime::Error>
where
    Runtime: PythonMapMergeRuntime<Mapping>,
{
    while let Some(mapping) = runtime.next_mapping()? {
        runtime.update(mapping)?;
    }
    Ok(())
}

/// 宿主模块全局查找和二元调用协议。
/// Host module-global lookup and binary-call protocol.
pub trait PythonGlobalRuntime<Value> {
    /// 宿主错误。/ Host error.
    type Error;

    /// 按宿主 `LOAD_GLOBAL` 语义查找名称。/ Resolve a name with host `LOAD_GLOBAL` semantics.
    fn global(&mut self, name: &str) -> Result<Value, Self::Error>;
    /// 以两个参数调用宿主 callable。/ Call a host callable with two arguments.
    fn call_binary(
        &mut self,
        function: &Value,
        left: &Value,
        right: &Value,
    ) -> Result<Value, Self::Error>;
}

/// min/max 工具操作。/ min/max utility operation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MinMaxOperation {
    /// `max(min_val, min(value, max_val))`
    Clamp,
    /// `max(value, min_val)`
    EnsureMin,
    /// `min(value, max_val)`
    EnsureMax,
}

/// 按原 Python 表达式的全局查找顺序应用 min/max。
/// Apply min/max in the original Python expression's global-lookup order.
pub fn apply_min_max<Value, Runtime>(
    runtime: &mut Runtime,
    operation: MinMaxOperation,
    value: &Value,
    min_val: &Value,
    max_val: &Value,
) -> Result<Value, Runtime::Error>
where
    Runtime: PythonGlobalRuntime<Value>,
{
    match operation {
        MinMaxOperation::Clamp => {
            let max = runtime.global("max")?;
            let min = runtime.global("min")?;
            let upper = runtime.call_binary(&min, value, max_val)?;
            runtime.call_binary(&max, min_val, &upper)
        }
        MinMaxOperation::EnsureMin => {
            let max = runtime.global("max")?;
            runtime.call_binary(&max, value, min_val)
        }
        MinMaxOperation::EnsureMax => {
            let min = runtime.global("min")?;
            runtime.call_binary(&min, value, max_val)
        }
    }
}

/// 一次收集后按原全局查找顺序计算最小值与最大值。
/// Collect once, then compute both extrema in the original global-lookup order.
pub trait PythonExtremaPairRuntime<Value> {
    /// 宿主错误。/ Host error.
    type Error;

    /// 按宿主 `LOAD_GLOBAL` 语义查找名称。
    /// Resolve a name with host `LOAD_GLOBAL` semantics.
    fn global(&mut self, name: &str) -> Result<Value, Self::Error>;

    /// 调用单参数宿主 callable。
    /// Call a host callable with one argument.
    fn call_unary(&mut self, function: &Value, value: &Value) -> Result<Value, Self::Error>;

    /// 在首次收集完成后保留宿主生命周期锚点。
    /// Retain a host lifetime anchor after the initial collection completes.
    fn retain_collection(&mut self, _collected: &Value) -> Result<(), Self::Error> {
        Ok(())
    }

    /// 调用当前 min/max 域的极值入口，不改变宿主协议。
    /// Invoke the current min/max domain entry without changing its host protocol.
    fn call_extreme(
        &mut self,
        function: &Value,
        items: &Value,
        minimum: bool,
    ) -> Result<Value, Self::Error>;
}

/// 依次解析 `list`、调用 `list(items)`、解析 `min`、计算最小值、再解析 `max`
/// 并计算最大值。`min` 的异常会短路，后续 `max` 不会查找或调用。
/// Resolve and call `list`, resolve and call `min`, then resolve and call `max`.
/// A `min` failure short-circuits before the later `max` lookup or call.
pub fn apply_extrema_pair<Value, Runtime>(
    runtime: &mut Runtime,
    items: &Value,
) -> Result<(Value, Value), Runtime::Error>
where
    Runtime: PythonExtremaPairRuntime<Value>,
{
    let list = runtime.global("list")?;
    let collected = runtime.call_unary(&list, items)?;
    runtime.retain_collection(&collected)?;
    let min = runtime.global("min")?;
    let minimum = runtime.call_extreme(&min, &collected, true)?;
    let max = runtime.global("max")?;
    let maximum = runtime.call_extreme(&max, &collected, false)?;
    Ok((minimum, maximum))
}

/// nullable 工具所需的宿主 `None` 与回调协议。
/// Host `None` and callback protocols required by nullable utilities.
pub trait PythonNullableRuntime<Value> {
    /// 宿主错误。/ Host error.
    type Error;

    /// 判断宿主 `None`。/ Test host `None`.
    fn is_none(&mut self, value: &Value) -> Result<bool, Self::Error>;
    /// 调用单参数回调。/ Invoke a unary callback.
    fn call_unary(&mut self, function: &Value, value: &Value) -> Result<Value, Self::Error>;
}

/// 非 `None` 时变换，否则返回原 `None`。
/// Transform a non-`None` value, otherwise return the original `None`.
pub fn let_not_none<Value, Runtime>(
    runtime: &mut Runtime,
    value: Value,
    function: &Value,
) -> Result<Value, Runtime::Error>
where
    Runtime: PythonNullableRuntime<Value>,
{
    if runtime.is_none(&value)? {
        Ok(value)
    } else {
        runtime.call_unary(function, &value)
    }
}

/// 非 `None` 时执行副作用并始终返回原对象。
/// Apply a side effect for non-`None` values and always return the original object.
pub fn also_not_none<Value, Runtime>(
    runtime: &mut Runtime,
    value: Value,
    function: &Value,
) -> Result<Value, Runtime::Error>
where
    Runtime: PythonNullableRuntime<Value>,
{
    if !runtime.is_none(&value)? {
        runtime.call_unary(function, &value)?;
    }
    Ok(value)
}

/// 浮点近似工具所需的宿主数值、真值与全局调用协议。
/// Host numeric, truth and global-call protocols required by near-integer utilities.
pub trait PythonNumericRuntime<Value>: PythonGlobalRuntime<Value> {
    /// 以单参数调用宿主 callable。/ Call a host callable with one argument.
    fn call_unary(&mut self, function: &Value, value: &Value) -> Result<Value, Self::Error>;
    /// 执行宿主减法。/ Evaluate host subtraction.
    fn subtract(&mut self, left: &Value, right: &Value) -> Result<Value, Self::Error>;
    /// 执行宿主乘法。/ Evaluate host multiplication.
    fn multiply(&mut self, left: &Value, right: &Value) -> Result<Value, Self::Error>;
    /// 执行宿主 `<=`。/ Evaluate host `<=`.
    fn less_equal(&mut self, left: &Value, right: &Value) -> Result<bool, Self::Error>;
    /// 创建宿主浮点一。/ Create host floating-point one.
    fn one(&mut self) -> Result<Value, Self::Error>;
    /// 创建宿主 `1e-9`。/ Create host `1e-9`.
    fn tolerance(&mut self) -> Result<Value, Self::Error>;
    /// 读取宿主真值。/ Read host truth.
    fn truthy(&mut self, value: &Value) -> Result<bool, Self::Error>;
}

/// 按原 Python 表达式顺序判断比值是否接近整数。
/// Test whether a ratio is near an integer in the original Python expression order.
pub fn is_near_integer<Value, Runtime>(
    runtime: &mut Runtime,
    ratio: &Value,
) -> Result<bool, Runtime::Error>
where
    Runtime: PythonNumericRuntime<Value>,
{
    let round = runtime.global("round")?;
    let nearest = runtime.call_unary(&round, ratio)?;

    let abs_left = runtime.global("abs")?;
    let raw_difference = runtime.subtract(ratio, &nearest)?;
    let difference = runtime.call_unary(&abs_left, &raw_difference)?;

    let max = runtime.global("max")?;
    let abs_right = runtime.global("abs")?;
    let magnitude = runtime.call_unary(&abs_right, ratio)?;
    let one = runtime.one()?;
    let scale = runtime.call_binary(&max, &one, &magnitude)?;

    let tolerance = runtime.tolerance()?;
    let threshold = runtime.multiply(&tolerance, &scale)?;
    runtime.less_equal(&difference, &threshold)
}

/// 按条件表达式语义生成步进索引。
/// Produce a step index using conditional-expression semantics.
pub fn step_index<Value, Runtime>(
    runtime: &mut Runtime,
    ratio: &Value,
) -> Result<Value, Runtime::Error>
where
    Runtime: PythonNumericRuntime<Value>,
{
    let near_integer = runtime.global("is_near_integer")?;
    let condition = runtime.call_unary(&near_integer, ratio)?;
    if runtime.truthy(&condition)? {
        let round = runtime.global("round")?;
        runtime.call_unary(&round, ratio)
    } else {
        let int = runtime.global("int")?;
        runtime.call_unary(&int, ratio)
    }
}

#[cfg(test)]
mod tests {
    use std::collections::{BTreeMap, BTreeSet};

    use super::{
        MinMaxOperation, PythonChunkedRuntime, PythonDistinctRuntime, PythonExtremaPairRuntime,
        PythonExtremeRuntime, PythonFlattenRuntime, PythonGlobalRuntime, PythonIteratorRuntime,
        PythonMapMergeRuntime, PythonMapValueRuntime, PythonNumericRuntime,
        PythonPredicateCompositionRuntime, PythonRangeRuntime, PythonSearchRuntime,
        PythonZipWithNextRuntime, all_of, apply_extrema_pair, apply_min_max, chunked, contains,
        distinct_by, flatten, is_near_integer, map_values, max_by_or_none, merge, step_index,
        zip_with_next,
    };

    struct PredicateInput {
        predicates: std::vec::IntoIter<bool>,
        calls: Vec<bool>,
    }

    impl PythonPredicateCompositionRuntime<bool> for PredicateInput {
        type Error = ();

        fn next_predicate(&mut self) -> Result<Option<bool>, Self::Error> {
            Ok(self.predicates.next())
        }

        fn evaluate(&mut self, predicate: &bool, _: &bool) -> Result<bool, Self::Error> {
            self.calls.push(*predicate);
            Ok(*predicate)
        }
    }

    #[test]
    fn predicate_composition_short_circuits_in_order() {
        let mut runtime = PredicateInput {
            predicates: vec![true, false, true].into_iter(),
            calls: Vec::new(),
        };

        assert_eq!(all_of(&mut runtime, &true), Ok(false));
        assert_eq!(runtime.calls, [true, false]);
    }

    struct WorkingNested {
        groups: std::vec::IntoIter<Vec<i32>>,
    }

    impl PythonFlattenRuntime<i32> for WorkingNested {
        type Error = ();
        type Group = std::vec::IntoIter<i32>;

        fn next_group(&mut self) -> Result<Option<Self::Group>, Self::Error> {
            Ok(self.groups.next().map(Vec::into_iter))
        }

        fn next_item(&mut self, group: &mut Self::Group) -> Result<Option<i32>, Self::Error> {
            Ok(group.next())
        }
    }

    #[test]
    fn flatten_preserves_group_and_item_order() {
        let mut runtime = WorkingNested {
            groups: vec![vec![1, 2], vec![], vec![3]].into_iter(),
        };
        assert_eq!(flatten(&mut runtime), Ok(vec![1, 2, 3]));
    }

    struct Distinct {
        items: std::vec::IntoIter<i32>,
        seen: BTreeSet<i32>,
    }

    impl PythonIteratorRuntime<i32> for Distinct {
        type Error = ();

        fn next(&mut self) -> Result<Option<i32>, Self::Error> {
            Ok(self.items.next())
        }
    }

    impl PythonDistinctRuntime<i32, i32> for Distinct {
        fn key(&mut self, item: &i32) -> Result<i32, Self::Error> {
            Ok(item % 3)
        }

        fn contains(&mut self, key: &i32) -> Result<bool, Self::Error> {
            Ok(self.seen.contains(key))
        }

        fn insert(&mut self, key: i32) -> Result<(), Self::Error> {
            self.seen.insert(key);
            Ok(())
        }
    }

    #[test]
    fn distinct_keeps_first_host_key_occurrence() {
        let mut runtime = Distinct {
            items: vec![0, 3, 1, 4, 2].into_iter(),
            seen: BTreeSet::new(),
        };
        assert_eq!(distinct_by(&mut runtime), Ok(vec![0, 1, 2]));
    }

    struct Chunks {
        prepared: bool,
        indices: std::vec::IntoIter<usize>,
    }

    impl PythonChunkedRuntime<usize, Vec<usize>> for Chunks {
        type Error = ();

        fn prepare(&mut self) -> Result<(), Self::Error> {
            self.prepared = true;
            Ok(())
        }

        fn next_index(&mut self) -> Result<Option<usize>, Self::Error> {
            Ok(self.indices.next())
        }

        fn chunk(&mut self, index: usize) -> Result<Vec<usize>, Self::Error> {
            Ok(vec![index, index + 1])
        }
    }

    #[test]
    fn chunking_prepares_before_reading_indices() {
        let mut runtime = Chunks {
            prepared: false,
            indices: vec![0, 2].into_iter(),
        };
        assert_eq!(chunked(&mut runtime), Ok(vec![vec![0, 1], vec![2, 3]]));
        assert!(runtime.prepared);
    }

    struct Zipped {
        prepared: bool,
        indices: std::vec::IntoIter<usize>,
    }

    impl PythonZipWithNextRuntime<usize, (usize, usize)> for Zipped {
        type Error = ();

        fn prepare(&mut self) -> Result<(), Self::Error> {
            self.prepared = true;
            Ok(())
        }

        fn next_index(&mut self) -> Result<Option<usize>, Self::Error> {
            Ok(self.indices.next())
        }

        fn pair(&mut self, index: usize) -> Result<(usize, usize), Self::Error> {
            Ok((index, index + 1))
        }
    }

    #[test]
    fn adjacent_pairs_prepare_before_reading_indices() {
        let mut runtime = Zipped {
            prepared: false,
            indices: vec![0, 1].into_iter(),
        };
        assert_eq!(zip_with_next(&mut runtime), Ok(vec![(0, 1), (1, 2)]));
        assert!(runtime.prepared);
    }

    struct RangeRuntime {
        reads: Vec<&'static str>,
    }

    impl PythonRangeRuntime<(i32, i32), i32> for RangeRuntime {
        type Error = ();

        fn start(&mut self, range: &(i32, i32)) -> Result<i32, Self::Error> {
            self.reads.push("start");
            Ok(range.0)
        }

        fn end(&mut self, range: &(i32, i32)) -> Result<i32, Self::Error> {
            self.reads.push("end");
            Ok(range.1)
        }

        fn less_equal(&mut self, left: &i32, right: &i32) -> Result<bool, Self::Error> {
            Ok(left <= right)
        }
    }

    #[test]
    fn range_contains_short_circuits_before_end_lookup() {
        let mut runtime = RangeRuntime { reads: Vec::new() };
        assert_eq!(contains(&mut runtime, &(5, 10), &4), Ok(false));
        assert_eq!(runtime.reads, ["start"]);
    }

    struct Search {
        items: std::vec::IntoIter<i32>,
        calls: Vec<i32>,
    }

    impl PythonIteratorRuntime<i32> for Search {
        type Error = ();

        fn next(&mut self) -> Result<Option<i32>, Self::Error> {
            Ok(self.items.next())
        }
    }

    impl PythonSearchRuntime<i32> for Search {
        fn matches(&mut self, item: &i32) -> Result<bool, Self::Error> {
            self.calls.push(*item);
            Ok(*item % 2 == 0)
        }
    }

    impl PythonExtremeRuntime<i32, i32> for Search {
        fn select_key(&mut self, item: &i32) -> Result<i32, Self::Error> {
            Ok(*item)
        }

        fn key_is_none(&mut self, _: &i32) -> Result<bool, Self::Error> {
            Ok(false)
        }

        fn less(&mut self, left: &i32, right: &i32) -> Result<bool, Self::Error> {
            Ok(left < right)
        }

        fn greater(&mut self, left: &i32, right: &i32) -> Result<bool, Self::Error> {
            Ok(left > right)
        }
    }

    #[test]
    fn extreme_selection_keeps_stable_ties() {
        let mut runtime = Search {
            items: vec![2, 8, 8, 1].into_iter(),
            calls: Vec::new(),
        };
        assert_eq!(max_by_or_none::<_, _, _>(&mut runtime), Ok(Some(8)));
    }

    struct MapRuntime {
        items: std::vec::IntoIter<(i32, i32)>,
        result: BTreeMap<i32, i32>,
    }

    impl PythonMapValueRuntime<i32, i32, i32> for MapRuntime {
        type Error = ();

        fn next_pair(&mut self) -> Result<Option<(i32, i32)>, Self::Error> {
            Ok(self.items.next())
        }

        fn map_value(&mut self, value: i32) -> Result<i32, Self::Error> {
            Ok(value * 10)
        }

        fn insert(&mut self, key: i32, value: i32) -> Result<(), Self::Error> {
            self.result.insert(key, value);
            Ok(())
        }
    }

    #[test]
    fn map_values_preserves_pair_order_and_last_write() {
        let mut runtime = MapRuntime {
            items: vec![(1, 2), (1, 3), (2, 4)].into_iter(),
            result: BTreeMap::new(),
        };
        assert_eq!(map_values(&mut runtime), Ok(()));
        assert_eq!(runtime.result, BTreeMap::from([(1, 30), (2, 40)]));
    }

    struct MergeRuntime {
        mappings: std::vec::IntoIter<Vec<(i32, i32)>>,
        result: BTreeMap<i32, i32>,
    }

    impl PythonMapMergeRuntime<Vec<(i32, i32)>> for MergeRuntime {
        type Error = ();

        fn next_mapping(&mut self) -> Result<Option<Vec<(i32, i32)>>, Self::Error> {
            Ok(self.mappings.next())
        }

        fn update(&mut self, mapping: Vec<(i32, i32)>) -> Result<(), Self::Error> {
            self.result.extend(mapping);
            Ok(())
        }
    }

    #[test]
    fn merge_applies_mappings_in_input_order() {
        let mut runtime = MergeRuntime {
            mappings: vec![vec![(1, 1)], vec![(1, 2), (2, 3)]].into_iter(),
            result: BTreeMap::new(),
        };
        assert_eq!(merge(&mut runtime), Ok(()));
        assert_eq!(runtime.result, BTreeMap::from([(1, 2), (2, 3)]));
    }

    struct Globals {
        values: BTreeMap<String, i32>,
        lookups: Vec<String>,
    }

    impl PythonGlobalRuntime<i32> for Globals {
        type Error = ();

        fn global(&mut self, name: &str) -> Result<i32, Self::Error> {
            self.lookups.push(name.to_owned());
            Ok(*self.values.get(name).unwrap())
        }

        fn call_binary(
            &mut self,
            function: &i32,
            left: &i32,
            right: &i32,
        ) -> Result<i32, Self::Error> {
            if *function == 1 {
                Ok((*left).min(*right))
            } else {
                Ok((*left).max(*right))
            }
        }
    }

    impl PythonNumericRuntime<i32> for Globals {
        fn call_unary(&mut self, _: &i32, value: &i32) -> Result<i32, Self::Error> {
            Ok(*value)
        }

        fn subtract(&mut self, left: &i32, right: &i32) -> Result<i32, Self::Error> {
            Ok(left - right)
        }

        fn multiply(&mut self, left: &i32, right: &i32) -> Result<i32, Self::Error> {
            Ok(left * right)
        }

        fn less_equal(&mut self, left: &i32, right: &i32) -> Result<bool, Self::Error> {
            Ok(left <= right)
        }

        fn one(&mut self) -> Result<i32, Self::Error> {
            Ok(1)
        }

        fn tolerance(&mut self) -> Result<i32, Self::Error> {
            Ok(0)
        }

        fn truthy(&mut self, value: &i32) -> Result<bool, Self::Error> {
            Ok(*value != 0)
        }
    }

    #[test]
    fn clamp_resolves_max_before_min() {
        let mut runtime = Globals {
            values: BTreeMap::from([("min".to_owned(), 1), ("max".to_owned(), 2)]),
            lookups: Vec::new(),
        };
        assert_eq!(
            apply_min_max(&mut runtime, MinMaxOperation::Clamp, &5, &0, &3),
            Ok(3)
        );
        assert_eq!(runtime.lookups, ["max", "min"]);
    }

    struct ExtremaPairGlobals {
        calls: Vec<&'static str>,
        fail_min: bool,
    }

    impl PythonExtremaPairRuntime<i32> for ExtremaPairGlobals {
        type Error = ();

        fn global(&mut self, name: &str) -> Result<i32, Self::Error> {
            match name {
                "list" => {
                    self.calls.push("list lookup");
                    Ok(30)
                }
                "min" => {
                    self.calls.push("min lookup");
                    Ok(10)
                }
                "max" => {
                    self.calls.push("max lookup");
                    Ok(20)
                }
                _ => panic!("unexpected global"),
            }
        }

        fn call_unary(&mut self, function: &i32, _: &i32) -> Result<i32, Self::Error> {
            assert_eq!(*function, 30);
            self.calls.push("list call");
            Ok(40)
        }

        fn retain_collection(&mut self, _: &i32) -> Result<(), Self::Error> {
            self.calls.push("retain collection");
            Ok(())
        }

        fn call_extreme(
            &mut self,
            function: &i32,
            _: &i32,
            minimum: bool,
        ) -> Result<i32, Self::Error> {
            match (*function, minimum) {
                (10, true) => {
                    self.calls.push("min call");
                    if self.fail_min { Err(()) } else { Ok(1) }
                }
                (20, false) => {
                    self.calls.push("max call");
                    Ok(9)
                }
                _ => panic!("unexpected extreme call"),
            }
        }
    }

    #[test]
    fn extrema_pair_collects_once_then_resolves_max_after_min() {
        let mut runtime = ExtremaPairGlobals {
            calls: Vec::new(),
            fail_min: false,
        };
        assert_eq!(apply_extrema_pair(&mut runtime, &7), Ok((1, 9)));
        assert_eq!(
            runtime.calls,
            [
                "list lookup",
                "list call",
                "retain collection",
                "min lookup",
                "min call",
                "max lookup",
                "max call",
            ]
        );
    }

    #[test]
    fn extrema_pair_min_failure_short_circuits_before_max_lookup() {
        let mut runtime = ExtremaPairGlobals {
            calls: Vec::new(),
            fail_min: true,
        };
        assert_eq!(apply_extrema_pair(&mut runtime, &7), Err(()));
        assert_eq!(
            runtime.calls,
            [
                "list lookup",
                "list call",
                "retain collection",
                "min lookup",
                "min call",
            ]
        );
    }

    #[test]
    fn near_integer_resolves_globals_in_expression_order() {
        let mut runtime = Globals {
            values: BTreeMap::from([
                ("round".to_owned(), 3),
                ("abs".to_owned(), 4),
                ("max".to_owned(), 2),
            ]),
            lookups: Vec::new(),
        };
        assert_eq!(is_near_integer(&mut runtime, &3), Ok(true));
        assert_eq!(runtime.lookups, ["round", "abs", "max", "abs"]);
    }

    #[test]
    fn step_index_resolves_only_the_selected_branch() {
        let mut runtime = Globals {
            values: BTreeMap::from([
                ("is_near_integer".to_owned(), 1),
                ("round".to_owned(), 3),
                ("int".to_owned(), 4),
            ]),
            lookups: Vec::new(),
        };
        assert_eq!(step_index(&mut runtime, &2), Ok(2));
        assert_eq!(runtime.lookups, ["is_near_integer", "round"]);
    }
}
