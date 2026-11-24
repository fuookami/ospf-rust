//! 按宿主对象协议管理列生成状态。 /
//! Manage column-generation state through host-object protocols.

use std::sync::{Arc, Mutex, MutexGuard};

use num_bigint::BigInt;

/// 列对象与比较操作所需的宿主协议。 / Host protocols for column objects and comparisons.
pub trait Csp1dColumnObjectHost {
    /// 当前调用中的宿主对象。 / Host object bound to the current call.
    type Object;
    /// 可跨调用保留的宿主对象。 / Host object retained across calls.
    type Stored: Clone;
    /// 宿主迭代器。 / Host iterator.
    type Iterator;
    /// 宿主协议错误。 / Host protocol error.
    type Error;

    /// 判断对象真值。 / Test object truthiness.
    fn truth(&self, value: &Self::Object) -> Result<bool, Self::Error>;
    /// 创建迭代器。 / Create an iterator.
    fn iter(&self, value: &Self::Object) -> Result<Self::Iterator, Self::Error>;
    /// 在迭代前查询原始可迭代对象的长度提示。 /
    /// Query the original iterable's length hint before iteration.
    fn length_hint(&self, value: &Self::Object) -> Result<usize, Self::Error>;
    /// 分配失败时返回宿主内存错误。 / Return a host memory error when allocation fails.
    fn allocation_failure(&self) -> Self::Error;
    /// 取得下一项。 / Get the next item.
    fn next(&self, iterator: &mut Self::Iterator) -> Result<Option<Self::Object>, Self::Error>;
    /// 保留对象身份。 / Retain an object's identity.
    fn retain(&self, value: &Self::Object) -> Self::Stored;
    /// 恢复当前调用中的对象。 / Bind a retained object to the current call.
    fn bind(&self, value: &Self::Stored) -> Self::Object;
    /// 按宿主协议创建名称集合。 / Construct the name set using host protocols.
    fn name_set(&self, names: &Self::Object) -> Result<Self::Object, Self::Error>;
    /// 读取列名称。 / Read a column's name.
    fn column_name(&self, column: &Self::Object) -> Result<Self::Object, Self::Error>;
    /// 判断名称集合是否包含名称。 / Test whether the name set contains a name.
    fn contains(&self, names: &Self::Object, name: &Self::Object) -> Result<bool, Self::Error>;
    /// 按宿主比较协议判断迭代数是否达到上限。 /
    /// Compare the iteration count with its limit through host protocols.
    fn reached_limit(&self, iteration: &BigInt, limit: &Self::Stored) -> Result<bool, Self::Error>;
    /// 调用影子价格更新器。 / Invoke the shadow-price updater.
    fn invoke_price_updater(
        &self,
        updater: &Self::Object,
        prices: &Self::Object,
    ) -> Result<(), Self::Error>;
    /// 调用最终解提取器。 / Invoke the final-solution extractor.
    fn invoke_solution_extractor(
        &self,
        extractor: &Self::Object,
    ) -> Result<Self::Object, Self::Error>;
}

type Columns<S> = Arc<Mutex<Vec<S>>>;

struct State<S> {
    columns: Columns<S>,
    iteration: BigInt,
    converged: bool,
    limit: Option<S>,
}

/// Rust 唯一持有的列对象和迭代状态。 / Rust-owned column objects and iteration state.
pub struct Csp1dColumnObjectLifecycle<S> {
    state: Mutex<State<S>>,
}

fn lock<T>(value: &Mutex<T>) -> MutexGuard<'_, T> {
    value.lock().unwrap_or_else(|error| error.into_inner())
}

impl<S: Clone> Csp1dColumnObjectLifecycle<S> {
    /// 创建空状态并保留迭代上限对象。 / Create empty state retaining the iteration limit.
    pub fn new(limit: S) -> Self {
        Self {
            state: Mutex::new(State {
                columns: Arc::new(Mutex::new(Vec::new())),
                iteration: BigInt::from(0),
                converged: false,
                limit: Some(limit),
            }),
        }
    }

    fn columns(&self) -> Columns<S> {
        Arc::clone(&lock(&self.state).columns)
    }

    fn extend<H>(&self, host: &H, values: &H::Object) -> Result<(), H::Error>
    where
        H: Csp1dColumnObjectHost<Stored = S>,
    {
        let columns = self.columns();
        let mut iterator = host.iter(values)?;
        let hint = host.length_hint(values)?;
        let reserved = {
            let mut columns = lock(&columns);
            if hint <= isize::MAX as usize && columns.len() <= isize::MAX as usize - hint {
                columns.try_reserve_exact(hint).is_ok()
            } else {
                true
            }
        };
        if !reserved {
            return Err(host.allocation_failure());
        }
        while let Some(value) = host.next(&mut iterator)? {
            lock(&columns).push(host.retain(&value));
        }
        Ok(())
    }

    /// 注册初始列，空输入返回 false；迭代失败保留已追加的列。 /
    /// Register initial columns; return false when empty and retain partial additions on error.
    pub fn register<H>(&self, host: &H, values: &H::Object) -> Result<bool, H::Error>
    where
        H: Csp1dColumnObjectHost<Stored = S>,
    {
        if !host.truth(values)? {
            return Ok(false);
        }
        self.extend(host, values)?;
        let mut state = lock(&self.state);
        state.iteration = BigInt::from(0);
        state.converged = false;
        Ok(true)
    }

    /// 追加列，保留宿主真值和迭代协议。 / Append columns using host truth and iteration.
    pub fn add_columns<H>(&self, host: &H, values: &H::Object) -> Result<(), H::Error>
    where
        H: Csp1dColumnObjectHost<Stored = S>,
    {
        if host.truth(values)? {
            self.extend(host, values)?;
        }
        Ok(())
    }

    /// 按宿主名称集合过滤列，成功后才替换当前列表。 /
    /// Filter by the host name set and replace the current list only after success.
    pub fn remove_columns<H>(&self, host: &H, names: &H::Object) -> Result<(), H::Error>
    where
        H: Csp1dColumnObjectHost<Stored = S>,
    {
        let names = host.name_set(names)?;
        let original = self.columns();
        let mut retained = Vec::new();
        let mut index = 0;
        loop {
            let next = lock(&original).get(index).cloned();
            let Some(stored) = next else { break };
            index += 1;
            let column = host.bind(&stored);
            let name = host.column_name(&column)?;
            if !host.contains(&names, &name)? {
                retained.push(stored);
            }
        }
        let previous = {
            let mut state = lock(&self.state);
            std::mem::replace(&mut state.columns, Arc::new(Mutex::new(retained)))
        };
        drop(previous);
        Ok(())
    }

    /// 推进迭代并比较上限；比较错误不会撤销迭代数。 /
    /// Advance and compare the limit; comparison errors do not roll back the count.
    pub fn advance<H>(&self, host: &H) -> Result<bool, H::Error>
    where
        H: Csp1dColumnObjectHost<Stored = S>,
    {
        let (iteration, limit) = {
            let mut state = lock(&self.state);
            state.iteration += 1;
            (state.iteration.clone(), state.limit.clone())
        };
        let Some(limit) = limit else { return Ok(false) };
        if host.reached_limit(&iteration, &limit)? {
            self.finalize();
        }
        Ok(true)
    }

    /// 先调用价格更新器，成功后再推进迭代。 /
    /// Invoke the price updater first and advance only after it succeeds.
    pub fn refresh_shadow_price<H>(
        &self,
        host: &H,
        updater: &H::Object,
        prices: &H::Object,
    ) -> Result<bool, H::Error>
    where
        H: Csp1dColumnObjectHost<Stored = S>,
    {
        host.invoke_price_updater(updater, prices)?;
        self.advance(host)
    }

    /// 通过宿主协议调用最终解提取器。 /
    /// Invoke the final-solution extractor through host protocols.
    pub fn extract_solution<H>(
        &self,
        host: &H,
        extractor: &H::Object,
    ) -> Result<H::Object, H::Error>
    where
        H: Csp1dColumnObjectHost<Stored = S>,
    {
        host.invoke_solution_extractor(extractor)
    }

    /// 标记收敛。 / Mark the lifecycle as converged.
    pub fn finalize(&self) {
        lock(&self.state).converged = true;
    }

    /// 返回迭代数。 / Return the iteration count.
    pub fn iteration(&self) -> BigInt {
        lock(&self.state).iteration.clone()
    }

    /// 返回收敛状态。 / Return the convergence state.
    pub fn converged(&self) -> bool {
        lock(&self.state).converged
    }

    /// 返回有序列对象快照。 / Return an ordered snapshot of column objects.
    pub fn active_columns(&self) -> Vec<S> {
        lock(&self.columns()).clone()
    }

    /// 返回垃圾回收需要访问的对象。 / Return objects needed for garbage-collector traversal.
    pub fn retained_objects(&self) -> Vec<S> {
        let state = lock(&self.state);
        let mut objects = lock(&state.columns).clone();
        objects.extend(state.limit.iter().cloned());
        objects
    }

    /// 释放宿主对象，析构在锁外执行。 / Release host objects and run destructors outside locks.
    pub fn clear(&self) {
        let (columns, limit) = {
            let mut state = lock(&self.state);
            (
                std::mem::replace(&mut state.columns, Arc::new(Mutex::new(Vec::new()))),
                state.limit.take(),
            )
        };
        drop(columns);
        drop(limit);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Clone, Debug, PartialEq)]
    enum Value {
        Sequence(Vec<Value>),
        Column(&'static str),
        BadName,
        Fail,
        Callback,
        CallbackFailure,
        Extractor,
        ExtractorFailure,
        Limit(BigInt),
    }

    struct Host;

    impl Csp1dColumnObjectHost for Host {
        type Object = Value;
        type Stored = Value;
        type Iterator = std::vec::IntoIter<Value>;
        type Error = &'static str;

        fn truth(&self, value: &Value) -> Result<bool, Self::Error> {
            match value {
                Value::Sequence(values) => Ok(!values.is_empty()),
                _ => Err("truth"),
            }
        }

        fn iter(&self, value: &Value) -> Result<Self::Iterator, Self::Error> {
            match value {
                Value::Sequence(values) => Ok(values.clone().into_iter()),
                _ => Err("iter"),
            }
        }

        fn length_hint(&self, _: &Value) -> Result<usize, Self::Error> {
            Ok(0)
        }

        fn allocation_failure(&self) -> Self::Error {
            "allocation"
        }

        fn next(&self, iterator: &mut Self::Iterator) -> Result<Option<Value>, Self::Error> {
            match iterator.next() {
                Some(Value::Fail) => Err("next"),
                value => Ok(value),
            }
        }

        fn retain(&self, value: &Value) -> Value {
            value.clone()
        }

        fn bind(&self, value: &Value) -> Value {
            value.clone()
        }

        fn name_set(&self, names: &Value) -> Result<Value, Self::Error> {
            Ok(names.clone())
        }

        fn column_name(&self, column: &Value) -> Result<Value, Self::Error> {
            match column {
                Value::Column(_) => Ok(column.clone()),
                _ => Err("name"),
            }
        }

        fn contains(&self, names: &Value, name: &Value) -> Result<bool, Self::Error> {
            match names {
                Value::Sequence(values) => Ok(values.contains(name)),
                _ => Err("contains"),
            }
        }

        fn reached_limit(&self, iteration: &BigInt, limit: &Value) -> Result<bool, Self::Error> {
            match limit {
                Value::Limit(limit) => Ok(iteration >= limit),
                _ => Err("limit"),
            }
        }

        fn invoke_price_updater(&self, updater: &Value, prices: &Value) -> Result<(), Self::Error> {
            match (updater, prices) {
                (Value::Callback, Value::Sequence(_)) => Ok(()),
                (Value::CallbackFailure, _) => Err("price callback"),
                _ => Err("price protocol"),
            }
        }

        fn invoke_solution_extractor(&self, extractor: &Value) -> Result<Value, Self::Error> {
            match extractor {
                Value::Extractor => Ok(Value::Column("solution")),
                Value::ExtractorFailure => Err("extractor"),
                _ => Err("extractor protocol"),
            }
        }
    }

    #[test]
    fn partial_extension_and_failed_removal_preserve_the_original_objects() {
        let state = Csp1dColumnObjectLifecycle::new(Value::Limit(4.into()));
        assert!(
            state
                .register(&Host, &Value::Sequence(vec![Value::Column("a")]))
                .unwrap()
        );
        assert!(state.advance(&Host).unwrap());
        assert_eq!(
            state.register(
                &Host,
                &Value::Sequence(vec![Value::Column("b"), Value::Fail])
            ),
            Err("next")
        );
        assert_eq!(state.iteration(), BigInt::from(1));
        assert_eq!(
            state.active_columns(),
            vec![Value::Column("a"), Value::Column("b")]
        );
        state
            .add_columns(&Host, &Value::Sequence(vec![Value::BadName]))
            .unwrap();
        assert_eq!(
            state.remove_columns(&Host, &Value::Sequence(vec![Value::Column("a")])),
            Err("name")
        );
        assert_eq!(state.active_columns().len(), 3);
    }

    #[test]
    fn iteration_has_no_i64_limit() {
        let limit: BigInt = BigInt::from(i64::MAX) + 2;
        let state = Csp1dColumnObjectLifecycle::new(Value::Limit(limit.clone()));
        lock(&state.state).iteration = BigInt::from(i64::MAX);
        assert!(state.advance(&Host).unwrap());
        assert_eq!(state.iteration(), BigInt::from(i64::MAX) + 1);
        assert!(!state.converged());
        assert!(state.advance(&Host).unwrap());
        assert_eq!(state.iteration(), limit);
        assert!(state.converged());
    }

    #[test]
    fn refresh_invokes_the_callback_before_advancing_and_stops_on_failure() {
        let state = Csp1dColumnObjectLifecycle::new(Value::Limit(1.into()));
        let prices = Value::Sequence(Vec::new());

        assert_eq!(
            state.refresh_shadow_price(&Host, &Value::CallbackFailure, &prices),
            Err("price callback")
        );
        assert_eq!(state.iteration(), BigInt::from(0));
        assert!(!state.converged());

        assert!(
            state
                .refresh_shadow_price(&Host, &Value::Callback, &prices)
                .unwrap()
        );
        assert_eq!(state.iteration(), BigInt::from(1));
        assert!(state.converged());
    }

    #[test]
    fn solution_extraction_returns_the_host_object_and_propagates_errors() {
        let state = Csp1dColumnObjectLifecycle::new(Value::Limit(1.into()));
        assert_eq!(
            state.extract_solution(&Host, &Value::Extractor).unwrap(),
            Value::Column("solution")
        );
        assert_eq!(
            state.extract_solution(&Host, &Value::ExtractorFailure),
            Err("extractor")
        );
    }
}
