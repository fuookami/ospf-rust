//! 生产使用量目标的宿主对象协议 / Host-object protocols for produce-usage objectives.

use super::batch_objective_protocol::ProduceObjectiveBackend;

/// 生产使用量目标所需的解包协议 / Unpacking protocol for produce-usage objectives.
pub trait UsageObjectiveBackend: ProduceObjectiveBackend {
    /// 按宿主规则解包时间窗口 / Unpack a time window using host rules.
    fn unpack_pair(&self, value: &Self::Object) -> Result<[Self::Object; 2], Self::Error>;
}

struct UsageLocals<O> {
    reverse: bool,
    weights: Option<O>,
    terms: Option<O>,
    produce_key: Option<O>,
    start: Option<O>,
    end: Option<O>,
    key: Option<O>,
    weight: Option<O>,
}

impl<O> Drop for UsageLocals<O> {
    fn drop(&mut self) {
        // 保留 Python 局部变量的释放次序。 / Preserve Python local-variable release order.
        if self.reverse {
            drop(self.weight.take());
            drop(self.key.take());
            drop(self.end.take());
            drop(self.start.take());
            drop(self.produce_key.take());
            drop(self.terms.take());
            drop(self.weights.take());
            return;
        }
        drop(self.weights.take());
        drop(self.terms.take());
        drop(self.produce_key.take());
        drop(self.start.take());
        drop(self.end.take());
        drop(self.key.take());
        drop(self.weight.take());
    }
}

struct TimeUsageLocals<O> {
    reverse: bool,
    weights: Option<O>,
    terms: Option<O>,
    start: Option<O>,
    end: Option<O>,
    key: Option<O>,
    weight: Option<O>,
}

impl<O> Drop for TimeUsageLocals<O> {
    fn drop(&mut self) {
        // 保留 Python 局部变量的释放次序。 / Preserve Python local-variable release order.
        if self.reverse {
            drop(self.weight.take());
            drop(self.key.take());
            drop(self.end.take());
            drop(self.start.take());
            drop(self.terms.take());
            drop(self.weights.take());
            return;
        }
        drop(self.weights.take());
        drop(self.terms.take());
        drop(self.start.take());
        drop(self.end.take());
        drop(self.key.take());
        drop(self.weight.take());
    }
}

/// 构建生产单元和时间窗口的目标项 / Build objective terms for production units and windows.
pub fn usage_terms<B: UsageObjectiveBackend>(
    backend: &B,
    service: &B::Object,
    produce_keys: &B::Object,
    windows: &B::Object,
    weights: &B::Object,
    zero: &B::Object,
    namespace: &B::Object,
) -> Result<B::Object, B::Error> {
    let weights = if backend.truth(weights)? {
        weights.clone()
    } else {
        backend.mapping()?
    };
    let terms = backend.list()?;
    let mut locals = UsageLocals {
        reverse: backend.reverse_locals_drop(),
        weights: Some(weights),
        terms: Some(terms),
        produce_key: None,
        start: None,
        end: None,
        key: None,
        weight: None,
    };
    let mut produce_iterator = backend.iter(produce_keys)?;
    for produce_key in produce_iterator.by_ref() {
        locals.produce_key = Some(produce_key?);
        let mut window_iterator = backend.iter(windows)?;
        for window in window_iterator.by_ref() {
            let [start, end] = backend.unpack_pair(&window?)?;
            locals.start = Some(start);
            locals.end = Some(end);
            let produce_key = locals
                .produce_key
                .as_ref()
                .expect("produce key was assigned");
            let start = locals.start.as_ref().expect("start was assigned");
            let end = locals.end.as_ref().expect("end was assigned");
            locals.key =
                Some(backend.tuple(vec![produce_key.clone(), start.clone(), end.clone()])?);
            let get = backend.attr(locals.weights.as_ref().expect("weights exist"), "get")?;
            let default_weight = backend.attr(service, "default_weight")?;
            let weight = backend.call(
                &get,
                &[
                    locals.key.as_ref().expect("key was assigned").clone(),
                    default_weight,
                ],
                &[],
            )?;
            drop(get);
            locals.weight = Some(weight);
            let weight = locals.weight.as_ref().expect("weight was assigned");
            if !backend.greater(weight, zero)? {
                continue;
            }
            let constructor = backend.global(namespace, "UsageObjectiveTerm")?;
            let name = backend.attr(service, "_var_name")?;
            let variable = backend.call(
                &name,
                &[],
                &[
                    ("produce_key", produce_key.clone()),
                    ("window_start", start.clone()),
                    ("window_end", end.clone()),
                ],
            )?;
            drop(name);
            let fields = [
                ("produce_key", produce_key.clone()),
                ("window_start", start.clone()),
                ("window_end", end.clone()),
                ("weight", weight.clone()),
                ("variable_name", variable),
            ];
            let term = backend.call(&constructor, &[], &fields)?;
            drop(fields);
            drop(constructor);
            backend.append(locals.terms.as_ref().expect("terms exist"), &term)?;
        }
        drop(window_iterator);
    }
    drop(produce_iterator);
    let tuple = backend.global(namespace, "tuple")?;
    let result = backend.call(
        &tuple,
        std::slice::from_ref(locals.terms.as_ref().expect("terms exist")),
        &[],
    )?;
    drop(tuple);
    drop(locals);
    Ok(result)
}

/// 构建仅按时间窗口生成的使用量目标项 / Build usage terms for time windows without a key axis.
pub fn time_usage_terms<B: UsageObjectiveBackend>(
    backend: &B,
    service: &B::Object,
    windows: &B::Object,
    weights: &B::Object,
    zero: &B::Object,
    namespace: &B::Object,
) -> Result<B::Object, B::Error> {
    let weights = if backend.truth(weights)? {
        weights.clone()
    } else {
        backend.mapping()?
    };
    let terms = backend.list()?;
    let mut locals = TimeUsageLocals {
        reverse: backend.reverse_locals_drop(),
        weights: Some(weights),
        terms: Some(terms),
        start: None,
        end: None,
        key: None,
        weight: None,
    };
    let mut iterator = backend.iter(windows)?;
    for next_window in iterator.by_ref() {
        let [start, end] = backend.unpack_pair(&next_window?)?;
        locals.start = Some(start);
        locals.end = Some(end);
        let start = locals.start.as_ref().expect("start was assigned");
        let end = locals.end.as_ref().expect("end was assigned");
        locals.key = Some(backend.tuple(vec![start.clone(), end.clone()])?);
        let key = locals.key.as_ref().expect("key was assigned");
        let get = backend.attr(locals.weights.as_ref().expect("weights exist"), "get")?;
        let default_weight = backend.attr(service, "default_weight")?;
        let weight = backend.call(&get, &[key.clone(), default_weight], &[])?;
        drop(get);
        locals.weight = Some(weight);
        let weight = locals.weight.as_ref().expect("weight was assigned");
        if !backend.greater(weight, zero)? {
            continue;
        }
        let constructor = backend.global(namespace, "TimeUsageObjectiveTerm")?;
        let name = backend.attr(service, "_var_name")?;
        let variable = backend.call(
            &name,
            &[],
            &[("window_start", start.clone()), ("window_end", end.clone())],
        )?;
        drop(name);
        let fields = [
            ("window_start", start.clone()),
            ("window_end", end.clone()),
            ("weight", weight.clone()),
            ("variable_name", variable),
        ];
        let term = backend.call(&constructor, &[], &fields)?;
        drop(fields);
        drop(constructor);
        backend.append(locals.terms.as_ref().expect("terms exist"), &term)?;
    }
    drop(iterator);
    let tuple = backend.global(namespace, "tuple")?;
    let result = backend.call(
        &tuple,
        std::slice::from_ref(locals.terms.as_ref().expect("terms exist")),
        &[],
    )?;
    drop(tuple);
    drop(locals);
    Ok(result)
}

/// 按宿主格式协议构造使用量变量名 / Format a usage variable name with host protocols.
pub fn usage_name<B: UsageObjectiveBackend>(
    backend: &B,
    produce_key: &B::Object,
    start: &B::Object,
    end: &B::Object,
) -> Result<B::Object, B::Error> {
    let produce_key = backend.format(produce_key)?;
    let start = backend.format(start)?;
    let end = backend.format(end)?;
    backend.join(&[
        backend.text("usage_")?,
        produce_key,
        backend.text("_")?,
        start,
        backend.text("_")?,
        end,
    ])
}

/// 按宿主格式协议构造带固定前缀的时间窗口名称 / Format a prefixed time-window name with host protocols.
pub fn prefixed_window_name<B: UsageObjectiveBackend>(
    backend: &B,
    prefix: &str,
    start: &B::Object,
    end: &B::Object,
) -> Result<B::Object, B::Error> {
    let start = backend.format(start)?;
    let end = backend.format(end)?;
    backend.join(&[backend.text(prefix)?, start, backend.text("_")?, end])
}

/// 构造时间窗口目标名称 / Build a time-window objective name.
pub fn window_objective_name<B: UsageObjectiveBackend>(
    backend: &B,
    service: &B::Object,
    start: &B::Object,
    end: &B::Object,
) -> Result<B::Object, B::Error> {
    let objective = backend.attr(service, "objective_name")?;
    let objective = backend.format(&objective)?;
    let start = backend.format(start)?;
    let end = backend.format(end)?;
    backend.join(&[
        objective,
        backend.text("_")?,
        start,
        backend.text("_")?,
        end,
    ])
}
