//! 保留宿主对象协议的切割模型 / Cutting models preserving host object protocols.

/// 切割模型中的比较 / Comparisons used by cutting models.
#[derive(Clone, Copy)]
pub enum Compare {
    /// 小于 / Less than.
    Less,
    /// 大于 / Greater than.
    Greater,
    /// 不等于 / Not equal.
    NotEqual,
    /// 等于 / Equal.
    Equal,
    /// 小于等于 / Less than or equal.
    LessEqual,
}

/// 切割模型指标 / Cutting-model metric.
#[derive(Clone, Copy)]
pub enum Metric {
    /// 切割项数量 / Cutting-item count.
    ItemCount,
    /// 切割项总面积占位值 / Total-item-area placeholder.
    TotalItemArea,
    /// 已使用面积占比 / Used-area ratio.
    UsedArea,
}

/// 切割模型所需的宿主协议 / Host protocol required by cutting models.
pub trait CuttingPlanProtocol {
    /// 保留身份的宿主对象 / Identity-preserving host object.
    type Object: Clone;
    /// 宿主错误 / Host error.
    type Error;

    /// 读取属性 / Read an attribute.
    fn attr(&self, object: &Self::Object, name: &str) -> Result<Self::Object, Self::Error>;
    /// 读取全局名称 / Resolve a global name.
    fn global(&self, namespace: &Self::Object, name: &str) -> Result<Self::Object, Self::Error>;
    /// 调用宿主对象 / Call a host object.
    fn call(
        &self,
        callable: &Self::Object,
        args: &[Self::Object],
        kwargs: &[(&str, Self::Object)],
    ) -> Result<Self::Object, Self::Error>;
    /// 创建浮点数 / Create a floating-point value.
    fn float(&self, value: f64) -> Result<Self::Object, Self::Error>;
    /// 创建整数零 / Create integer zero.
    fn zero(&self) -> Result<Self::Object, Self::Error>;
    /// 创建布尔值 / Create a boolean.
    fn boolean(&self, value: bool) -> Result<Self::Object, Self::Error>;
    /// 测试真值 / Evaluate truth.
    fn truth(&self, value: &Self::Object) -> Result<bool, Self::Error>;
    /// 保留比较返回对象 / Preserve the comparison result object.
    fn compare(
        &self,
        op: Compare,
        left: &Self::Object,
        right: &Self::Object,
    ) -> Result<Self::Object, Self::Error>;
    /// 按宿主协议执行减法 / Subtract using host protocols.
    fn subtract(
        &self,
        left: &Self::Object,
        right: &Self::Object,
    ) -> Result<Self::Object, Self::Error>;
    /// 按宿主协议执行乘法 / Multiply using host protocols.
    fn multiply(
        &self,
        left: &Self::Object,
        right: &Self::Object,
    ) -> Result<Self::Object, Self::Error>;
    /// 按宿主展开协议创建追加后的元组 / Create an appended tuple through host unpacking.
    fn append_item(
        &self,
        items: &Self::Object,
        item: &Self::Object,
        namespace: &Self::Object,
    ) -> Result<Self::Object, Self::Error>;
}

/// 通过原构造器创建切割项 / Construct a cutting item through the original constructor.
pub fn create_item<B: CuttingPlanProtocol>(
    backend: &B,
    namespace: &B::Object,
    values: [B::Object; 4],
) -> Result<B::Object, B::Error> {
    let constructor = backend.global(namespace, "CuttingItem")?;
    let [shape_key, x, y, rotated] = values;
    backend.call(
        &constructor,
        &[],
        &[
            ("shape_key", shape_key),
            ("x", x),
            ("y", y),
            ("rotated", rotated),
        ],
    )
}

/// 通过原构造器创建切割方案 / Construct a cutting plan through the original constructor.
pub fn create_plan<B: CuttingPlanProtocol>(
    backend: &B,
    namespace: &B::Object,
    values: [B::Object; 4],
) -> Result<B::Object, B::Error> {
    let constructor = backend.global(namespace, "CuttingPlan")?;
    let [plan_key, material_key, items, waste_ratio] = values;
    backend.call(
        &constructor,
        &[],
        &[
            ("plan_key", plan_key),
            ("material_key", material_key),
            ("items", items),
            ("waste_ratio", waste_ratio),
        ],
    )
}

/// 按原字段和调用顺序计算指标 / Calculate metrics in the original field and call order.
pub fn metric<B: CuttingPlanProtocol>(
    backend: &B,
    plan: &B::Object,
    namespace: &B::Object,
    metric: Metric,
) -> Result<B::Object, B::Error> {
    match metric {
        Metric::ItemCount | Metric::TotalItemArea => {
            let (function_name, attribute_name) = if matches!(metric, Metric::ItemCount) {
                ("len", "items")
            } else {
                ("float", "item_count")
            };
            let function = backend.global(namespace, function_name)?;
            let value = backend.attr(plan, attribute_name)?;
            backend.call(&function, &[value], &[])
        }
        Metric::UsedArea => {
            let one = backend.float(1.0)?;
            let waste_ratio = backend.attr(plan, "waste_ratio")?;
            backend.subtract(&one, &waste_ratio)
        }
    }
}

fn comparison_is_true<B: CuttingPlanProtocol>(
    backend: &B,
    op: Compare,
    left: B::Object,
    right: B::Object,
) -> Result<bool, B::Error> {
    let result = backend.compare(op, &left, &right)?;
    drop(left);
    drop(right);
    backend.truth(&result)
}

/// 按原短路、比较及字段顺序验证材料 / Validate material preserving short-circuit and field order.
pub fn is_valid_for<B: CuttingPlanProtocol>(
    backend: &B,
    plan: &B::Object,
    material: &B::Object,
) -> Result<B::Object, B::Error> {
    if comparison_is_true(
        backend,
        Compare::Less,
        backend.attr(plan, "waste_ratio")?,
        backend.float(0.0)?,
    )? || comparison_is_true(
        backend,
        Compare::Greater,
        backend.attr(plan, "waste_ratio")?,
        backend.float(1.0)?,
    )? {
        return backend.boolean(false);
    }
    if comparison_is_true(
        backend,
        Compare::NotEqual,
        backend.attr(plan, "material_key")?,
        backend.attr(material, "name")?,
    )? {
        return backend.boolean(false);
    }
    if comparison_is_true(
        backend,
        Compare::Equal,
        backend.attr(plan, "item_count")?,
        backend.zero()?,
    )? {
        let waste_ratio = backend.attr(plan, "waste_ratio")?;
        return backend.compare(Compare::Equal, &waste_ratio, &backend.float(1.0)?);
    }
    let zero = backend.float(0.0)?;
    let waste_ratio = backend.attr(plan, "waste_ratio")?;
    let first = backend.compare(Compare::LessEqual, &zero, &waste_ratio)?;
    drop(zero);
    if !backend.truth(&first)? {
        return Ok(first);
    }
    drop(first);
    backend.compare(Compare::LessEqual, &waste_ratio, &backend.float(1.0)?)
}

/// 保留原对象身份并追加切割项 / Append an item while preserving original object identities.
pub fn add_item<B: CuttingPlanProtocol>(
    backend: &B,
    plan: &B::Object,
    item: &B::Object,
    namespace: &B::Object,
) -> Result<B::Object, B::Error> {
    let constructor = backend.global(namespace, "CuttingPlan")?;
    let plan_key = backend.attr(plan, "plan_key")?;
    let material_key = backend.attr(plan, "material_key")?;
    let items = backend.attr(plan, "items")?;
    let appended = backend.append_item(&items, item, namespace)?;
    drop(items);
    let waste_ratio = backend.attr(plan, "waste_ratio")?;
    backend.call(
        &constructor,
        &[],
        &[
            ("plan_key", plan_key),
            ("material_key", material_key),
            ("items", appended),
            ("waste_ratio", waste_ratio),
        ],
    )
}

/// 按原数值协议计算浪费面积 / Calculate waste area through the original numeric protocol.
pub fn waste_area<B: CuttingPlanProtocol>(
    backend: &B,
    plan: &B::Object,
    material: &B::Object,
) -> Result<B::Object, B::Error> {
    let area = backend.attr(material, "area")?;
    let waste_ratio = backend.attr(plan, "waste_ratio")?;
    backend.multiply(&area, &waste_ratio)
}
