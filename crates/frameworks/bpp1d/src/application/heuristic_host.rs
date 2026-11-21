//! 在保留宿主扩展点的同时执行启发式流程。 /
//! Execute heuristic flows while preserving host extension points.

use ospf_rust_framework::python_sort::{
    PythonSortMode, TryPythonSortable, try_python_list_sort_with_mode,
};
use ospf_rust_framework::python_sum::{PythonSum, PythonSumBackend};

/// 启发式流程所需的宿主对象协议。 / Host-object operations required by the heuristic flows.
pub trait HeuristicHost {
    /// 宿主对象。 / Host object.
    type Object: Clone;
    /// 宿主异常。 / Host exception.
    type Error;

    /// 读取属性。 / Read an attribute.
    fn attr(&self, object: &Self::Object, name: &str) -> Result<Self::Object, Self::Error>;
    /// 读取调用模块中的名称。 / Resolve a name in the calling module.
    fn global(&self, namespace: &Self::Object, name: &str) -> Result<Self::Object, Self::Error>;
    /// 读取模块名称或内建名称。 / Resolve a module name or a built-in name.
    fn global_or_builtin(
        &self,
        namespace: &Self::Object,
        name: &str,
    ) -> Result<Self::Object, Self::Error>;
    /// 以位置参数和关键字参数调用对象。 / Call an object with positional and keyword arguments.
    fn call(
        &self,
        callable: &Self::Object,
        args: &[Self::Object],
        kwargs: &[(&str, &Self::Object)],
    ) -> Result<Self::Object, Self::Error>;
    /// 创建迭代器。 / Create an iterator.
    fn iter(&self, object: &Self::Object) -> Result<Self::Object, Self::Error>;
    /// 获取下一个元素。 / Obtain the next element.
    fn next(&self, iterator: &Self::Object) -> Result<Option<Self::Object>, Self::Error>;
    /// 创建空列表。 / Create an empty list.
    fn list(&self) -> Self::Object;
    /// 按宿主列表构造协议收集可迭代对象。 / Collect an iterable with host list-construction semantics.
    fn list_from_iterable(&self, values: &Self::Object) -> Result<Self::Object, Self::Error>;
    /// 创建空字典。 / Create an empty dictionary.
    fn dictionary(&self) -> Self::Object;
    /// 创建空集合。 / Create an empty set.
    fn set(&self) -> Result<Self::Object, Self::Error>;
    /// 按宿主字典协议复制映射。 / Copy a mapping with the host dictionary protocol.
    fn copy_mapping(&self, values: &Self::Object) -> Result<Self::Object, Self::Error>;
    /// 设置映射元素。 / Set a mapping entry.
    fn set_item(
        &self,
        mapping: &Self::Object,
        key: &Self::Object,
        value: &Self::Object,
    ) -> Result<(), Self::Error>;
    /// 按宿主容器协议读取元素。 / Read an entry with the host container protocol.
    fn get_item(
        &self,
        container: &Self::Object,
        key: &Self::Object,
    ) -> Result<Self::Object, Self::Error>;
    /// 读取列表首项。 / Read the first list element.
    fn first(&self, list: &Self::Object) -> Result<Self::Object, Self::Error>;
    /// 判断集合是否包含对象。 / Test set membership.
    fn contains(&self, set: &Self::Object, value: &Self::Object) -> Result<bool, Self::Error>;
    /// 将对象加入集合。 / Add an object to a set.
    fn set_add(&self, set: &Self::Object, value: &Self::Object) -> Result<(), Self::Error>;
    /// 创建浮点常量。 / Create a floating-point constant.
    fn float(&self, value: f64) -> Self::Object;
    /// 读取精确浮点对象，其他数值类型使用宿主协议。 /
    /// Read an exact float; other numeric types use host protocols.
    fn exact_float(&self, value: &Self::Object) -> Result<Option<f64>, Self::Error>;
    /// 创建布尔常量。 / Create a Boolean constant.
    fn boolean(&self, value: bool) -> Self::Object;
    /// 按宿主数值协议相加。 / Add using the host numeric protocol.
    fn add(&self, left: &Self::Object, right: &Self::Object) -> Result<Self::Object, Self::Error>;
    /// 按宿主数值协议相除。 / Divide using the host numeric protocol.
    fn divide(
        &self,
        left: &Self::Object,
        right: &Self::Object,
    ) -> Result<Self::Object, Self::Error>;
    /// 按宿主数值协议相乘。 / Multiply using the host numeric protocol.
    fn multiply(
        &self,
        left: &Self::Object,
        right: &Self::Object,
    ) -> Result<Self::Object, Self::Error>;
    /// 按宿主比较协议判断大于。 / Compare with the host greater-than protocol.
    fn greater(&self, left: &Self::Object, right: &Self::Object) -> Result<bool, Self::Error>;
    /// 按宿主比较协议判断小于。 / Compare with the host less-than protocol.
    fn less(&self, left: &Self::Object, right: &Self::Object) -> Result<bool, Self::Error>;
    /// 按宿主比较协议判断小于等于。 / Compare with the host less-than-or-equal protocol.
    fn less_equal(&self, left: &Self::Object, right: &Self::Object) -> Result<bool, Self::Error>;
    /// 按宿主比较协议判断相等。 / Compare with the host equality protocol.
    fn equal(&self, left: &Self::Object, right: &Self::Object) -> Result<bool, Self::Error>;
    /// 按宿主容器协议判断成员。 / Test membership with the host container protocol.
    fn member(&self, collection: &Self::Object, value: &Self::Object) -> Result<bool, Self::Error>;
    /// 查询容器长度。 / Obtain a container's length.
    fn len(&self, value: &Self::Object) -> Result<usize, Self::Error>;
    /// 构造延迟读取重量的生成器。 / Construct a generator that reads weights lazily.
    fn weight_values(
        &self,
        namespace: &Self::Object,
        items: &Self::Object,
    ) -> Result<Self::Object, Self::Error>;
    /// 构造惰性过滤生成器。 / Construct a lazy filtering generator.
    fn filtered_values(
        &self,
        merger: &Self::Object,
        iterator: &Self::Object,
        capacity: &Self::Object,
        namespace: &Self::Object,
    ) -> Result<Self::Object, Self::Error>;
    /// 判断函数是否为指定宿主内建函数。 / Check whether a function is the named host builtin.
    fn is_builtin(&self, function: &Self::Object, name: &str) -> Result<bool, Self::Error>;
    /// 构造宽度访问回调。 / Construct a width-access callback.
    fn width_key(&self, namespace: &Self::Object) -> Result<Self::Object, Self::Error>;
    /// 创建不可变集合。 / Create an immutable set.
    fn frozen_set(&self, values: &Self::Object) -> Result<Self::Object, Self::Error>;
    /// 求两个集合的交集。 / Intersect two sets.
    fn intersection(
        &self,
        left: &Self::Object,
        right: &Self::Object,
    ) -> Result<Self::Object, Self::Error>;
    /// 追加单个对象。 / Append one object.
    fn append(&self, list: &Self::Object, value: &Self::Object) -> Result<(), Self::Error>;
    /// 按宿主语义扩展列表。 / Extend a list using host semantics.
    fn extend(&self, list: &Self::Object, values: &Self::Object) -> Result<(), Self::Error>;
    /// 创建元组。 / Create a tuple.
    fn tuple(&self, values: &Self::Object) -> Result<Self::Object, Self::Error>;
    /// 创建二元元组。 / Create a two-element tuple.
    fn pair(
        &self,
        first: &Self::Object,
        second: &Self::Object,
    ) -> Result<Self::Object, Self::Error>;
    /// 判断真值。 / Test truthiness.
    fn truth(&self, value: &Self::Object) -> Result<bool, Self::Error>;
    /// 格式化箱子约束错误。 / Format a bin constraint error.
    fn constraint_error(
        &self,
        bin: &Self::Object,
        result: &Self::Object,
    ) -> Result<Self::Object, Self::Error>;
    /// 格式化超容量错误。 / Format a capacity error.
    fn capacity_error(&self, bin: &Self::Object) -> Result<Self::Object, Self::Error>;
    /// 格式化箱和物品的组合身份。 / Format a bin-and-item identity.
    fn placement_key(
        &self,
        bin: &Self::Object,
        item: &Self::Object,
    ) -> Result<Self::Object, Self::Error>;
    /// 格式化重复放置错误。 / Format a duplicate-placement error.
    fn duplicate_error(&self, key: &Self::Object) -> Result<Self::Object, Self::Error>;
    /// 格式化重量错误。 / Format a weight error.
    fn weight_error(
        &self,
        total: &Self::Object,
        constraint: &Self::Object,
    ) -> Result<Self::Object, Self::Error>;
    /// 格式化互斥错误。 / Format an exclusion error.
    fn exclusion_error(&self, keys: &Self::Object) -> Result<Self::Object, Self::Error>;
    /// 格式化分组错误。 / Format a grouping error.
    fn grouping_error(
        &self,
        present: &Self::Object,
        expected: &Self::Object,
    ) -> Result<Self::Object, Self::Error>;
}

/// 箱子派生值需要的宿主生成器和数值协议。 /
/// Host generator and numeric protocols for bin-derived values.
pub trait BinMetricHost:
    HeuristicHost + PythonSumBackend<<Self as HeuristicHost>::Object, <Self as HeuristicHost>::Error>
{
    /// 是否使用 CPython 3.14 起的混合数值求和规则。 /
    /// Whether to use CPython 3.14-and-later mixed-number summation.
    fn modern_sum(&self) -> bool;
    /// 构造惰性读取指定字段的生成器。 / Construct a generator that lazily reads the named field.
    fn bin_values(
        &self,
        namespace: &Self::Object,
        items: &Self::Object,
        field: &str,
    ) -> Result<Self::Object, Self::Error>;
    /// 调用宿主减法协议。 / Subtract using host protocols.
    fn subtract(
        &self,
        left: &Self::Object,
        right: &Self::Object,
    ) -> Result<Self::Object, Self::Error>;
    /// 小于等于并保留原比较对象。 / Compare less-or-equal without coercing the result.
    fn less_equal_value(
        &self,
        left: &Self::Object,
        right: &Self::Object,
    ) -> Result<Self::Object, Self::Error>;
}

/// 约束检查需要的宿主生成器协议。 / Host generator protocols for constraint checks.
pub trait ConstraintCheckHost: BinMetricHost {
    /// 构造惰性筛选物品的生成器。 / Construct a generator that lazily filters items.
    fn matching_items(
        &self,
        namespace: &Self::Object,
        iterator: &Self::Object,
        constraint: &Self::Object,
    ) -> Result<Self::Object, Self::Error>;
    /// 构造惰性读取筛选后重量的生成器。 / Construct a generator that lazily reads selected weights.
    fn constraint_weights(
        &self,
        namespace: &Self::Object,
        items: &Self::Object,
    ) -> Result<Self::Object, Self::Error>;
    /// 构造惰性读取物品键的生成器。 / Construct a generator that lazily reads item keys.
    fn constraint_item_keys(
        &self,
        namespace: &Self::Object,
        items: &Self::Object,
    ) -> Result<Self::Object, Self::Error>;
}

/// 装箱流程所需的宿主字面量及解包协议。 /
/// Host literal and unpacking protocols required by the packer.
pub trait PackerHost: HeuristicHost {
    /// 创建字符串常量。 / Create a string constant.
    fn string(&self, value: &str) -> Self::Object;
    /// 按宿主格式协议格式化对象。 / Format an object with the host formatting protocol.
    fn format(&self, value: &Self::Object) -> Result<Self::Object, Self::Error>;
    /// 拼接已格式化的文本。 / Join already formatted text.
    fn join(&self, pieces: &[Self::Object]) -> Result<Self::Object, Self::Error>;
    /// 创建元组字面量。 / Create a tuple literal.
    fn literal_tuple(&self, values: &[Self::Object]) -> Result<Self::Object, Self::Error>;
    /// 按宿主序列解包协议取得二元值。 / Unpack a pair with the host sequence protocol.
    fn unpack_pair(
        &self,
        namespace: &Self::Object,
        value: &Self::Object,
    ) -> Result<(Self::Object, Self::Object), Self::Error>;
}

/// 由 Rust 组合 BPP1D 箱子键 / Compose a BPP1D bin key in Rust.
pub fn bin_key<H: PackerHost>(host: &H, counter: &H::Object) -> Result<H::Object, H::Error> {
    let prefix = host.string("bin_");
    let counter = host.format(counter)?;
    host.join(&[prefix, counter])
}

/// 解派生值所需的宿主生成器协议。 / Host generator protocols for solution-derived values.
pub trait SolutionMetricHost: BinMetricHost {
    /// 构造惰性读取箱子字段的生成器。 / Construct a generator that lazily reads bin fields.
    fn solution_values(
        &self,
        namespace: &Self::Object,
        bins: &Self::Object,
        field: &str,
    ) -> Result<Self::Object, Self::Error>;
    /// 构造惰性计算填充率的生成器。 / Construct a generator that lazily computes fill rates.
    fn rate_values(
        &self,
        namespace: &Self::Object,
        bins: &Self::Object,
        zero: &Self::Object,
    ) -> Result<Self::Object, Self::Error>;
}

/// 上下文查询所需的宿主回调和生成器协议。 / Host callback and generator protocols for context queries.
pub trait ContextQueryHost: HeuristicHost {
    /// 构造目标值访问回调。 / Construct an objective-value callback.
    fn objective_key(&self, namespace: &Self::Object) -> Result<Self::Object, Self::Error>;
    /// 创建空序列最小值异常。 / Create the empty-sequence minimum error.
    fn empty_min_error(&self) -> Self::Error;
    /// 构造惰性筛选约束的生成器。 / Construct a generator that lazily filters constraints.
    fn constraint_values(
        &self,
        namespace: &Self::Object,
        values: &Self::Object,
        item_key: &Self::Object,
    ) -> Result<Self::Object, Self::Error>;
}

/// 批量约束检查所需的宿主生成器协议。 / Host generator protocol for batch constraint checks.
pub trait CheckAllHost: HeuristicHost {
    /// 构造惰性的约束检查结果生成器。 / Construct a lazy constraint-result generator.
    fn check_results(
        &self,
        namespace: &Self::Object,
        checker: &Self::Object,
        iterator: &Self::Object,
        bin: &Self::Object,
        items: &Self::Object,
    ) -> Result<Self::Object, Self::Error>;
}

/// 保留宿主相等比较返回值的协议。 / Host equality protocol that preserves its result object.
pub trait ConstraintPredicateHost: HeuristicHost {
    /// 按宿主协议比较相等并返回原对象。 / Compare for equality and retain the host result object.
    fn equal_value(
        &self,
        left: &Self::Object,
        right: &Self::Object,
    ) -> Result<Self::Object, Self::Error>;
}

/// 复制注册表并写入一个带动态键的对象。 /
/// Copy a registry and insert one object using its dynamic key.
pub fn registry_copy_with_host<H: HeuristicHost>(
    host: &H,
    registry: &H::Object,
    value: &H::Object,
    key_field: &str,
) -> Result<H::Object, H::Error> {
    let next = host.copy_mapping(registry)?;
    let key = host.attr(value, key_field)?;
    host.set_item(&next, &key, value)?;
    Ok(next)
}

/// 按宿主映射键协议查询对象。 / Query an object using host mapping-key semantics.
pub fn registry_get_with_host<H: HeuristicHost>(
    host: &H,
    registry: &H::Object,
    key: &H::Object,
) -> Result<Option<H::Object>, H::Error> {
    if !host.member(registry, key)? {
        return Ok(None);
    }
    host.get_item(registry, key).map(Some)
}

/// 按宿主映射键协议读取对象；缺失键由宿主回调返回。
/// Read an object using host mapping-key semantics, with missing keys handled by a host callback.
pub fn registry_get_or_missing_with_host<H: HeuristicHost>(
    host: &H,
    registry: &H::Object,
    key: &H::Object,
    missing: &H::Object,
) -> Result<H::Object, H::Error> {
    if !host.member(registry, key)? {
        return host.call(missing, &[key.clone()], &[]);
    }
    host.get_item(registry, key)
}

/// 按宿主查询顺序构造公开值快照。 / Construct a public value snapshot in host query order.
pub fn registry_values_with_host<H: HeuristicHost>(
    host: &H,
    registry: &H::Object,
    namespace: &H::Object,
) -> Result<H::Object, H::Error> {
    let values = host.attr(registry, "values")?;
    let values = host.call(&values, &[], &[])?;
    let tuple = host.global_or_builtin(namespace, "tuple")?;
    host.call(&tuple, &[values], &[])
}

/// 使用调用方的长度协议读取注册表大小。 /
/// Read the registry size using the caller's length protocol.
pub fn registry_len_with_host<H: HeuristicHost>(
    host: &H,
    registry: &H::Object,
    namespace: &H::Object,
) -> Result<H::Object, H::Error> {
    let len = host.global_or_builtin(namespace, "len")?;
    host.call(&len, &[registry.clone()], &[])
}

/// 复制注册表的公开快照。 / Copy the public registry snapshot.
pub fn registry_snapshot_with_host<H: HeuristicHost>(
    host: &H,
    registry: &H::Object,
) -> Result<H::Object, H::Error> {
    host.copy_mapping(registry)
}

/// 按宿主比较与回调协议选择映射中的最小目标值。 /
/// Choose the minimum objective in a mapping with host comparisons and callbacks.
pub fn best_solution_in_mapping_with_host<H: ContextQueryHost>(
    host: &H,
    solutions: &H::Object,
    namespace: &H::Object,
) -> Result<Option<H::Object>, H::Error> {
    if !host.truth(solutions)? {
        return Ok(None);
    }
    let min = host.global_or_builtin(namespace, "min")?;
    let values = host.attr(solutions, "values")?;
    let values = host.call(&values, &[], &[])?;
    if !host.is_builtin(&min, "min")? {
        let key = host.objective_key(namespace)?;
        return host.call(&min, &[values], &[("key", &key)]).map(Some);
    }
    let values = host.iter(&values)?;
    let Some(mut best) = host.next(&values)? else {
        return Err(host.empty_min_error());
    };
    let mut best_key = host.attr(&best, "objective_value")?;
    while let Some(candidate) = host.next(&values)? {
        let key = host.attr(&candidate, "objective_value")?;
        if host.less(&key, &best_key)? {
            best = candidate;
            best_key = key;
        }
    }
    Ok(Some(best))
}

/// 按宿主比较协议判断约束类型。 / Compare a constraint type using host equality semantics.
pub fn constraint_predicate_with_host<H: ConstraintPredicateHost>(
    host: &H,
    constraint: &H::Object,
    namespace: &H::Object,
    kind: &str,
) -> Result<H::Object, H::Error> {
    let actual = host.attr(constraint, "constraint_type")?;
    let constraint_type = host.global(namespace, "ConstraintType")?;
    let expected = host.attr(&constraint_type, kind)?;
    host.equal_value(&actual, &expected)
}

/// 按宿主比较与回调协议选择最小目标值。 / Choose the minimum objective with host comparisons and callbacks.
pub fn best_solution_with_host<H: ContextQueryHost>(
    host: &H,
    context: &H::Object,
    namespace: &H::Object,
) -> Result<Option<H::Object>, H::Error> {
    let solutions = host.attr(context, "solutions")?;
    best_solution_in_mapping_with_host(host, &solutions, namespace)
}

/// 惰性取得下一个包含物品的约束。 / Lazily find the next constraint containing an item.
pub fn next_matching_constraint_with_host<H: HeuristicHost>(
    host: &H,
    iterator: &H::Object,
    item_key: &H::Object,
) -> Result<Option<H::Object>, H::Error> {
    while let Some(constraint) = host.next(iterator)? {
        let keys = host.attr(&constraint, "item_keys")?;
        if host.member(&keys, item_key)? {
            return Ok(Some(constraint));
        }
    }
    Ok(None)
}

/// 惰性取得下一个符合约束的物品。 / Lazily find the next item matching a constraint.
pub fn next_matching_item_with_host<H: HeuristicHost>(
    host: &H,
    iterator: &H::Object,
    constraint: &H::Object,
) -> Result<Option<H::Object>, H::Error> {
    while let Some(item) = host.next(iterator)? {
        let key = host.attr(&item, "item_key")?;
        let keys = host.attr(constraint, "item_keys")?;
        if host.member(&keys, &key)? {
            return Ok(Some(item));
        }
    }
    Ok(None)
}

/// 按宿主成员与生成器协议查询约束。 / Query constraints with host membership and generator semantics.
pub fn constraints_by_item_with_host<H: ContextQueryHost>(
    host: &H,
    context: &H::Object,
    item_key: &H::Object,
    namespace: &H::Object,
) -> Result<H::Object, H::Error> {
    let constraints = host.attr(context, "constraints")?;
    constraints_in_mapping_by_item_with_host(host, &constraints, item_key, namespace)
}

/// 按宿主成员与生成器协议查询映射中包含物品的约束。 /
/// Query constraints containing an item from a mapping using host membership and generators.
pub fn constraints_in_mapping_by_item_with_host<H: ContextQueryHost>(
    host: &H,
    constraints: &H::Object,
    item_key: &H::Object,
    namespace: &H::Object,
) -> Result<H::Object, H::Error> {
    let tuple = host.global_or_builtin(namespace, "tuple")?;
    let values = host.attr(&constraints, "values")?;
    let values = host.call(&values, &[], &[])?;
    let filtered = host.constraint_values(namespace, &values, item_key)?;
    host.call(&tuple, &[filtered], &[])
}

/// 以原有调用顺序执行首次适应递减装箱。 /
/// Execute first-fit decreasing packing in the original host call order.
pub fn pack_with_host<H: PackerHost>(
    host: &H,
    packer: &H::Object,
    items: &H::Object,
    namespace: &H::Object,
    mode: PythonSortMode,
    details: bool,
    zero: &H::Object,
    tolerance: &H::Object,
) -> Result<H::Object, H::Error> {
    if !host.truth(items)? {
        let solution_class = host.global(namespace, "Solution")?;
        let create = host.attr(&solution_class, "create")?;
        let solution = host.call(&create, &[], &[("solution_key", &host.string("empty"))])?;
        return if details {
            let empty = host.literal_tuple(&[])?;
            host.pair(&solution, &empty)
        } else {
            Ok(solution)
        };
    }

    let sorted = sort_by_width_with_host(host, items, namespace, mode)?;
    let bins = host.list();
    let results = host.list();
    let sorted = host.iter(&sorted)?;
    while let Some(item) = host.next(&sorted)? {
        let mut placed = false;
        let enumerate = host.global_or_builtin(namespace, "enumerate")?;
        let indexed = host.call(&enumerate, &[bins.clone()], &[])?;
        let indexed = host.iter(&indexed)?;
        while let Some(entry) = host.next(&indexed)? {
            let (index, bin) = host.unpack_pair(namespace, &entry)?;
            let width = host.attr(&item, "width")?;
            let remaining = host.attr(&bin, "remaining_capacity")?;
            let limit = host.add(&remaining, tolerance)?;
            if host.less_equal(&width, &limit)? {
                let old_items = host.attr(&bin, "items")?;
                let singleton = host.literal_tuple(&[item.clone()])?;
                let new_items = host.add(&old_items, &singleton)?;
                let position = host.attr(&bin, "used_capacity")?;
                let bin_class = host.global(namespace, "Bin")?;
                let create = host.attr(&bin_class, "create")?;
                let key = host.attr(&bin, "bin_key")?;
                let capacity = host.attr(&bin, "capacity")?;
                let replacement = host.call(
                    &create,
                    &[],
                    &[
                        ("bin_key", &key),
                        ("capacity", &capacity),
                        ("items", &new_items),
                    ],
                )?;
                host.set_item(&bins, &index, &replacement)?;

                let result_class = host.global(namespace, "PackingResult")?;
                let create = host.attr(&result_class, "create")?;
                let key = host.attr(&bin, "bin_key")?;
                let result = host.call(
                    &create,
                    &[],
                    &[("item", &item), ("bin_key", &key), ("position", &position)],
                )?;
                host.append(&results, &result)?;
                placed = true;
                break;
            }
        }
        if !placed {
            let len = host.global_or_builtin(namespace, "len")?;
            let counter = host.call(&len, &[bins.clone()], &[])?;
            let bin_class = host.global(namespace, "Bin")?;
            let create = host.attr(&bin_class, "create")?;
            let key = bin_key(host, &counter)?;
            let capacity = host.attr(packer, "bin_capacity")?;
            let singleton = host.literal_tuple(&[item.clone()])?;
            let new_bin = host.call(
                &create,
                &[],
                &[
                    ("bin_key", &key),
                    ("capacity", &capacity),
                    ("items", &singleton),
                ],
            )?;
            host.append(&bins, &new_bin)?;

            let result_class = host.global(namespace, "PackingResult")?;
            let create = host.attr(&result_class, "create")?;
            let key = host.attr(&new_bin, "bin_key")?;
            let result = host.call(
                &create,
                &[],
                &[("item", &item), ("bin_key", &key), ("position", zero)],
            )?;
            host.append(&results, &result)?;
        }
    }

    let solution_class = host.global(namespace, "Solution")?;
    let create = host.attr(&solution_class, "create")?;
    let tuple = host.global_or_builtin(namespace, "tuple")?;
    let final_bins = host.call(&tuple, &[bins.clone()], &[])?;
    let float = host.global_or_builtin(namespace, "float")?;
    let len = host.global_or_builtin(namespace, "len")?;
    let count = host.call(&len, &[bins], &[])?;
    let objective = host.call(&float, &[count], &[])?;
    let solution = host.call(
        &create,
        &[],
        &[
            ("solution_key", &host.string("ffd_solution")),
            ("bins", &final_bins),
            ("objective_value", &objective),
        ],
    )?;
    if details {
        let tuple = host.global_or_builtin(namespace, "tuple")?;
        let results = host.call(&tuple, &[results], &[])?;
        host.pair(&solution, &results)
    } else {
        Ok(solution)
    }
}

/// 按宿主协议惰性汇总箱内字段。 / Lazily sum one bin-item field using host protocols.
pub fn bin_sum_with_host<H: BinMetricHost>(
    host: &H,
    bin: &H::Object,
    namespace: &H::Object,
    field: &str,
) -> Result<H::Object, H::Error> {
    let sum = host.global_or_builtin(namespace, "sum")?;
    let items = host.attr(bin, "items")?;
    let values = host.bin_values(namespace, &items, field)?;
    sum_with_host(host, &sum, &values)
}

fn sum_with_host<H: BinMetricHost>(
    host: &H,
    sum: &H::Object,
    values: &H::Object,
) -> Result<H::Object, H::Error> {
    if !host.is_builtin(&sum, "sum")? {
        return host.call(sum, &[values.clone()], &[]);
    }
    let iterator = host.iter(values)?;
    let mut state = PythonSum::new();
    let modern = host.modern_sum();
    while let Some(value) = host.next(&iterator)? {
        state = state.add(host, &value, modern)?;
    }
    state.finish(host)
}

/// 按宿主长度协议查询箱子数量。 / Read bin count using the host length protocol.
pub fn solution_count_with_host<H: HeuristicHost>(
    host: &H,
    solution: &H::Object,
    namespace: &H::Object,
) -> Result<H::Object, H::Error> {
    let len = host.global_or_builtin(namespace, "len")?;
    let bins = host.attr(solution, "bins")?;
    host.call(&len, &[bins], &[])
}

/// 按宿主求和协议惰性汇总箱子字段。 / Lazily sum one bin field with host semantics.
pub fn solution_sum_with_host<H: SolutionMetricHost>(
    host: &H,
    solution: &H::Object,
    namespace: &H::Object,
    field: &str,
) -> Result<H::Object, H::Error> {
    let sum = host.global_or_builtin(namespace, "sum")?;
    let bins = host.attr(solution, "bins")?;
    let values = host.solution_values(namespace, &bins, field)?;
    sum_with_host(host, &sum, &values)
}

/// 惰性取得下一个正容量箱子的填充率。 / Lazily read the next positive-capacity bin's fill rate.
pub fn next_solution_rate_with_host<H: HeuristicHost>(
    host: &H,
    iterator: &H::Object,
    zero: &H::Object,
) -> Result<Option<H::Object>, H::Error> {
    while let Some(bin) = host.next(iterator)? {
        let capacity = host.attr(&bin, "capacity")?;
        if host.greater(&capacity, zero)? {
            let used = host.attr(&bin, "used_capacity")?;
            let capacity = host.attr(&bin, "capacity")?;
            return host.divide(&used, &capacity).map(Some);
        }
    }
    Ok(None)
}

/// 按原有惰性与数值协议计算平均填充率。 / Compute mean fill rate using original lazy and numeric protocols.
pub fn solution_average_with_host<H: SolutionMetricHost>(
    host: &H,
    solution: &H::Object,
    namespace: &H::Object,
    zero: &H::Object,
) -> Result<H::Object, H::Error> {
    let bins = host.attr(solution, "bins")?;
    if !host.truth(&bins)? {
        return Ok(zero.clone());
    }
    let tuple = host.global_or_builtin(namespace, "tuple")?;
    let bins = host.attr(solution, "bins")?;
    let values = host.rate_values(namespace, &bins, zero)?;
    let rates = host.call(&tuple, &[values], &[])?;
    if !host.truth(&rates)? {
        return Ok(zero.clone());
    }
    let sum = host.global_or_builtin(namespace, "sum")?;
    let total = sum_with_host(host, &sum, &rates)?;
    let len = host.global_or_builtin(namespace, "len")?;
    let count = host.call(&len, &[rates], &[])?;
    host.divide(&total, &count)
}

/// 计算剩余容量并保留宿主 `max` 与减法协议。 /
/// Compute remaining capacity with host `max` and subtraction protocols.
pub fn bin_remaining_with_host<H: BinMetricHost>(
    host: &H,
    bin: &H::Object,
    namespace: &H::Object,
    zero: &H::Object,
) -> Result<H::Object, H::Error> {
    let maximum = host.global_or_builtin(namespace, "max")?;
    let capacity = host.attr(bin, "capacity")?;
    let used = host.attr(bin, "used_capacity")?;
    let difference = match (
        HeuristicHost::exact_float(host, &capacity)?,
        HeuristicHost::exact_float(host, &used)?,
    ) {
        (Some(capacity), Some(used)) => HeuristicHost::float(host, capacity - used),
        _ => host.subtract(&capacity, &used)?,
    };
    if host.is_builtin(&maximum, "max")? {
        if host.greater(&difference, zero)? {
            Ok(difference)
        } else {
            Ok(zero.clone())
        }
    } else {
        host.call(&maximum, &[zero.clone(), difference], &[])
    }
}

/// 判断箱子是否已满，保留宿主比较结果。 / Test whether a bin is full without coercing comparisons.
pub fn bin_is_full_with_host<H: BinMetricHost>(
    host: &H,
    bin: &H::Object,
    tolerance: &H::Object,
) -> Result<H::Object, H::Error> {
    let remaining = host.attr(bin, "remaining_capacity")?;
    match (
        HeuristicHost::exact_float(host, &remaining)?,
        HeuristicHost::exact_float(host, tolerance)?,
    ) {
        (Some(remaining), Some(tolerance)) => Ok(host.boolean(remaining <= tolerance)),
        _ => host.less_equal_value(&remaining, tolerance),
    }
}

/// 按宿主长度协议读取物品数量。 / Read item count with the host length protocol.
pub fn bin_item_count_with_host<H: HeuristicHost>(
    host: &H,
    bin: &H::Object,
    namespace: &H::Object,
) -> Result<H::Object, H::Error> {
    let len = host.global_or_builtin(namespace, "len")?;
    let items = host.attr(bin, "items")?;
    host.call(&len, &[items], &[])
}

/// 计算物品面积并保留宿主数值协议。 / Compute item area while preserving host numeric protocols.
pub fn item_area_with_host<H: HeuristicHost>(
    host: &H,
    item: &H::Object,
) -> Result<H::Object, H::Error> {
    let width = host.attr(item, "width")?;
    let height = host.attr(item, "height")?;
    match (host.exact_float(&width)?, host.exact_float(&height)?) {
        (Some(width), Some(height)) => Ok(host.float(width * height)),
        _ => host.multiply(&width, &height),
    }
}

/// 计算结束位置并保留宿主数值协议。 / Compute the end position with host numeric protocols.
pub fn packing_result_end_with_host<H: HeuristicHost>(
    host: &H,
    result: &H::Object,
) -> Result<H::Object, H::Error> {
    let position = host.attr(result, "position")?;
    let item = host.attr(result, "item")?;
    let width = host.attr(&item, "width")?;
    match (host.exact_float(&position)?, host.exact_float(&width)?) {
        (Some(position), Some(width)) => Ok(host.float(position + width)),
        _ => host.add(&position, &width),
    }
}

/// 按宿主协议惰性分组并合并物品。 / Lazily group and merge items using host protocols.
pub fn merge_duplicates_with_host<H: BinMetricHost>(
    host: &H,
    merger: &H::Object,
    items: &H::Object,
    namespace: &H::Object,
) -> Result<H::Object, H::Error> {
    let groups = host.dictionary();
    let items = host.iter(items)?;
    while let Some(item) = host.next(&items)? {
        let mut dimensions = Vec::with_capacity(2);
        for name in ["width", "height"] {
            let round = host.global_or_builtin(namespace, "round")?;
            let dimension = host.attr(&item, name)?;
            let tolerance = host.attr(merger, "tolerance")?;
            let scaled = host.divide(&dimension, &tolerance)?;
            let rounded = host.call(&round, &[scaled], &[])?;
            let tolerance = host.attr(merger, "tolerance")?;
            dimensions.push(host.multiply(&rounded, &tolerance)?);
        }
        let key = host.pair(&dimensions[0], &dimensions[1])?;
        if !host.member(&groups, &key)? {
            host.set_item(&groups, &key, &host.list())?;
        }
        let group = host.get_item(&groups, &key)?;
        host.append(&group, &item)?;
    }

    let merged = host.list();
    let values = host.attr(&groups, "values")?;
    let values = host.call(&values, &[], &[])?;
    let values = host.iter(&values)?;
    while let Some(group) = host.next(&values)? {
        let first = host.first(&group)?;
        let sum = host.global_or_builtin(namespace, "sum")?;
        let weights = host.weight_values(namespace, &group)?;
        let total = sum_with_host(host, &sum, &weights)?;
        let item_class = host.global(namespace, "Item")?;
        let create = host.attr(&item_class, "create")?;
        let key = host.attr(&first, "item_key")?;
        let width = host.attr(&first, "width")?;
        let height = host.attr(&first, "height")?;
        let item = host.call(
            &create,
            &[],
            &[
                ("item_key", &key),
                ("width", &width),
                ("height", &height),
                ("weight", &total),
            ],
        )?;
        host.append(&merged, &item)?;
    }
    let tuple = host.global_or_builtin(namespace, "tuple")?;
    host.call(&tuple, &[merged], &[])
}

/// 延迟筛选下一个可装入的物品。 / Lazily find the next fitting item.
pub fn next_fitting_with_host<H: HeuristicHost>(
    host: &H,
    merger: &H::Object,
    iterator: &H::Object,
    capacity: &H::Object,
) -> Result<Option<H::Object>, H::Error> {
    while let Some(item) = host.next(iterator)? {
        let width = host.attr(&item, "width")?;
        let tolerance = host.attr(merger, "tolerance")?;
        let limit = host.add(capacity, &tolerance)?;
        if host.less_equal(&width, &limit)? {
            return Ok(Some(item));
        }
    }
    Ok(None)
}

/// 按宿主生成器与数值协议筛选物品。 / Filter items using host generator and numeric protocols.
pub fn filter_fit_with_host<H: HeuristicHost>(
    host: &H,
    merger: &H::Object,
    items: &H::Object,
    capacity: &H::Object,
    namespace: &H::Object,
) -> Result<H::Object, H::Error> {
    let tuple = host.global_or_builtin(namespace, "tuple")?;
    let iterator = host.iter(items)?;
    let values = host.filtered_values(merger, &iterator, capacity, namespace)?;
    host.call(&tuple, &[values], &[])
}

struct HostWidthKey<'a, H: HeuristicHost> {
    host: &'a H,
    item: H::Object,
    key: H::Object,
}

impl<H: HeuristicHost> Clone for HostWidthKey<'_, H> {
    fn clone(&self) -> Self {
        Self {
            host: self.host,
            item: self.item.clone(),
            key: self.key.clone(),
        }
    }
}

impl<H: HeuristicHost> TryPythonSortable for HostWidthKey<'_, H> {
    type Error = H::Error;

    fn try_python_less(&self, right: &Self) -> Result<bool, Self::Error> {
        self.host.less(&self.key, &right.key)
    }
}

/// 按宿主比较协议稳定降序排列物品。 / Stably sort items by descending width using host comparisons.
pub fn sort_by_width_with_host<H: HeuristicHost>(
    host: &H,
    items: &H::Object,
    namespace: &H::Object,
    mode: PythonSortMode,
) -> Result<H::Object, H::Error> {
    let tuple = host.global_or_builtin(namespace, "tuple")?;
    let sorted = host.global_or_builtin(namespace, "sorted")?;
    if !host.is_builtin(&sorted, "sorted")? {
        let key = host.width_key(namespace)?;
        let reverse = host.boolean(true);
        let result = host.call(
            &sorted,
            &[items.clone()],
            &[("key", &key), ("reverse", &reverse)],
        )?;
        return host.call(&tuple, &[result], &[]);
    }

    let input = host.list_from_iterable(items)?;
    let iterator = host.iter(&input)?;
    let mut entries = Vec::new();
    while let Some(item) = host.next(&iterator)? {
        let key = host.attr(&item, "width")?;
        entries.push(HostWidthKey { host, item, key });
    }
    entries.reverse();
    try_python_list_sort_with_mode(&mut entries, mode)?;
    entries.reverse();
    let result = host.list();
    for entry in entries {
        host.append(&result, &entry.item)?;
    }
    host.call(&tuple, &[result], &[])
}

fn register_context_with_host<H: HeuristicHost>(
    host: &H,
    context: &H::Object,
    value: &H::Object,
    namespace: &H::Object,
    field: &str,
    key_field: &str,
    context_name: &str,
) -> Result<H::Object, H::Error> {
    let dict = host.global_or_builtin(namespace, "dict")?;
    let values = host.attr(context, field)?;
    let values = host.call(&dict, &[values], &[])?;
    let key = host.attr(value, key_field)?;
    host.set_item(&values, &key, value)?;
    let context_class = host.global_or_builtin(namespace, context_name)?;
    host.call(&context_class, &[], &[(field, &values)])
}

/// 按宿主字典协议注册物品。 / Register an item with host dictionary semantics.
pub fn register_with_host<H: HeuristicHost>(
    host: &H,
    context: &H::Object,
    item: &H::Object,
    namespace: &H::Object,
) -> Result<H::Object, H::Error> {
    register_context_with_host(
        host,
        context,
        item,
        namespace,
        "items",
        "item_key",
        "ItemContext",
    )
}

/// 按宿主字典协议注册约束。 / Register a constraint with host dictionary semantics.
pub fn register_constraint_with_host<H: HeuristicHost>(
    host: &H,
    context: &H::Object,
    constraint: &H::Object,
    namespace: &H::Object,
) -> Result<H::Object, H::Error> {
    register_context_with_host(
        host,
        context,
        constraint,
        namespace,
        "constraints",
        "constraint_key",
        "ConstraintContext",
    )
}

/// 按宿主字典协议注册解。 / Register a solution with host dictionary semantics.
pub fn register_solution_with_host<H: HeuristicHost>(
    host: &H,
    context: &H::Object,
    solution: &H::Object,
    namespace: &H::Object,
) -> Result<H::Object, H::Error> {
    register_context_with_host(
        host,
        context,
        solution,
        namespace,
        "solutions",
        "solution_key",
        "SolutionContext",
    )
}

/// 逐项动态调用注册方法。 / Dispatch registration dynamically for each item.
pub fn register_many_with_host<H: HeuristicHost>(
    host: &H,
    context: &H::Object,
    items: &H::Object,
) -> Result<H::Object, H::Error> {
    let mut context = context.clone();
    let iterator = host.iter(items)?;
    while let Some(item) = host.next(&iterator)? {
        let register = host.attr(&context, "register")?;
        context = host.call(&register, &[item], &[])?;
    }
    Ok(context)
}

/// 按公开合同调用注册、合并、装箱与验证。 /
/// Call registration, merging, packing and validation in public-contract order.
pub fn execute_with_host<H: HeuristicHost>(
    host: &H,
    service: &H::Object,
    request: &H::Object,
    namespace: &H::Object,
) -> Result<(H::Object, H::Object, H::Object), H::Error> {
    let context = host.attr(service, "item_context")?;
    let register = host.attr(&context, "register_many")?;
    let request_items = host.attr(request, "items")?;
    let context = host.call(&register, &[request_items], &[])?;

    let merger = host.attr(service, "merger")?;
    let merge = host.attr(&merger, "merge_duplicates")?;
    let get_all = host.attr(&context, "get_all")?;
    let registered = host.call(&get_all, &[], &[])?;
    let merged = host.call(&merge, &[registered], &[])?;

    let packer_class = host.global(namespace, "BinPacker")?;
    let create = host.attr(&packer_class, "create")?;
    let capacity = host.attr(request, "bin_capacity")?;
    let packer = host.call(&create, &[], &[("bin_capacity", &capacity)])?;
    let pack = host.attr(&packer, "pack")?;
    let solution = host.call(&pack, &[merged.clone()], &[])?;

    let validator = host.attr(service, "validator")?;
    let validate = host.attr(&validator, "validate")?;
    let constraints = host.attr(request, "constraints")?;
    let report = host.call(
        &validate,
        &[],
        &[
            ("solution", &solution),
            ("items", &merged),
            ("constraints", &constraints),
        ],
    )?;
    Ok((solution, report, context))
}

/// 按公开合同检查每个箱子的用户约束。 / Check each bin's user constraints in contract order.
pub fn constraint_errors_with_host<H: HeuristicHost>(
    host: &H,
    validator: &H::Object,
    solution: &H::Object,
    items: &H::Object,
    constraints: &H::Object,
) -> Result<H::Object, H::Error> {
    let errors = host.list();
    let bins = host.attr(solution, "bins")?;
    let bins = host.iter(&bins)?;
    while let Some(bin) = host.next(&bins)? {
        let checker = host.attr(validator, "checker")?;
        let check_all = host.attr(&checker, "check_all")?;
        let results = host.call(
            &check_all,
            &[],
            &[
                ("constraints", constraints),
                ("bin_", &bin),
                ("items", items),
            ],
        )?;
        let results = host.iter(&results)?;
        while let Some(result) = host.next(&results)? {
            let satisfied = host.attr(&result, "satisfied")?;
            if !host.truth(&satisfied)? {
                let message = host.constraint_error(&bin, &result)?;
                host.append(&errors, &message)?;
            }
        }
    }
    Ok(errors)
}

/// 按宿主数值和格式协议检查容量。 / Check capacities with host numeric and formatting protocols.
pub fn capacity_errors_with_host<H: HeuristicHost>(
    host: &H,
    solution: &H::Object,
) -> Result<H::Object, H::Error> {
    let errors = host.list();
    let bins = host.attr(solution, "bins")?;
    let bins = host.iter(&bins)?;
    while let Some(bin) = host.next(&bins)? {
        let used = host.attr(&bin, "used_capacity")?;
        let capacity = host.attr(&bin, "capacity")?;
        let limit = host.add(&capacity, &host.float(1e-9))?;
        if host.greater(&used, &limit)? {
            let message = host.capacity_error(&bin)?;
            host.append(&errors, &message)?;
        }
    }
    Ok(errors)
}

/// 按宿主身份和集合协议检查重复放置。 / Check duplicate placements with host identity and set protocols.
pub fn duplicate_errors_with_host<H: HeuristicHost>(
    host: &H,
    solution: &H::Object,
) -> Result<H::Object, H::Error> {
    let seen = host.set()?;
    duplicate_errors_with_seen(host, solution, &seen)
}

fn duplicate_errors_with_seen<H: HeuristicHost>(
    host: &H,
    solution: &H::Object,
    seen: &H::Object,
) -> Result<H::Object, H::Error> {
    let errors = host.list();
    let bins = host.attr(solution, "bins")?;
    let bins = host.iter(&bins)?;
    while let Some(bin) = host.next(&bins)? {
        let items = host.attr(&bin, "items")?;
        let items = host.iter(&items)?;
        while let Some(item) = host.next(&items)? {
            let key = host.placement_key(&bin, &item)?;
            if host.member(seen, &key)? {
                let message = host.duplicate_error(&key)?;
                host.append(&errors, &message)?;
            }
            let add = host.attr(seen, "add")?;
            host.call(&add, &[key], &[])?;
        }
    }
    Ok(errors)
}

/// 按宿主集合协议检查重复放置。 / Check duplicate placements with host set semantics.
pub fn duplicate_errors_protocol_with_host<H: HeuristicHost>(
    host: &H,
    solution: &H::Object,
    namespace: &H::Object,
) -> Result<H::Object, H::Error> {
    let set = host.global_or_builtin(namespace, "set")?;
    let seen = host.call(&set, &[], &[])?;
    duplicate_errors_with_seen(host, solution, &seen)
}

/// 按原顺序动态调用验证阶段并汇总结果。 /
/// Dynamically call validation stages and aggregate their results in original order.
pub fn validate_with_host<H: HeuristicHost>(
    host: &H,
    validator: &H::Object,
    solution: &H::Object,
    items: &H::Object,
    constraints: &H::Object,
) -> Result<(bool, H::Object), H::Error> {
    let errors = validation_errors_with_host(host, validator, solution, items, constraints)?;
    let valid = !host.truth(&errors)?;
    Ok((valid, host.tuple(&errors)?))
}

fn validation_errors_with_host<H: HeuristicHost>(
    host: &H,
    validator: &H::Object,
    solution: &H::Object,
    items: &H::Object,
    constraints: &H::Object,
) -> Result<H::Object, H::Error> {
    let errors = host.list();
    let capacity = host.attr(validator, "_check_capacity")?;
    let capacity = host.call(&capacity, &[solution.clone()], &[])?;
    host.extend(&errors, &capacity)?;
    let duplicates = host.attr(validator, "_check_duplicates")?;
    let duplicates = host.call(&duplicates, &[solution.clone()], &[])?;
    host.extend(&errors, &duplicates)?;
    let check = host.attr(validator, "_check_constraints")?;
    let constraint_errors = host.call(
        &check,
        &[],
        &[
            ("solution", solution),
            ("items", items),
            ("constraints", constraints),
        ],
    )?;
    host.extend(&errors, &constraint_errors)?;
    Ok(errors)
}

/// 按宿主协议构造验证报告。 / Construct a validation report with host semantics.
pub fn validate_report_with_host<H: HeuristicHost>(
    host: &H,
    validator: &H::Object,
    solution: &H::Object,
    items: &H::Object,
    constraints: &H::Object,
    namespace: &H::Object,
) -> Result<H::Object, H::Error> {
    let errors = validation_errors_with_host(host, validator, solution, items, constraints)?;
    let has_errors = host.truth(&errors)?;
    let report = host.global_or_builtin(namespace, "ValidationReport")?;
    if has_errors {
        let fail = host.attr(&report, "fail")?;
        let tuple = host.global_or_builtin(namespace, "tuple")?;
        let errors = host.call(&tuple, &[errors], &[])?;
        host.call(&fail, &[], &[("errors", &errors)])
    } else {
        let ok = host.attr(&report, "ok")?;
        host.call(&ok, &[], &[])
    }
}

/// 惰性调用下一条约束的检查器。 / Lazily invoke the checker for the next constraint.
pub fn next_check_result_with_host<H: HeuristicHost>(
    host: &H,
    checker: &H::Object,
    iterator: &H::Object,
    bin: &H::Object,
    items: &H::Object,
) -> Result<Option<H::Object>, H::Error> {
    let Some(constraint) = host.next(iterator)? else {
        return Ok(None);
    };
    let check = host.attr(checker, "check")?;
    host.call(
        &check,
        &[],
        &[("constraint", &constraint), ("bin_", bin), ("items", items)],
    )
    .map(Some)
}

/// 为每条约束动态调用检查器。 / Dynamically invoke the checker for each constraint.
pub fn check_all_with_host<H: HeuristicHost>(
    host: &H,
    checker: &H::Object,
    constraints: &H::Object,
    bin: &H::Object,
    items: &H::Object,
) -> Result<H::Object, H::Error> {
    let results = host.list();
    let constraints = host.iter(constraints)?;
    while let Some(result) = next_check_result_with_host(host, checker, &constraints, bin, items)? {
        host.append(&results, &result)?;
    }
    host.tuple(&results)
}

/// 按宿主生成器协议检查约束。 / Check constraints with host generator semantics.
pub fn check_all_protocol_with_host<H: CheckAllHost>(
    host: &H,
    checker: &H::Object,
    constraints: &H::Object,
    bin: &H::Object,
    items: &H::Object,
    namespace: &H::Object,
) -> Result<H::Object, H::Error> {
    let tuple = host.global_or_builtin(namespace, "tuple")?;
    let iterator = host.iter(constraints)?;
    let results = host.check_results(namespace, checker, &iterator, bin, items)?;
    host.call(&tuple, &[results], &[])
}

/// 按约束类型动态调用对应检查方法。 / Dispatch to the check method for the constraint type.
pub fn check_with_host<H: HeuristicHost>(
    host: &H,
    checker: &H::Object,
    constraint: &H::Object,
    bin: &H::Object,
    namespace: &H::Object,
) -> Result<H::Object, H::Error> {
    for (kind, method) in [
        ("WEIGHT_LIMIT", "_check_weight_limit"),
        ("ITEM_EXCLUSION", "_check_item_exclusion"),
        ("ITEM_GROUPING", "_check_item_grouping"),
    ] {
        let actual = host.attr(constraint, "constraint_type")?;
        let constraint_type = host.global(namespace, "ConstraintType")?;
        let expected = host.attr(&constraint_type, kind)?;
        if host.equal(&actual, &expected)? {
            let check = host.attr(checker, method)?;
            return host.call(&check, &[], &[("constraint", constraint), ("bin_", bin)]);
        }
    }
    let result = host.global(namespace, "CheckResult")?;
    let ok = host.attr(&result, "ok")?;
    host.call(&ok, &[], &[])
}

fn check_ok<H: HeuristicHost>(host: &H, namespace: &H::Object) -> Result<H::Object, H::Error> {
    let result = host.global(namespace, "CheckResult")?;
    let ok = host.attr(&result, "ok")?;
    host.call(&ok, &[], &[])
}

fn check_fail_factory<H: HeuristicHost>(
    host: &H,
    namespace: &H::Object,
) -> Result<H::Object, H::Error> {
    let result = host.global(namespace, "CheckResult")?;
    host.attr(&result, "fail")
}

/// 使用宿主数值和容器协议检查重量上限。 / Check the weight limit with host numeric and container protocols.
pub fn check_weight_with_host<H: ConstraintCheckHost>(
    host: &H,
    checker: &H::Object,
    constraint: &H::Object,
    bin: &H::Object,
    namespace: &H::Object,
) -> Result<H::Object, H::Error> {
    let tuple = host.global_or_builtin(namespace, "tuple")?;
    let items = host.attr(bin, "items")?;
    let items = host.iter(&items)?;
    let items = host.matching_items(namespace, &items, constraint)?;
    let matched = host.call(&tuple, &[items], &[])?;
    let sum = host.global_or_builtin(namespace, "sum")?;
    let weights = host.constraint_weights(namespace, &matched)?;
    let total = sum_with_host(host, &sum, &weights)?;
    let maximum = host.attr(constraint, "max_value")?;
    let tolerance = host.attr(checker, "tolerance")?;
    let limit = HeuristicHost::add(host, &maximum, &tolerance)?;
    if host.less_equal(&total, &limit)? {
        return check_ok(host, namespace);
    }
    let fail = check_fail_factory(host, namespace)?;
    let message = host.weight_error(&total, constraint)?;
    host.call(&fail, &[], &[("message", &message)])
}

/// 使用宿主容器和格式协议检查互斥。 / Check exclusions with host container and formatting protocols.
pub fn check_exclusion_with_host<H: ConstraintCheckHost>(
    host: &H,
    constraint: &H::Object,
    bin: &H::Object,
    namespace: &H::Object,
) -> Result<H::Object, H::Error> {
    let tuple = host.global_or_builtin(namespace, "tuple")?;
    let items = host.attr(bin, "items")?;
    let items = host.iter(&items)?;
    let items = host.matching_items(namespace, &items, constraint)?;
    let keys = host.constraint_item_keys(namespace, &items)?;
    let found = host.call(&tuple, &[keys], &[])?;
    let len = host.global_or_builtin(namespace, "len")?;
    let length = host.call(&len, &[found.clone()], &[])?;
    let one = PythonSumBackend::integer(host, 1)?;
    if host.less_equal(&length, &one)? {
        return check_ok(host, namespace);
    }
    let fail = check_fail_factory(host, namespace)?;
    let message = host.exclusion_error(&found)?;
    host.call(&fail, &[], &[("message", &message)])
}

/// 使用宿主集合和格式协议检查分组。 / Check grouping with host set and formatting protocols.
pub fn check_grouping_with_host<H: ConstraintCheckHost>(
    host: &H,
    constraint: &H::Object,
    bin: &H::Object,
    namespace: &H::Object,
) -> Result<H::Object, H::Error> {
    let frozenset = host.global_or_builtin(namespace, "frozenset")?;
    let items = host.attr(bin, "items")?;
    let keys = host.constraint_item_keys(namespace, &items)?;
    let bin_keys = host.call(&frozenset, &[keys], &[])?;
    let frozenset = host.global_or_builtin(namespace, "frozenset")?;
    let group_keys = host.attr(constraint, "item_keys")?;
    let group_keys = host.call(&frozenset, &[group_keys], &[])?;
    let present = host.intersection(&bin_keys, &group_keys)?;
    if !host.truth(&present)? || host.equal(&present, &group_keys)? {
        return check_ok(host, namespace);
    }
    let len = host.global_or_builtin(namespace, "len")?;
    let present_length = host.call(&len, &[present.clone()], &[])?;
    let zero = PythonSumBackend::integer(host, 0)?;
    if host.less(&zero, &present_length)? {
        let len = host.global_or_builtin(namespace, "len")?;
        let group_length = host.call(&len, &[group_keys.clone()], &[])?;
        if host.less(&present_length, &group_length)? {
            let fail = check_fail_factory(host, namespace)?;
            let message = host.grouping_error(&present, &group_keys)?;
            return host.call(&fail, &[], &[("message", &message)]);
        }
    }
    check_ok(host, namespace)
}

/// 调用 DTO 转换和注入的装箱器。 / Invoke DTO conversions and the injected packer.
pub fn solve_adapter_with_host<H: HeuristicHost>(
    host: &H,
    adapter: &H::Object,
    input: &H::Object,
) -> Result<H::Object, H::Error> {
    let from_dto = host.attr(adapter, "_items_from_dto")?;
    let items = host.attr(input, "items")?;
    let items = host.call(&from_dto, &[items], &[])?;
    let packer = host.attr(adapter, "packer")?;
    let pack = host.attr(&packer, "pack")?;
    let solution = host.call(&pack, &[items], &[])?;
    let to_dto = host.attr(adapter, "_solution_to_dto")?;
    host.call(&to_dto, &[solution], &[])
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::collections::BTreeMap;

    #[derive(Clone, Debug, PartialEq, Eq)]
    enum Value {
        Mapping(BTreeMap<&'static str, Value>),
        Callable(&'static str),
        Value(&'static str),
    }

    #[derive(Default)]
    struct Host {
        calls: RefCell<Vec<&'static str>>,
        missing_fails: bool,
    }

    impl HeuristicHost for Host {
        type Object = Value;
        type Error = &'static str;

        fn attr(&self, _: &Value, _: &str) -> Result<Value, Self::Error> {
            unreachable!()
        }

        fn global(&self, _: &Value, _: &str) -> Result<Value, Self::Error> {
            unreachable!()
        }

        fn global_or_builtin(&self, _: &Value, _: &str) -> Result<Value, Self::Error> {
            unreachable!()
        }

        fn call(
            &self,
            callable: &Value,
            args: &[Value],
            kwargs: &[(&str, &Value)],
        ) -> Result<Value, Self::Error> {
            assert_eq!(callable, &Value::Callable("missing"));
            assert_eq!(args, &[Value::Value("missing-key")]);
            assert!(kwargs.is_empty());
            self.calls.borrow_mut().push("call");
            if self.missing_fails {
                Err("missing callback failed")
            } else {
                Ok(Value::Value("default"))
            }
        }

        fn iter(&self, _: &Value) -> Result<Value, Self::Error> {
            unreachable!()
        }

        fn next(&self, _: &Value) -> Result<Option<Value>, Self::Error> {
            unreachable!()
        }

        fn list(&self) -> Value {
            unreachable!()
        }

        fn list_from_iterable(&self, _: &Value) -> Result<Value, Self::Error> {
            unreachable!()
        }

        fn dictionary(&self) -> Value {
            unreachable!()
        }

        fn set(&self) -> Result<Value, Self::Error> {
            unreachable!()
        }

        fn copy_mapping(&self, _: &Value) -> Result<Value, Self::Error> {
            unreachable!()
        }

        fn set_item(&self, _: &Value, _: &Value, _: &Value) -> Result<(), Self::Error> {
            unreachable!()
        }

        fn get_item(&self, container: &Value, key: &Value) -> Result<Value, Self::Error> {
            assert_eq!(key, &Value::Value("present"));
            self.calls.borrow_mut().push("get_item");
            match container {
                Value::Mapping(values) => values.get("present").cloned().ok_or("missing item"),
                _ => Err("invalid mapping"),
            }
        }

        fn first(&self, _: &Value) -> Result<Value, Self::Error> {
            unreachable!()
        }

        fn contains(&self, _: &Value, _: &Value) -> Result<bool, Self::Error> {
            unreachable!()
        }

        fn set_add(&self, _: &Value, _: &Value) -> Result<(), Self::Error> {
            unreachable!()
        }

        fn float(&self, _: f64) -> Value {
            unreachable!()
        }

        fn exact_float(&self, _: &Value) -> Result<Option<f64>, Self::Error> {
            unreachable!()
        }

        fn boolean(&self, _: bool) -> Value {
            unreachable!()
        }

        fn add(&self, _: &Value, _: &Value) -> Result<Value, Self::Error> {
            unreachable!()
        }

        fn divide(&self, _: &Value, _: &Value) -> Result<Value, Self::Error> {
            unreachable!()
        }

        fn multiply(&self, _: &Value, _: &Value) -> Result<Value, Self::Error> {
            unreachable!()
        }

        fn greater(&self, _: &Value, _: &Value) -> Result<bool, Self::Error> {
            unreachable!()
        }

        fn less(&self, _: &Value, _: &Value) -> Result<bool, Self::Error> {
            unreachable!()
        }

        fn less_equal(&self, _: &Value, _: &Value) -> Result<bool, Self::Error> {
            unreachable!()
        }

        fn equal(&self, _: &Value, _: &Value) -> Result<bool, Self::Error> {
            unreachable!()
        }

        fn member(&self, collection: &Value, value: &Value) -> Result<bool, Self::Error> {
            self.calls.borrow_mut().push("member");
            match collection {
                Value::Mapping(values) => Ok(values.contains_key(match value {
                    Value::Value(key) => key,
                    _ => return Err("invalid key"),
                })),
                _ => Err("invalid mapping"),
            }
        }

        fn len(&self, _: &Value) -> Result<usize, Self::Error> {
            unreachable!()
        }

        fn weight_values(&self, _: &Value, _: &Value) -> Result<Value, Self::Error> {
            unreachable!()
        }

        fn filtered_values(
            &self,
            _: &Value,
            _: &Value,
            _: &Value,
            _: &Value,
        ) -> Result<Value, Self::Error> {
            unreachable!()
        }

        fn is_builtin(&self, _: &Value, _: &str) -> Result<bool, Self::Error> {
            unreachable!()
        }

        fn width_key(&self, _: &Value) -> Result<Value, Self::Error> {
            unreachable!()
        }

        fn frozen_set(&self, _: &Value) -> Result<Value, Self::Error> {
            unreachable!()
        }

        fn intersection(&self, _: &Value, _: &Value) -> Result<Value, Self::Error> {
            unreachable!()
        }

        fn append(&self, _: &Value, _: &Value) -> Result<(), Self::Error> {
            unreachable!()
        }

        fn extend(&self, _: &Value, _: &Value) -> Result<(), Self::Error> {
            unreachable!()
        }

        fn tuple(&self, _: &Value) -> Result<Value, Self::Error> {
            unreachable!()
        }

        fn pair(&self, _: &Value, _: &Value) -> Result<Value, Self::Error> {
            unreachable!()
        }

        fn truth(&self, _: &Value) -> Result<bool, Self::Error> {
            unreachable!()
        }

        fn constraint_error(&self, _: &Value, _: &Value) -> Result<Value, Self::Error> {
            unreachable!()
        }

        fn capacity_error(&self, _: &Value) -> Result<Value, Self::Error> {
            unreachable!()
        }

        fn placement_key(&self, _: &Value, _: &Value) -> Result<Value, Self::Error> {
            unreachable!()
        }

        fn duplicate_error(&self, _: &Value) -> Result<Value, Self::Error> {
            unreachable!()
        }

        fn weight_error(&self, _: &Value, _: &Value) -> Result<Value, Self::Error> {
            unreachable!()
        }

        fn exclusion_error(&self, _: &Value) -> Result<Value, Self::Error> {
            unreachable!()
        }

        fn grouping_error(&self, _: &Value, _: &Value) -> Result<Value, Self::Error> {
            unreachable!()
        }
    }

    fn registry() -> Value {
        Value::Mapping(BTreeMap::from([("present", Value::Value("stored"))]))
    }

    #[test]
    fn registry_get_or_missing_reads_existing_members_without_callback() {
        let host = Host::default();
        let value = registry_get_or_missing_with_host(
            &host,
            &registry(),
            &Value::Value("present"),
            &Value::Callable("missing"),
        )
        .unwrap();

        assert_eq!(value, Value::Value("stored"));
        assert_eq!(*host.calls.borrow(), ["member", "get_item"]);
    }

    #[test]
    fn registry_get_or_missing_calls_host_for_absent_member() {
        let host = Host::default();
        let value = registry_get_or_missing_with_host(
            &host,
            &registry(),
            &Value::Value("missing-key"),
            &Value::Callable("missing"),
        )
        .unwrap();

        assert_eq!(value, Value::Value("default"));
        assert_eq!(*host.calls.borrow(), ["member", "call"]);
    }

    #[test]
    fn registry_get_or_missing_propagates_missing_callback_error() {
        let host = Host {
            missing_fails: true,
            ..Default::default()
        };
        let result = registry_get_or_missing_with_host(
            &host,
            &registry(),
            &Value::Value("missing-key"),
            &Value::Callable("missing"),
        );

        assert_eq!(result, Err("missing callback failed"));
        assert_eq!(*host.calls.borrow(), ["member", "call"]);
    }
}
