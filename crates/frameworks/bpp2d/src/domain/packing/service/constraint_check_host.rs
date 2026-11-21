//! 保留宿主扩展点的二维装箱约束检查。 /
//! Two-dimensional packing constraint checks preserving host extension points.

/// 检查器使用的宿主对象与数值协议。 / Host object and numeric protocols used by the checker.
pub trait ConstraintCheckHost {
    /// 宿主对象。 / Host object.
    type Object: Clone;
    /// 宿主异常。 / Host exception.
    type Error;

    /// 读取属性。 / Read an attribute.
    fn attr(&self, value: &Self::Object, name: &str) -> Result<Self::Object, Self::Error>;
    /// 解析模块名称或内建名称。 / Resolve a module or builtin name.
    fn name(&self, namespace: &Self::Object, name: &str) -> Result<Self::Object, Self::Error>;
    /// 调用对象。 / Call an object.
    fn call(
        &self,
        callable: &Self::Object,
        args: &[Self::Object],
        kwargs: &[(&str, &Self::Object)],
    ) -> Result<Self::Object, Self::Error>;
    /// 创建迭代器。 / Create an iterator.
    fn iter(&self, value: &Self::Object) -> Result<Self::Object, Self::Error>;
    /// 获取下一个元素。 / Obtain the next element.
    fn next(&self, iterator: &Self::Object) -> Result<Option<Self::Object>, Self::Error>;
    /// 创建列表。 / Create a list.
    fn list(&self) -> Self::Object;
    /// 追加列表元素。 / Append a list element.
    fn append(&self, list: &Self::Object, value: &Self::Object) -> Result<(), Self::Error>;
    /// 创建浮点常量。 / Create a floating-point constant.
    fn float(&self, value: f64) -> Self::Object;
    /// 创建布尔常量。 / Create a Boolean constant.
    fn boolean(&self, value: bool) -> Self::Object;
    /// 创建字符串常量。 / Create a string constant.
    fn text(&self, value: &str) -> Self::Object;
    /// 调用格式化协议。 / Invoke the formatting protocol.
    fn format(&self, value: &Self::Object, spec: &str) -> Result<Self::Object, Self::Error>;
    /// 拼接格式化片段。 / Join formatted pieces.
    fn join(&self, values: &[Self::Object]) -> Result<Self::Object, Self::Error>;
    /// 调用原位加法协议。 / Invoke the in-place addition protocol.
    fn inplace_add(
        &self,
        left: &Self::Object,
        right: &Self::Object,
    ) -> Result<Self::Object, Self::Error>;
    /// 按宿主协议相加。 / Add using the host protocol.
    fn add(&self, left: &Self::Object, right: &Self::Object) -> Result<Self::Object, Self::Error>;
    /// 按宿主协议相减。 / Subtract using the host protocol.
    fn subtract(
        &self,
        left: &Self::Object,
        right: &Self::Object,
    ) -> Result<Self::Object, Self::Error>;
    /// 判断容器成员。 / Test membership in a container.
    fn contains(&self, container: &Self::Object, value: &Self::Object)
    -> Result<bool, Self::Error>;
    /// 比较小于并判断真值。 / Compare less-than and test its truth value.
    fn less(&self, left: &Self::Object, right: &Self::Object) -> Result<bool, Self::Error>;
    /// 比较大于并判断真值。 / Compare greater-than and test its truth value.
    fn greater(&self, left: &Self::Object, right: &Self::Object) -> Result<bool, Self::Error>;
    /// 比较小于等于，保留原始结果。 / Compare less-than-or-equal, retaining the raw result.
    fn less_equal(
        &self,
        left: &Self::Object,
        right: &Self::Object,
    ) -> Result<Self::Object, Self::Error>;
    /// 比较两个对象。 / Compare two objects for equality.
    fn equal(&self, left: &Self::Object, right: &Self::Object) -> Result<bool, Self::Error>;
    /// 判断真值。 / Test truthiness.
    fn truth(&self, value: &Self::Object) -> Result<bool, Self::Error>;
    /// 构造断言异常。 / Construct an assertion exception.
    fn assertion_error(&self) -> Self::Error;
}

fn call_method<H: ConstraintCheckHost>(
    host: &H,
    value: &H::Object,
    name: &str,
    args: &[H::Object],
    kwargs: &[(&str, &H::Object)],
) -> Result<H::Object, H::Error> {
    host.call(&host.attr(value, name)?, args, kwargs)
}

fn satisfied<H: ConstraintCheckHost>(
    host: &H,
    namespace: &H::Object,
) -> Result<H::Object, H::Error> {
    let ok = host.name(namespace, "Ok")?;
    let check_result = host.name(namespace, "CheckResult")?;
    let result = call_method(host, &check_result, "ok", &[], &[])?;
    host.call(&ok, &[result], &[])
}

fn assert_constraint<H: ConstraintCheckHost>(
    host: &H,
    namespace: &H::Object,
    constraint: &H::Object,
    class_name: &str,
    debug: bool,
) -> Result<(), H::Error> {
    if debug {
        let isinstance = host.name(namespace, "isinstance")?;
        let class = host.name(namespace, class_name)?;
        let result = host.call(&isinstance, &[constraint.clone(), class], &[])?;
        if !host.truth(&result)? {
            return Err(host.assertion_error());
        }
    }
    Ok(())
}

/// 按约束类型动态分派检查。 / Dispatch checks dynamically by constraint type.
pub fn check_with_host<H: ConstraintCheckHost>(
    host: &H,
    namespace: &H::Object,
    checker: &H::Object,
    constraint: &H::Object,
    placed: &H::Object,
    item_weights: &H::Object,
) -> Result<H::Object, H::Error> {
    let value = host.attr(constraint, "constraint_type")?;
    let constraint_type = host.name(namespace, "ConstraintType")?;
    let geometric = host.attr(&constraint_type, "GEOMETRIC")?;
    if host.equal(&value, &geometric)? {
        return call_method(
            host,
            checker,
            "_check_geometric",
            &[],
            &[("constraint", constraint), ("placed", placed)],
        );
    }
    let value = host.attr(constraint, "constraint_type")?;
    let constraint_type = host.name(namespace, "ConstraintType")?;
    let weight = host.attr(&constraint_type, "WEIGHT")?;
    if host.equal(&value, &weight)? {
        return call_method(
            host,
            checker,
            "_check_weight",
            &[],
            &[
                ("constraint", constraint),
                ("placed", placed),
                ("item_weights", item_weights),
            ],
        );
    }
    satisfied(host, namespace)
}

/// 依次调用可覆盖的单项检查并保留首个失败对象。 /
/// Call the overridable single check in order and preserve the first failure object.
pub fn check_all_with_host<H: ConstraintCheckHost>(
    host: &H,
    namespace: &H::Object,
    checker: &H::Object,
    constraints: &H::Object,
    placed: &H::Object,
    item_weights: &H::Object,
) -> Result<H::Object, H::Error> {
    let results = host.list();
    let iterator = host.iter(constraints)?;
    while let Some(constraint) = host.next(&iterator)? {
        let result = call_method(
            host,
            checker,
            "check",
            &[],
            &[
                ("constraint", &constraint),
                ("placed", placed),
                ("item_weights", item_weights),
            ],
        )?;
        let failed = call_method(host, &result, "is_failed", &[], &[])?;
        if host.truth(&failed)? {
            return Ok(result);
        }
        let value = call_method(host, &result, "unwrap", &[], &[])?;
        host.append(&results, &value)?;
    }
    let ok = host.name(namespace, "Ok")?;
    let tuple = host.name(namespace, "tuple")?;
    let values = host.call(&tuple, &[results], &[])?;
    host.call(&ok, &[values], &[])
}

/// 使用宿主约束回调检查几何放置。 / Check placements using host constraint callbacks.
pub fn check_geometric_with_host<H: ConstraintCheckHost>(
    host: &H,
    namespace: &H::Object,
    constraint: &H::Object,
    placed: &H::Object,
    debug: bool,
) -> Result<H::Object, H::Error> {
    assert_constraint(host, namespace, constraint, "GeometricConstraint", debug)?;
    let iterator = host.iter(placed)?;
    while let Some(item) = host.next(&iterator)? {
        let applies = host.attr(constraint, "applies_to")?;
        let item_key = host.attr(&item, "item_key")?;
        let result = host.call(&applies, &[item_key], &[])?;
        if !host.truth(&result)? {
            continue;
        }
        let check = host.attr(constraint, "check_placement")?;
        let x = host.attr(&item, "x")?;
        let y = host.attr(&item, "y")?;
        let width = host.attr(&item, "placed_width")?;
        let height = host.attr(&item, "placed_height")?;
        let result = host.call(
            &check,
            &[],
            &[("x", &x), ("y", &y), ("width", &width), ("height", &height)],
        )?;
        if !host.truth(&result)? {
            let ok = host.name(namespace, "Ok")?;
            let check_result = host.name(namespace, "CheckResult")?;
            let fail = host.attr(&check_result, "fail")?;
            let message = host.join(&[
                host.text("物品 "),
                host.format(&host.attr(&item, "item_key")?, "")?,
                host.text(" 放置 ("),
                host.format(&host.attr(&item, "x")?, "")?,
                host.text(","),
                host.format(&host.attr(&item, "y")?, "")?,
                host.text(") 违反几何约束 "),
                host.format(&host.attr(constraint, "constraint_key")?, "")?,
                host.text(" / Item "),
                host.format(&host.attr(&item, "item_key")?, "")?,
                host.text(" at ("),
                host.format(&host.attr(&item, "x")?, "")?,
                host.text(","),
                host.format(&host.attr(&item, "y")?, "")?,
                host.text(") violates geometric constraint "),
                host.format(&host.attr(constraint, "constraint_key")?, "")?,
            ])?;
            let result = host.call(&fail, &[], &[("message", &message)])?;
            return host.call(&ok, &[result], &[]);
        }
    }
    satisfied(host, namespace)
}

/// 使用宿主数值及约束回调检查重量。 / Check weight using host numeric and constraint callbacks.
pub fn check_weight_with_host<H: ConstraintCheckHost>(
    host: &H,
    namespace: &H::Object,
    constraint: &H::Object,
    placed: &H::Object,
    item_weights: &H::Object,
    debug: bool,
) -> Result<H::Object, H::Error> {
    assert_constraint(host, namespace, constraint, "WeightConstraint", debug)?;
    let mut total = host.float(0.0);
    let iterator = host.iter(placed)?;
    while let Some(item) = host.next(&iterator)? {
        let applies = host.attr(constraint, "applies_to")?;
        let item_key = host.attr(&item, "item_key")?;
        let result = host.call(&applies, &[item_key], &[])?;
        if !host.truth(&result)? {
            continue;
        }
        let get = host.attr(item_weights, "get")?;
        let item_key = host.attr(&item, "item_key")?;
        let weight = host.call(&get, &[item_key, host.float(0.0)], &[])?;
        total = host.inplace_add(&total, &weight)?;
    }
    let result = call_method(host, constraint, "check_weight", &[total.clone()], &[])?;
    if !host.truth(&result)? {
        let ok = host.name(namespace, "Ok")?;
        let check_result = host.name(namespace, "CheckResult")?;
        let fail = host.attr(&check_result, "fail")?;
        let message = host.join(&[
            host.text("总重量 "),
            host.format(&total, ".2f")?,
            host.text(" 超出限制 "),
            host.format(&host.attr(constraint, "max_weight")?, ".2f")?,
            host.text(" / Total weight "),
            host.format(&total, ".2f")?,
            host.text(" exceeds limit "),
            host.format(&host.attr(constraint, "max_weight")?, ".2f")?,
        ])?;
        let result = host.call(&fail, &[], &[("message", &message)])?;
        return host.call(&ok, &[result], &[]);
    }
    satisfied(host, namespace)
}

/// 通过可覆盖的批量检查验证方案。 / Validate a solution through the overridable batch check.
pub fn validate_with_host<H: ConstraintCheckHost>(
    host: &H,
    namespace: &H::Object,
    checker: &H::Object,
    constraints: &H::Object,
    placed: &H::Object,
    item_weights: &H::Object,
) -> Result<H::Object, H::Error> {
    let result = call_method(
        host,
        checker,
        "check_all",
        &[],
        &[
            ("constraints", constraints),
            ("placed", placed),
            ("item_weights", item_weights),
        ],
    )?;
    let failed = call_method(host, &result, "is_failed", &[], &[])?;
    if host.truth(&failed)? {
        return Ok(result);
    }
    let values = call_method(host, &result, "unwrap", &[], &[])?;
    let iterator = host.iter(&values)?;
    while let Some(value) = host.next(&iterator)? {
        let is_satisfied = host.attr(&value, "satisfied")?;
        if !host.truth(&is_satisfied)? {
            let failed = host.name(namespace, "Failed")?;
            let err = host.name(namespace, "Err")?;
            let errors = host.name(namespace, "Bpp2dErrors")?;
            let boundary = host.attr(&errors, "BOUNDARY_VIOLATED")?;
            let code = host.attr(&boundary, "value")?;
            let message = host.join(&[
                host.text("方案验证失败: "),
                host.format(&host.attr(&value, "message")?, "")?,
                host.text(" / Solution validation failed: "),
                host.format(&host.attr(&value, "message")?, "")?,
            ])?;
            let error = host.call(&err, &[], &[("_code", &code), ("_message", &message)])?;
            return host.call(&failed, &[error], &[]);
        }
    }
    let ok = host.name(namespace, "Ok")?;
    host.call(&ok, &[host.boolean(true)], &[])
}
