//! 生产批次目标的宿主对象协议 / Host-object protocols for produce-batch objectives.

use crate::domain::task_compilation::context_model::ContextModelBackend;

/// 生产目标所需的宿主协议 / Host protocols required by produce objectives.
pub trait ProduceObjectiveBackend: ContextModelBackend {
    /// 宿主是否以逆序清理局部变量。 / Whether host frame locals are cleared in reverse order.
    fn reverse_locals_drop(&self) -> bool;
    /// 测试对象真值 / Evaluate object truth.
    fn truth(&self, object: &Self::Object) -> Result<bool, Self::Error>;
    /// 向列表添加对象 / Append an object to a list.
    fn append(&self, list: &Self::Object, value: &Self::Object) -> Result<(), Self::Error>;
}

fn call_method<B: ProduceObjectiveBackend>(
    backend: &B,
    object: &B::Object,
    name: &str,
    args: &[B::Object],
) -> Result<B::Object, B::Error> {
    let function = backend.attr(object, name)?;
    backend.call(&function, args, &[])
}

/// 目标输入的读取顺序 / Objective-input lookup order.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ObjectiveLookupOrder {
    /// 先读取权重 / Read the weight first.
    WeightFirst,
    /// 先读取附加数值 / Read the auxiliary value first.
    ValueFirst,
}

struct ObjectiveLocals<O> {
    reverse: bool,
    weights: Option<O>,
    terms: Option<O>,
    key: Option<O>,
    weight: Option<O>,
    score: Option<O>,
}

impl<O> Drop for ObjectiveLocals<O> {
    fn drop(&mut self) {
        // 保留 Python 局部变量的释放次序。 / Preserve Python local-variable release order.
        if self.reverse {
            drop(self.score.take());
            drop(self.weight.take());
            drop(self.key.take());
            drop(self.terms.take());
            drop(self.weights.take());
            return;
        }
        drop(self.weights.take());
        drop(self.terms.take());
        drop(self.key.take());
        drop(self.weight.take());
        drop(self.score.take());
    }
}

fn lookup_weight<B: ProduceObjectiveBackend>(
    backend: &B,
    service: &B::Object,
    weights: &B::Object,
    key: &B::Object,
) -> Result<B::Object, B::Error> {
    let get = backend.attr(weights, "get")?;
    let default_weight = backend.attr(service, "default_weight")?;
    let weight = backend.call(&get, &[key.clone(), default_weight], &[])?;
    drop(get);
    Ok(weight)
}

fn lookup_value<B: ProduceObjectiveBackend>(
    backend: &B,
    values: &B::Object,
    key: &B::Object,
    zero: &B::Object,
) -> Result<B::Object, B::Error> {
    call_method(backend, values, "get", &[key.clone(), zero.clone()])
}

/// 按宿主键、数值和扩展点构建批次目标项 / Build batch objective terms using host keys, numbers and extension points.
pub fn batch_terms<B: ProduceObjectiveBackend>(
    backend: &B,
    service: &B::Object,
    keys: &B::Object,
    weights: &B::Object,
    scores: Option<&B::Object>,
    zero: &B::Object,
    namespace: &B::Object,
) -> Result<B::Object, B::Error> {
    batch_terms_with_order(
        backend,
        service,
        keys,
        weights,
        scores,
        zero,
        namespace,
        ObjectiveLookupOrder::WeightFirst,
    )
}

/// 先读取附加数值再读取权重并构建目标项 / Look up the auxiliary value before the weight and build objective terms.
pub fn batch_terms_value_first<B: ProduceObjectiveBackend>(
    backend: &B,
    service: &B::Object,
    keys: &B::Object,
    weights: &B::Object,
    values: &B::Object,
    zero: &B::Object,
    namespace: &B::Object,
) -> Result<B::Object, B::Error> {
    batch_terms_with_order(
        backend,
        service,
        keys,
        weights,
        Some(values),
        zero,
        namespace,
        ObjectiveLookupOrder::ValueFirst,
    )
}

#[allow(clippy::too_many_arguments)]
fn batch_terms_with_order<B: ProduceObjectiveBackend>(
    backend: &B,
    service: &B::Object,
    keys: &B::Object,
    weights: &B::Object,
    scores: Option<&B::Object>,
    zero: &B::Object,
    namespace: &B::Object,
    lookup_order: ObjectiveLookupOrder,
) -> Result<B::Object, B::Error> {
    let effective_weights = if backend.truth(weights)? {
        weights.clone()
    } else {
        backend.mapping()?
    };
    let terms = backend.list()?;
    let mut locals = ObjectiveLocals {
        reverse: backend.reverse_locals_drop(),
        weights: Some(effective_weights),
        terms: Some(terms),
        key: None,
        weight: None,
        score: None,
    };
    let mut iterator = backend.iter(keys)?;
    for next_key in iterator.by_ref() {
        locals.key = Some(next_key?);
        let key = locals.key.as_ref().expect("key was assigned");
        let (next_weight, next_score) = match lookup_order {
            ObjectiveLookupOrder::WeightFirst => {
                let weight = lookup_weight(
                    backend,
                    service,
                    locals.weights.as_ref().expect("weights exist"),
                    key,
                )?;
                let score = match scores {
                    Some(scores) => Some(lookup_value(backend, scores, key, zero)?),
                    None => None,
                };
                (weight, score)
            }
            ObjectiveLookupOrder::ValueFirst => {
                let score = match scores {
                    Some(scores) => Some(lookup_value(backend, scores, key, zero)?),
                    None => None,
                };
                let weight = lookup_weight(
                    backend,
                    service,
                    locals.weights.as_ref().expect("weights exist"),
                    key,
                )?;
                (weight, score)
            }
        };
        locals.weight = Some(next_weight);
        locals.score = next_score;
        let weight = locals.weight.as_ref().expect("weight was assigned");
        if !backend.greater(weight, zero)? {
            continue;
        }
        if let Some(score) = &locals.score
            && !backend.greater(score, zero)?
        {
            continue;
        }
        let constructor = backend.global(
            namespace,
            if locals.score.is_some() {
                "QualityObjectiveTerm"
            } else {
                "BatchObjectiveTerm"
            },
        )?;
        let variable = call_method(backend, service, "_var_name", std::slice::from_ref(key))?;
        let mut fields = vec![("batch_key", key.clone()), ("weight", weight.clone())];
        if let Some(score) = &locals.score {
            fields.push(("quality_score", score.clone()));
        }
        fields.push(("variable_name", variable));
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

/// 按宿主格式协议构造批次名称 / Format batch names using host formatting protocols.
pub fn batch_name<B: ProduceObjectiveBackend>(
    backend: &B,
    service: &B::Object,
    key: &B::Object,
    variable_prefix: Option<&str>,
) -> Result<B::Object, B::Error> {
    let prefix = match variable_prefix {
        Some(prefix) => backend.text(prefix)?,
        None => {
            let value = backend.attr(service, "objective_name")?;
            let value = backend.format(&value)?;
            backend.join(&[value, backend.text("_")?])?
        }
    };
    let key = backend.format(key)?;
    backend.join(&[prefix, key])
}
