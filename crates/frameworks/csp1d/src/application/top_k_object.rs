//! 通过宿主对象协议选择 CSP1D Top-K 方案。 /
//! Select CSP1D top-K plans using host-object protocols.

use ospf_rust_framework::python_sort::{
    PythonSortMode, TryPythonSortable, try_python_list_sort_with_mode,
};

/// Top-K 评分、比较及切片所需的宿主协议。 / Host protocols for scoring, sorting and slicing.
pub trait Csp1dTopKObjectHost {
    /// 宿主对象。 / Host object.
    type Object: Clone;
    /// 宿主迭代器。 / Host iterator.
    type Iterator;
    /// 宿主协议错误。 / Host protocol error.
    type Error;

    /// 创建迭代器。 / Create an iterator.
    fn iter(&self, value: &Self::Object) -> Result<Self::Iterator, Self::Error>;
    /// 取得下一项。 / Get the next item.
    fn next(&self, iterator: &mut Self::Iterator) -> Result<Option<Self::Object>, Self::Error>;
    /// 读取方案余料。 / Read plan waste.
    fn waste(&self, plan: &Self::Object) -> Result<Self::Object, Self::Error>;
    /// 读取方案产品。 / Read plan products.
    fn products(&self, plan: &Self::Object) -> Result<Self::Object, Self::Error>;
    /// 解包产品及数量。 / Unpack product and quantity.
    fn product_quantity(
        &self,
        item: &Self::Object,
    ) -> Result<(Self::Object, Self::Object), Self::Error>;
    /// 通过公开读取方法查询影子价格。 / Read a shadow price through the public method.
    fn price(
        &self,
        prices: &Self::Object,
        product: &Self::Object,
    ) -> Result<Self::Object, Self::Error>;
    /// 按宿主协议相乘。 / Multiply using host protocols.
    fn multiply(
        &self,
        left: &Self::Object,
        right: &Self::Object,
    ) -> Result<Self::Object, Self::Error>;
    /// 按宿主原位减法协议相减。 / Subtract using the host in-place protocol.
    fn subtract(
        &self,
        left: &Self::Object,
        right: &Self::Object,
    ) -> Result<Self::Object, Self::Error>;
    /// 按宿主协议比较评分。 / Compare scores using host protocols.
    fn less(&self, left: &Self::Object, right: &Self::Object) -> Result<bool, Self::Error>;
    /// 在读取切片上限前解析结果构造器。 / Resolve the result constructor before the slice limit.
    fn result_constructor(&self) -> Result<Self::Object, Self::Error>;
    /// 在排序后读取切片上限并计算结果数量。 / Read the slice limit after sorting.
    fn selection_count(&self, selector: &Self::Object, len: usize) -> Result<usize, Self::Error>;
    /// 使用选中评分和方案调用结果构造器。 / Invoke the result constructor with selected scores and plans.
    fn result(
        &self,
        constructor: &Self::Object,
        selected: Vec<(Self::Object, Self::Object)>,
    ) -> Result<Self::Object, Self::Error>;
    /// 判断评分是否先于产品和数量释放。 / Whether scores are released before product and quantity.
    fn release_scores_first(&self) -> bool;
    /// 异常时为宿主 traceback 保留评分和循环变量。 /
    /// Retain scores and loop variables for the host traceback on failure.
    fn retain_failure(
        &self,
        scored: Vec<(Self::Object, Self::Object)>,
        locals: [Option<&Self::Object>; 4],
    );
}

struct ScoredPlan<'a, H: Csp1dTopKObjectHost> {
    host: &'a H,
    plan: H::Object,
    score: H::Object,
}

impl<H: Csp1dTopKObjectHost> Clone for ScoredPlan<'_, H> {
    fn clone(&self) -> Self {
        Self {
            host: self.host,
            plan: self.plan.clone(),
            score: self.score.clone(),
        }
    }
}

impl<H: Csp1dTopKObjectHost> TryPythonSortable for ScoredPlan<'_, H> {
    type Error = H::Error;

    fn try_python_less(&self, right: &Self) -> Result<bool, Self::Error> {
        self.host.less(&self.score, &right.score)
    }
}

/// 逐方案评分、稳定排序并保留原始方案对象。 /
/// Score plans in order, sort stably, and preserve the original plan objects.
pub fn select_csp1d_top_k_objects<H: Csp1dTopKObjectHost>(
    host: &H,
    selector: &H::Object,
    plans: &H::Object,
    prices: &H::Object,
    mode: PythonSortMode,
) -> Result<H::Object, H::Error> {
    let mut scored = Vec::new();
    let mut last_plan = None;
    let mut last_score = None;
    let mut last_product = None;
    let mut last_quantity = None;

    macro_rules! try_host {
        ($result:expr) => {
            match $result {
                Ok(value) => value,
                Err(error) => {
                    host.retain_failure(
                        scored
                            .iter()
                            .map(|entry: &ScoredPlan<'_, H>| {
                                (entry.score.clone(), entry.plan.clone())
                            })
                            .collect(),
                        [
                            last_plan.as_ref(),
                            last_score.as_ref(),
                            last_product.as_ref(),
                            last_quantity.as_ref(),
                        ],
                    );
                    return Err(error);
                }
            }
        };
    }

    let mut plans = try_host!(host.iter(plans));
    while let Some(plan) = try_host!(host.next(&mut plans)) {
        last_plan = Some(plan.clone());
        let mut score = try_host!(host.waste(&plan));
        last_score = Some(score.clone());
        let product_source = try_host!(host.products(&plan));
        let mut products = try_host!(host.iter(&product_source));
        drop(product_source);
        while let Some(item) = try_host!(host.next(&mut products)) {
            let (product, quantity) = try_host!(host.product_quantity(&item));
            drop(item);
            last_product = Some(product.clone());
            last_quantity = Some(quantity.clone());
            let price = try_host!(host.price(prices, &product));
            let amount = try_host!(host.multiply(&price, &quantity));
            drop(price);
            let next_score = try_host!(host.subtract(&score, &amount));
            drop(amount);
            score = next_score;
            last_score = Some(score.clone());
        }
        drop(products);
        scored.push(ScoredPlan { host, plan, score });
    }
    drop(plans);
    try_host!(try_python_list_sort_with_mode(&mut scored, mode));
    let constructor = try_host!(host.result_constructor());
    let count = try_host!(host.selection_count(selector, scored.len()));
    let selected = scored
        .iter()
        .take(count)
        .map(|entry| (entry.score.clone(), entry.plan.clone()))
        .collect();
    let result = try_host!(host.result(&constructor, selected));
    drop(constructor);
    if host.release_scores_first() {
        while let Some(entry) = scored.pop() {
            drop(entry);
        }
        drop(last_plan);
        drop(last_score);
        drop(last_product);
        drop(last_quantity);
    } else {
        drop(last_quantity);
        drop(last_product);
        drop(last_score);
        drop(last_plan);
        while let Some(entry) = scored.pop() {
            drop(entry);
        }
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::convert::Infallible;
    use std::rc::Rc;

    use super::{Csp1dTopKObjectHost, PythonSortMode, select_csp1d_top_k_objects};

    struct IteratorState {
        remaining: std::vec::IntoIter<u8>,
        label: &'static str,
        events: Rc<RefCell<Vec<&'static str>>>,
    }

    impl Drop for IteratorState {
        fn drop(&mut self) {
            self.events.borrow_mut().push(self.label);
        }
    }

    struct Host(Rc<RefCell<Vec<&'static str>>>);

    impl Csp1dTopKObjectHost for Host {
        type Object = u8;
        type Iterator = IteratorState;
        type Error = Infallible;

        fn iter(&self, value: &u8) -> Result<IteratorState, Infallible> {
            let (values, label) = match value {
                1 => (vec![2], "drop plans"),
                3 => (vec![], "drop products"),
                _ => unreachable!(),
            };
            Ok(IteratorState {
                remaining: values.into_iter(),
                label,
                events: self.0.clone(),
            })
        }

        fn next(&self, iterator: &mut IteratorState) -> Result<Option<u8>, Infallible> {
            Ok(iterator.remaining.next())
        }

        fn waste(&self, _: &u8) -> Result<u8, Infallible> {
            Ok(4)
        }

        fn products(&self, _: &u8) -> Result<u8, Infallible> {
            Ok(3)
        }

        fn product_quantity(&self, _: &u8) -> Result<(u8, u8), Infallible> {
            unreachable!()
        }

        fn price(&self, _: &u8, _: &u8) -> Result<u8, Infallible> {
            unreachable!()
        }

        fn multiply(&self, _: &u8, _: &u8) -> Result<u8, Infallible> {
            unreachable!()
        }

        fn subtract(&self, _: &u8, _: &u8) -> Result<u8, Infallible> {
            unreachable!()
        }

        fn less(&self, _: &u8, _: &u8) -> Result<bool, Infallible> {
            unreachable!()
        }

        fn result_constructor(&self) -> Result<u8, Infallible> {
            self.0.borrow_mut().push("constructor lookup");
            Ok(5)
        }

        fn selection_count(&self, _: &u8, len: usize) -> Result<usize, Infallible> {
            self.0.borrow_mut().push("slice");
            Ok(len)
        }

        fn result(&self, constructor: &u8, selected: Vec<(u8, u8)>) -> Result<u8, Infallible> {
            assert_eq!(*constructor, 5);
            assert_eq!(selected, [(4, 2)]);
            self.0.borrow_mut().push("result");
            Ok(6)
        }

        fn release_scores_first(&self) -> bool {
            false
        }

        fn retain_failure(&self, _: Vec<(u8, u8)>, _: [Option<&u8>; 4]) {}
    }

    #[test]
    fn resolves_constructor_after_iteration_and_before_slicing() {
        let events = Rc::new(RefCell::new(Vec::new()));
        let host = Host(events.clone());
        let result = select_csp1d_top_k_objects(&host, &0, &1, &0, PythonSortMode::Cpython313);

        assert_eq!(result, Ok(6));
        assert_eq!(
            *events.borrow(),
            [
                "drop products",
                "drop plans",
                "constructor lookup",
                "slice",
                "result"
            ]
        );
    }
}
