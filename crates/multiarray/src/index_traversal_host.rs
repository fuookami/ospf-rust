//! 多维索引推进的宿主协议。 / Host protocols for multidimensional index traversal.

/// 保留宿主对象、数值与可覆写方法的索引迭代边界。 /
/// Index traversal boundary preserving host objects, numeric operations and overrides.
pub trait HostIndexTraversal {
    /// 索引维度值。 / Dimension index value.
    type Dimension;
    /// 维度迭代器。 / Dimension iterator.
    type Dimensions;
    /// 迭代位置快照。 / Iteration-position snapshot.
    type Output;
    /// 宿主协议错误。 / Host protocol error.
    type Error;

    /// 判断迭代器是否耗尽。 / Check whether the iterator is exhausted.
    fn exhausted(&mut self) -> Result<bool, Self::Error>;
    /// 构造当前迭代位置。 / Construct the current iteration position.
    fn snapshot(&mut self) -> Result<Self::Output, Self::Error>;
    /// 递增迭代计数。 / Increment the iteration count.
    fn increment_iteration(&mut self) -> Result<(), Self::Error>;
    /// 判断递增后是否还有位置。 / Check for another position after incrementing.
    fn has_more(&mut self) -> Result<bool, Self::Error>;
    /// 判断是否按列优先推进。 / Check whether to advance in column-major order.
    fn column_major(&mut self) -> Result<bool, Self::Error>;
    /// 调用宿主可覆写的推进方法。 / Call the host's overridable advance method.
    fn call_advance(&mut self, column_major: bool) -> Result<(), Self::Error>;
    /// 依访问顺序取得维度迭代器。 / Obtain a dimension iterator in access order.
    fn dimensions(&mut self, column_major: bool) -> Result<Self::Dimensions, Self::Error>;
    /// 读取下一维。 / Read the next dimension.
    fn next_dimension(
        &mut self,
        dimensions: &mut Self::Dimensions,
    ) -> Result<Option<Self::Dimension>, Self::Error>;
    /// 原位递增指定维的索引。 / Increment the index at the given dimension in place.
    fn increment_dimension(&mut self, dimension: &Self::Dimension) -> Result<(), Self::Error>;
    /// 判断指定维索引是否仍在形状内。 / Check whether that index remains within the shape.
    fn within_dimension(&mut self, dimension: &Self::Dimension) -> Result<bool, Self::Error>;
    /// 将指定维索引置零。 / Reset that dimension's index to zero.
    fn reset_dimension(&mut self, dimension: &Self::Dimension) -> Result<(), Self::Error>;
}

/// 按宿主原有顺序产生位置并按需推进。 / Produce a position and advance in the host's original order.
pub fn next_host_index<H: HostIndexTraversal>(host: &mut H) -> Result<Option<H::Output>, H::Error> {
    if host.exhausted()? {
        return Ok(None);
    }
    let result = host.snapshot()?;
    host.increment_iteration()?;
    if host.has_more()? {
        let column_major = host.column_major()?;
        host.call_advance(column_major)?;
    }
    Ok(Some(result))
}

/// 按行或列顺序逐维进位。 / Carry across dimensions in row- or column-major order.
pub fn advance_host_index<H: HostIndexTraversal>(
    host: &mut H,
    column_major: bool,
) -> Result<(), H::Error> {
    let mut dimensions = host.dimensions(column_major)?;
    while let Some(dimension) = host.next_dimension(&mut dimensions)? {
        host.increment_dimension(&dimension)?;
        if host.within_dimension(&dimension)? {
            return Ok(());
        }
        host.reset_dimension(&dimension)?;
    }
    Ok(())
}

/// 保留宿主迭代与数值协议的形状乘积边界。 / Host shape product with iteration and numeric protocols.
pub trait HostIndexShapeProduct {
    /// 累乘结果。 / Accumulated product.
    type Product;
    /// 形状维度。 / Shape dimension.
    type Factor;
    /// 维度迭代器。 / Dimension iterator.
    type Factors;
    /// 宿主协议错误。 / Host protocol error.
    type Error;

    /// 创建乘法单位元。 / Create the multiplicative identity.
    fn initial_product(&mut self) -> Result<Self::Product, Self::Error>;
    /// 取得形状迭代器。 / Obtain the shape iterator.
    fn product_dimensions(&mut self) -> Result<Self::Factors, Self::Error>;
    /// 读取下一维。 / Read the next dimension.
    fn next_product_dimension(
        &mut self,
        dimensions: &mut Self::Factors,
    ) -> Result<Option<Self::Factor>, Self::Error>;
    /// 按宿主原位乘法协议累乘。 / Multiply using the host's in-place numeric protocol.
    fn multiply_product(
        &mut self,
        product: Self::Product,
        dimension: &Self::Factor,
    ) -> Result<Self::Product, Self::Error>;
}

/// 按给定形状的迭代顺序计算维度乘积。 / Multiply shape dimensions in their iteration order.
pub fn host_index_shape_product<H: HostIndexShapeProduct>(
    host: &mut H,
) -> Result<H::Product, H::Error> {
    let mut product = host.initial_product()?;
    let mut dimensions = host.product_dimensions()?;
    while let Some(dimension) = host.next_product_dimension(&mut dimensions)? {
        product = host.multiply_product(product, &dimension)?;
    }
    Ok(product)
}

/// 保留宿主持久化笛卡尔迭代的状态与协议。 /
/// Host protocol and imperative state for lazy Cartesian-product traversal.
pub trait HostCartesianProduct {
    /// 单维值迭代器。 / Iterator over one dimension.
    type Values;
    /// 单维产生的值。 / Value produced by one dimension.
    type Value;
    /// 完整组合的宿主快照。 / Host snapshot of a complete combination.
    type Output;
    /// 宿主协议错误。 / Host protocol error.
    type Error;

    /// 读取当前维数。 / Read the current dimension count.
    fn dimension_count(&mut self) -> Result<usize, Self::Error>;
    /// 为指定维度创建值迭代器。 / Create the value iterator for one dimension.
    fn dimension_values(&mut self, dimension: usize) -> Result<Self::Values, Self::Error>;
    /// 读取单维的下一个值。 / Read the next value from one dimension.
    fn next_value(&mut self, values: &mut Self::Values)
    -> Result<Option<Self::Value>, Self::Error>;
    /// 将当前完整值序列发布为宿主输出。 / Publish the current complete value sequence.
    fn snapshot(&mut self, values: &[Self::Value]) -> Result<Self::Output, Self::Error>;
    /// 构造原生容量错误。 / Construct a native-capacity error.
    fn capacity_error(&mut self) -> Self::Error;
}

/// 惰性笛卡尔积状态机。 / Lazy Cartesian-product state machine.
///
/// 活动维度迭代器保留到耗尽；外层值推进后，深层迭代器按原语义重新创建。
/// Active iterators survive until exhaustion; deeper iterators are recreated after an
/// outer value advances.
pub struct HostCartesianProductState<I, V> {
    iterators: Vec<I>,
    values: Vec<V>,
    started: bool,
    finished: bool,
}

impl<I, V> Default for HostCartesianProductState<I, V> {
    fn default() -> Self {
        Self::new()
    }
}

impl<I, V> HostCartesianProductState<I, V> {
    /// 创建尚未开始的空状态。 / Create an unstarted empty state.
    pub fn new() -> Self {
        Self {
            iterators: Vec::new(),
            values: Vec::new(),
            started: false,
            finished: false,
        }
    }

    /// 判断状态是否永久耗尽。 / Return whether the state is permanently exhausted.
    pub fn is_finished(&self) -> bool {
        self.finished
    }

    /// 读取活动维度迭代器。 / Read the active dimension iterators.
    pub fn iterators(&self) -> impl ExactSizeIterator<Item = &I> {
        self.iterators.iter()
    }

    /// 读取当前值路径。 / Read the current value path.
    pub fn values(&self) -> impl ExactSizeIterator<Item = &V> {
        self.values.iter()
    }

    /// 释放全部宿主状态并终止枚举。 / Release all host state and terminate enumeration.
    pub fn clear(&mut self) {
        self.iterators.clear();
        self.values.clear();
        self.started = true;
        self.finished = true;
    }

    /// 生成下一个组合。 / Produce the next combination.
    pub fn next<H>(&mut self, host: &mut H) -> Result<Option<H::Output>, H::Error>
    where
        H: HostCartesianProduct<Values = I, Value = V>,
    {
        if self.finished {
            return Ok(None);
        }
        if !self.started {
            self.started = true;
            return self.descend(host, 0);
        }

        loop {
            let Some(dimension) = self.iterators.len().checked_sub(1) else {
                self.finished = true;
                return Ok(None);
            };
            let next = host.next_value(&mut self.iterators[dimension])?;
            let Some(value) = next else {
                self.iterators.pop();
                self.values.pop();
                continue;
            };
            self.values[dimension] = value;
            return self.descend(host, dimension + 1);
        }
    }

    fn descend<H>(
        &mut self,
        host: &mut H,
        mut dimension: usize,
    ) -> Result<Option<H::Output>, H::Error>
    where
        H: HostCartesianProduct<Values = I, Value = V>,
    {
        debug_assert_eq!(dimension, self.iterators.len());
        loop {
            let count = host.dimension_count()?;
            if dimension == count {
                let output = host.snapshot(&self.values)?;
                if self.values.is_empty() {
                    self.finished = true;
                }
                return Ok(Some(output));
            }

            self.iterators
                .try_reserve(1)
                .map_err(|_| host.capacity_error())?;
            self.values
                .try_reserve(1)
                .map_err(|_| host.capacity_error())?;
            let mut iterators = host.dimension_values(dimension)?;
            let Some(value) = host.next_value(&mut iterators)? else {
                self.finished = true;
                return Ok(None);
            };
            self.iterators.push(iterators);
            self.values.push(value);
            dimension = dimension
                .checked_add(1)
                .ok_or_else(|| host.capacity_error())?;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Host {
        shape: [usize; 2],
        current: [usize; 2],
        iteration: usize,
        events: Vec<&'static str>,
        fail: bool,
    }

    impl HostIndexTraversal for Host {
        type Dimension = usize;
        type Dimensions = std::vec::IntoIter<usize>;
        type Output = [usize; 2];
        type Error = &'static str;

        fn exhausted(&mut self) -> Result<bool, Self::Error> {
            self.events.push("exhausted");
            Ok(self.iteration >= 4)
        }
        fn snapshot(&mut self) -> Result<Self::Output, Self::Error> {
            self.events.push("snapshot");
            Ok(self.current)
        }
        fn increment_iteration(&mut self) -> Result<(), Self::Error> {
            self.events.push("iteration");
            self.iteration += 1;
            Ok(())
        }
        fn has_more(&mut self) -> Result<bool, Self::Error> {
            self.events.push("has_more");
            Ok(self.iteration < 4)
        }
        fn column_major(&mut self) -> Result<bool, Self::Error> {
            self.events.push("order");
            Ok(false)
        }
        fn call_advance(&mut self, column_major: bool) -> Result<(), Self::Error> {
            self.events.push("advance");
            if self.fail {
                Err("advance failed")
            } else {
                advance_host_index(self, column_major)
            }
        }
        fn dimensions(&mut self, column_major: bool) -> Result<Self::Dimensions, Self::Error> {
            Ok(if column_major { vec![0, 1] } else { vec![1, 0] }.into_iter())
        }
        fn next_dimension(
            &mut self,
            dimensions: &mut Self::Dimensions,
        ) -> Result<Option<Self::Dimension>, Self::Error> {
            Ok(dimensions.next())
        }
        fn increment_dimension(&mut self, dimension: &usize) -> Result<(), Self::Error> {
            self.current[*dimension] += 1;
            Ok(())
        }
        fn within_dimension(&mut self, dimension: &usize) -> Result<bool, Self::Error> {
            Ok(self.current[*dimension] < self.shape[*dimension])
        }
        fn reset_dimension(&mut self, dimension: &usize) -> Result<(), Self::Error> {
            self.current[*dimension] = 0;
            Ok(())
        }
    }

    fn host() -> Host {
        Host {
            shape: [2, 2],
            current: [0, 1],
            iteration: 0,
            events: Vec::new(),
            fail: false,
        }
    }

    #[test]
    fn next_snapshots_before_increment_and_carries_in_order() {
        let mut host = host();
        assert_eq!(next_host_index(&mut host), Ok(Some([0, 1])));
        assert_eq!(host.current, [1, 0]);
        assert_eq!(
            host.events,
            [
                "exhausted",
                "snapshot",
                "iteration",
                "has_more",
                "order",
                "advance"
            ]
        );
        advance_host_index(&mut host, true).unwrap();
        assert_eq!(host.current, [0, 1]);
    }

    #[test]
    fn failure_preserves_the_increment_and_stops_publication() {
        let mut host = host();
        host.fail = true;
        assert_eq!(next_host_index(&mut host), Err("advance failed"));
        assert_eq!(host.iteration, 1);
        assert_eq!(host.current, [0, 1]);
        host.iteration = 4;
        host.events.clear();
        assert_eq!(next_host_index(&mut host), Ok(None));
        assert_eq!(host.events, ["exhausted"]);
    }

    struct ProductHost {
        dimensions: Vec<i32>,
        seen: Vec<i32>,
    }

    impl HostIndexShapeProduct for ProductHost {
        type Product = i32;
        type Factor = i32;
        type Factors = std::vec::IntoIter<i32>;
        type Error = &'static str;

        fn initial_product(&mut self) -> Result<i32, Self::Error> {
            Ok(1)
        }
        fn product_dimensions(&mut self) -> Result<Self::Factors, Self::Error> {
            Ok(self.dimensions.clone().into_iter())
        }
        fn next_product_dimension(
            &mut self,
            dimensions: &mut Self::Factors,
        ) -> Result<Option<i32>, Self::Error> {
            Ok(dimensions.next())
        }
        fn multiply_product(&mut self, product: i32, dimension: &i32) -> Result<i32, Self::Error> {
            self.seen.push(*dimension);
            if *dimension == 0 {
                Err("product failed")
            } else {
                Ok(product * dimension)
            }
        }
    }

    #[test]
    fn shape_product_preserves_order_and_stops_on_error() {
        let mut host = ProductHost {
            dimensions: vec![2, 3],
            seen: Vec::new(),
        };
        assert_eq!(host_index_shape_product(&mut host), Ok(6));
        assert_eq!(host.seen, [2, 3]);

        host.dimensions = vec![4, 0, 5];
        host.seen.clear();
        assert_eq!(host_index_shape_product(&mut host), Err("product failed"));
        assert_eq!(host.seen, [4, 0]);

        host.dimensions.clear();
        assert_eq!(host_index_shape_product(&mut host), Ok(1));
    }

    struct CartesianHost {
        dimensions: Vec<Vec<i32>>,
        failure: Option<i32>,
    }

    struct CartesianValues(std::vec::IntoIter<i32>);

    impl HostCartesianProduct for CartesianHost {
        type Values = CartesianValues;
        type Value = i32;
        type Output = Vec<i32>;
        type Error = &'static str;

        fn dimension_count(&mut self) -> Result<usize, Self::Error> {
            Ok(self.dimensions.len())
        }

        fn dimension_values(&mut self, dimension: usize) -> Result<Self::Values, Self::Error> {
            Ok(CartesianValues(
                self.dimensions[dimension].clone().into_iter(),
            ))
        }

        fn next_value(
            &mut self,
            values: &mut Self::Values,
        ) -> Result<Option<Self::Value>, Self::Error> {
            let value = values.0.next();
            if value.is_some() && value == self.failure {
                Err("value iteration failed")
            } else {
                Ok(value)
            }
        }

        fn snapshot(&mut self, values: &[Self::Value]) -> Result<Self::Output, Self::Error> {
            Ok(values.to_vec())
        }

        fn capacity_error(&mut self) -> Self::Error {
            "capacity exceeded"
        }
    }

    fn collect_cartesian(dimensions: Vec<Vec<i32>>) -> (Vec<Vec<i32>>, Result<(), &'static str>) {
        let mut host = CartesianHost {
            dimensions,
            failure: None,
        };
        let mut state = HostCartesianProductState::new();
        let mut output = Vec::new();
        let result = loop {
            match state.next(&mut host) {
                Ok(Some(values)) => output.push(values),
                Ok(None) => break Ok(()),
                Err(error) => break Err(error),
            }
        };
        (output, result)
    }

    #[test]
    fn cartesian_state_uses_row_major_order_without_recursive_frames() {
        let (output, result) = collect_cartesian(vec![vec![0, 1], vec![2, 3, 4]]);
        assert_eq!(result, Ok(()));
        assert_eq!(
            output,
            vec![
                vec![0, 2],
                vec![0, 3],
                vec![0, 4],
                vec![1, 2],
                vec![1, 3],
                vec![1, 4],
            ]
        );
    }

    #[test]
    fn cartesian_state_preserves_nullary_identity_and_empty_factors() {
        assert_eq!(collect_cartesian(Vec::new()), (vec![vec![]], Ok(())));
        assert_eq!(
            collect_cartesian(vec![vec![1], Vec::new(), vec![2]]),
            (Vec::new(), Ok(()))
        );
    }

    #[test]
    fn cartesian_state_stops_on_host_error_without_publishing_partial_output() {
        let mut host = CartesianHost {
            dimensions: vec![vec![1, 2], vec![3, 4]],
            failure: Some(3),
        };
        let mut state = HostCartesianProductState::new();
        assert_eq!(state.next(&mut host), Err("value iteration failed"));
        assert!(!state.is_finished());
    }
}
