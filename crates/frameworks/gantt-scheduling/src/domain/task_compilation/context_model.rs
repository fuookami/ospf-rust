//! 旧任务编译模型装配与对象协议 / Legacy task-compilation model assembly and object protocols.

use num_bigint::BigInt;
use num_traits::One;

/// 模型装配所需的宿主对象协议 / Host object protocols required by model assembly.
pub trait ContextModelBackend {
    /// 保留身份的宿主对象 / Identity-preserving host object.
    type Object: Clone;
    /// 宿主迭代器 / Host iterator.
    type Iter: Iterator<Item = Result<Self::Object, Self::Error>>;
    /// 宿主错误 / Host error.
    type Error;

    /// 创建对象迭代器 / Create an object iterator.
    fn iter(&self, object: &Self::Object) -> Result<Self::Iter, Self::Error>;
    /// 读取对象属性 / Read an object attribute.
    fn attr(&self, object: &Self::Object, name: &str) -> Result<Self::Object, Self::Error>;
    /// 读取字段，缺失时返回空值 / Read an attribute, defaulting to null when absent.
    fn attr_or_none(&self, object: &Self::Object, name: &str) -> Result<Self::Object, Self::Error>;
    /// 查找模块全局对象 / Look up a module-global object.
    fn global(&self, namespace: &Self::Object, name: &str) -> Result<Self::Object, Self::Error>;
    /// 调用对象并传递位置和命名参数 / Call an object with positional and keyword arguments.
    fn call(
        &self,
        callable: &Self::Object,
        args: &[Self::Object],
        kwargs: &[(&str, Self::Object)],
    ) -> Result<Self::Object, Self::Error>;
    /// 创建文本常量 / Create a text constant.
    fn text(&self, value: &str) -> Result<Self::Object, Self::Error>;
    /// 按宿主格式协议格式化 / Format using the host formatting protocol.
    fn format(&self, value: &Self::Object) -> Result<Self::Object, Self::Error>;
    /// 拼接格式化后的文本片段 / Join formatted text fragments.
    fn join(&self, pieces: &[Self::Object]) -> Result<Self::Object, Self::Error>;
    /// 创建元组 / Create a tuple.
    fn tuple(&self, values: Vec<Self::Object>) -> Result<Self::Object, Self::Error>;
    /// 创建空字典 / Create an empty dictionary.
    fn mapping(&self) -> Result<Self::Object, Self::Error>;
    /// 创建空列表 / Create an empty list.
    fn list(&self) -> Result<Self::Object, Self::Error>;
    /// 按宿主协议加法 / Add using the host numeric protocol.
    fn add(&self, left: &Self::Object, right: &Self::Object) -> Result<Self::Object, Self::Error>;
    /// 按宿主协议乘法 / Multiply using the host numeric protocol.
    fn multiply(
        &self,
        left: &Self::Object,
        right: &Self::Object,
    ) -> Result<Self::Object, Self::Error>;
    /// 按宿主协议比较并转换真值 / Compare greater and evaluate truth with host protocols.
    fn greater(&self, left: &Self::Object, right: &Self::Object) -> Result<bool, Self::Error>;
    /// 转换为宿主浮点对象 / Convert to a host float object.
    fn to_float(&self, value: &Self::Object) -> Result<Self::Object, Self::Error>;
    /// 精确内建整数 / Exact builtin integer.
    fn exact_integer(&self, value: &Self::Object) -> Result<Option<BigInt>, Self::Error>;
    /// 精确内建浮点数 / Exact builtin float.
    fn exact_float(&self, value: &Self::Object) -> Result<Option<f64>, Self::Error>;
    /// 创建任意精度整数 / Create an arbitrary-precision integer.
    fn integer(&self, value: &BigInt) -> Result<Self::Object, Self::Error>;
    /// 创建浮点数 / Create a floating-point value.
    fn float(&self, value: f64) -> Result<Self::Object, Self::Error>;
    /// 空值身份判断 / Test identity with null.
    fn is_none(&self, value: &Self::Object) -> bool;
    /// 生成器主体异常映射 / Map an error originating inside a generator body.
    fn generator_body_error(&self, error: Self::Error) -> Self::Error {
        error
    }
}

/// 模型装配使用的原始常量 / Original constants used for model assembly.
pub struct ModelConstants<O> {
    /// 浮点零 / Floating zero.
    pub zero: O,
    /// 浮点一 / Floating one.
    pub one_float: O,
    /// 整数一 / Integer one.
    pub one_int: O,
    /// 真值对象 / True object.
    pub truth: O,
    /// 约束方向 / Constraint sense.
    pub sense: O,
    /// 空元组 / Empty tuple.
    pub empty_tuple: O,
}

fn assignment_name<B: ContextModelBackend>(
    backend: &B,
    assignment: &B::Object,
) -> Result<B::Object, B::Error> {
    let task_key = backend.attr(assignment, "task_key")?;
    let task = backend.format(&task_key)?;
    drop(task_key);
    let resource_key = backend.attr(assignment, "resource_key")?;
    let resource = backend.format(&resource_key)?;
    drop(resource_key);
    backend.join(&[backend.text("x_")?, task, backend.text("_")?, resource])
}

fn capacity_name<B: ContextModelBackend>(
    backend: &B,
    capacity: &B::Object,
) -> Result<B::Object, B::Error> {
    let resource_key = backend.attr(capacity, "resource_key")?;
    let resource = backend.format(&resource_key)?;
    drop(resource_key);
    let window_start = backend.attr(capacity, "window_start")?;
    let start = backend.format(&window_start)?;
    drop(window_start);
    let window_end = backend.attr(capacity, "window_end")?;
    let end = backend.format(&window_end)?;
    drop(window_end);
    backend.join(&[
        backend.text("cap_")?,
        resource,
        backend.text("_")?,
        start,
        backend.text("_")?,
        end,
    ])
}

/// 按原公开对象协议计算目标系数。 / Compute the objective coefficient using original object protocols.
pub fn objective_coefficient<B: ContextModelBackend>(
    backend: &B,
    context: &B::Object,
    task_key: &B::Object,
    one: &B::Object,
) -> Result<B::Object, B::Error> {
    let aggregation = backend.attr(context, "aggregation")?;
    let get_task = backend.attr(&aggregation, "get_task")?;
    drop(aggregation);
    let task = backend.call(&get_task, std::slice::from_ref(task_key), &[])?;
    drop(get_task);
    if backend.is_none(&task) {
        let config = backend.attr(context, "config")?;
        let weight = backend.attr(&config, "default_objective_weight")?;
        drop(config);
        return backend.to_float(&weight);
    }

    let priority = backend.attr(&task, "priority")?;
    let factor = if let Some(integer) = backend.exact_integer(&priority)? {
        backend.integer(&(integer + BigInt::one()))?
    } else {
        backend.add(&priority, one)?
    };
    drop(priority);
    let use_factor = if let Some(integer) = backend.exact_integer(&factor)? {
        integer > BigInt::one()
    } else if let Some(float) = backend.exact_float(&factor)? {
        float > 1.0
    } else {
        backend.greater(&factor, one)?
    };
    let factor = if use_factor { factor } else { one.clone() };
    let config = backend.attr(context, "config")?;
    let weight = backend.attr(&config, "default_objective_weight")?;
    drop(config);
    let product = match (backend.exact_float(&weight)?, backend.exact_float(&factor)?) {
        (Some(weight), Some(factor)) => backend.float(weight * factor)?,
        (Some(weight), None) if backend.exact_integer(&factor)?.is_some() => {
            let converted = backend.to_float(&factor)?;
            let converted = backend
                .exact_float(&converted)?
                .expect("float conversion is exact");
            backend.float(weight * converted)?
        }
        _ => backend.multiply(&weight, &factor)?,
    };
    backend.to_float(&product)
}

/// 按分配顺序向现有模型添加变量。 / Add variables to an existing model in assignment order.
pub fn add_assignment_variables<B: ContextModelBackend>(
    backend: &B,
    context: &B::Object,
    model: &B::Object,
    namespace: &B::Object,
    constants: &ModelConstants<B::Object>,
) -> Result<B::Object, B::Error> {
    let aggregation = backend.attr(context, "aggregation")?;
    let assignments = backend.attr(&aggregation, "assignments")?;
    drop(aggregation);
    let mut current = model.clone();
    let mut previous = None;
    let mut previous_coefficient = None;
    let iterator = backend.iter(&assignments)?;
    drop(assignments);
    for assignment in iterator {
        let assignment = previous.insert(assignment?);
        let name = assignment_name(backend, assignment)?;
        let objective = backend.attr(context, "_objective_coefficient")?;
        let task_key = backend.attr(assignment, "task_key")?;
        let resource_key = backend.attr(assignment, "resource_key")?;
        let coefficient = previous_coefficient.insert(backend.call(
            &objective,
            &[],
            &[("task_key", task_key), ("resource_key", resource_key)],
        )?);
        let add = backend.attr(&current, "add_variable")?;
        let entry = backend.global(namespace, "VariableEntry")?;
        let variable = backend.call(
            &entry,
            &[],
            &[
                ("name", name),
                ("lower_bound", constants.zero.clone()),
                ("upper_bound", constants.one_float.clone()),
                ("is_integer", constants.truth.clone()),
                ("coefficient", coefficient.clone()),
            ],
        )?;
        current = backend.call(&add, &[variable], &[])?;
    }
    Ok(current)
}

/// 按资源分组并向现有模型添加容量约束。 / Group by resource and add capacity rows to an existing model.
pub fn add_capacity_constraints<B: ContextModelBackend>(
    backend: &B,
    context: &B::Object,
    model: &B::Object,
    namespace: &B::Object,
    constants: &ModelConstants<B::Object>,
) -> Result<B::Object, B::Error> {
    let groups = backend.mapping()?;
    let aggregation = backend.attr(context, "aggregation")?;
    let assignments = backend.attr(&aggregation, "assignments")?;
    drop(aggregation);
    let mut previous_assignment = None;
    let iterator = backend.iter(&assignments)?;
    drop(assignments);
    for assignment in iterator {
        let assignment = previous_assignment.insert(assignment?);
        let set_default = backend.attr(&groups, "setdefault")?;
        let key = backend.attr_or_none(assignment, "resource_key")?;
        let list = backend.list()?;
        let group = backend.call(&set_default, &[key, list], &[])?;
        let append = backend.attr(&group, "append")?;
        backend.call(&append, std::slice::from_ref(assignment), &[])?;
    }
    let mut current = model.clone();
    let aggregation = backend.attr(context, "aggregation")?;
    let capacities = backend.attr(&aggregation, "capacities")?;
    drop(aggregation);
    let mut previous_capacity = None;
    let iterator = backend.iter(&capacities)?;
    drop(capacities);
    for capacity in iterator {
        let capacity = previous_capacity.insert(capacity?);
        let get = backend.attr(&groups, "get")?;
        let key = backend.attr(capacity, "resource_key")?;
        let related = backend.call(&get, &[key, constants.empty_tuple.clone()], &[])?;
        let mut coefficients = Vec::new();
        let mut previous = None;
        for assignment in backend.iter(&related)? {
            let assignment =
                previous.insert(assignment.map_err(|error| backend.generator_body_error(error))?);
            let coefficient = (|| {
                let name = assignment_name(backend, assignment)?;
                backend.tuple(vec![name, constants.one_float.clone()])
            })()
            .map_err(|error| backend.generator_body_error(error))?;
            coefficients.push(coefficient);
        }
        drop(previous);
        let coefficients = backend.tuple(coefficients)?;
        let name = capacity_name(backend, capacity)?;
        let add = backend.attr(&current, "add_constraint")?;
        let entry = backend.global(namespace, "ConstraintEntry")?;
        let rhs = backend.attr(capacity, "max_capacity")?;
        let constraint = backend.call(
            &entry,
            &[],
            &[
                ("name", name),
                ("coefficients", coefficients),
                ("sense", constants.sense.clone()),
                ("rhs", rhs),
            ],
        )?;
        current = backend.call(&add, &[constraint], &[])?;
    }
    Ok(current)
}

/// 通过可覆盖的模型装配入口构建模型。 / Build a model through overridable assembly methods.
pub fn build_model<B: ContextModelBackend>(
    backend: &B,
    context: &B::Object,
    namespace: &B::Object,
) -> Result<B::Object, B::Error> {
    let model_type = backend.global(namespace, "TaskCompilationModel")?;
    let model = backend.call(
        &model_type,
        &[],
        &[("model_name", backend.text("task_compilation")?)],
    )?;
    let variables = backend.attr(context, "_add_assignment_variables")?;
    let model = backend.call(&variables, &[model], &[])?;
    let constraints = backend.attr(context, "_add_capacity_constraints")?;
    backend.call(&constraints, &[model], &[])
}
