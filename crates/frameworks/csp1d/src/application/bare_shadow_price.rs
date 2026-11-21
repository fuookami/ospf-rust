//! 裸值影子价格生命周期 / Bare-value shadow-price lifecycle
//!
//! 保留 Python 公开生命周期的首次插入顺序、历史快照和容差收敛语义。
//! Preserves the existing Python lifecycle's first-insertion order, history
//! snapshots, and tolerance-based convergence semantics.

/// 有序影子价格记录 / Ordered shadow-price record
#[derive(Debug, Clone, PartialEq)]
pub struct BareCsp1dShadowPrice {
    /// 产品身份 / Product identity
    pub product: String,
    /// 影子价格 / Shadow price
    pub price: f64,
}

/// 裸值影子价格生命周期 / Bare-value shadow-price lifecycle
#[derive(Debug, Clone, PartialEq)]
pub struct BareCsp1dShadowPriceLifecycle {
    prices: Vec<BareCsp1dShadowPrice>,
    history: Vec<Vec<BareCsp1dShadowPrice>>,
    converged: bool,
    tolerance: f64,
}

impl BareCsp1dShadowPriceLifecycle {
    /// 创建生命周期 / Create a lifecycle
    pub fn new(tolerance: f64) -> Self {
        Self {
            prices: Vec::new(),
            history: Vec::new(),
            converged: false,
            tolerance,
        }
    }

    /// 初始化产品并清空历史 / Initialize products and clear history
    pub fn initialize(&mut self, products: Vec<String>) {
        self.prices.clear();
        for product in products {
            self.set(product, 0.0);
        }
        self.history.clear();
        self.converged = false;
    }

    /// 写入单个价格但不记录迭代 / Set one price without recording an iteration
    pub fn set(&mut self, product: String, price: f64) {
        if let Some(entry) = self
            .prices
            .iter_mut()
            .find(|entry| entry.product == product)
        {
            entry.price = price;
        } else {
            self.prices.push(BareCsp1dShadowPrice { product, price });
        }
    }

    /// 批量写入价格但不记录迭代 / Update prices without recording an iteration
    pub fn update_prices(&mut self, prices: Vec<(String, f64)>) {
        for (product, price) in prices {
            self.set(product, price);
        }
    }

    /// 记录一次迭代并更新价格 / Record one iteration and update prices
    pub fn record_update(&mut self, prices: Vec<(String, f64)>) {
        self.history.push(self.prices.clone());
        self.update_prices(prices);
        self.check_convergence();
    }

    /// 清空价格但不重置历史 / Clear prices without resetting history
    pub fn clear_prices(&mut self) {
        self.prices.clear();
    }

    /// 获取价格，缺失时为零 / Get a price, defaulting to zero
    pub fn get(&self, product: &str) -> f64 {
        self.prices
            .iter()
            .find(|entry| entry.product == product)
            .map_or(0.0, |entry| entry.price)
    }

    /// 是否包含产品 / Whether a product is present
    pub fn contains(&self, product: &str) -> bool {
        self.prices.iter().any(|entry| entry.product == product)
    }

    /// 当前价格数量 / Current price count
    pub fn price_count(&self) -> usize {
        self.prices.len()
    }

    /// 返回有序价格快照 / Return an ordered price snapshot
    pub fn prices(&self) -> &[BareCsp1dShadowPrice] {
        &self.prices
    }

    /// 是否已收敛 / Whether the lifecycle has converged
    pub fn converged(&self) -> bool {
        self.converged
    }

    /// 历史迭代次数 / Historical iteration count
    pub fn iteration(&self) -> usize {
        self.history.len()
    }

    fn check_convergence(&mut self) {
        if self.history.len() < 2 {
            return;
        }
        let previous = &self.history[self.history.len() - 1];
        let mut max_difference = 0.0_f64;
        for current in &self.prices {
            let old_value = previous
                .iter()
                .find(|entry| entry.product == current.product)
                .map_or(0.0, |entry| entry.price);
            let difference = (current.price - old_value).abs();
            // Python ``max(0.0, NaN)`` retains the first argument; NaN therefore
            // does not replace an existing finite maximum.
            if difference > max_difference {
                max_difference = difference;
            }
        }
        self.converged = max_difference < self.tolerance;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn initialize_preserves_first_product_order_and_resets_history() {
        let mut lifecycle = BareCsp1dShadowPriceLifecycle::new(1e-6);
        lifecycle.initialize(vec!["b".into(), "a".into(), "b".into()]);
        assert_eq!(
            lifecycle
                .prices()
                .iter()
                .map(|entry| entry.product.as_str())
                .collect::<Vec<_>>(),
            vec!["b", "a"]
        );
        assert_eq!(lifecycle.iteration(), 0);
        assert!(!lifecycle.converged());
    }

    #[test]
    fn updates_use_previous_snapshot_and_convergence_uses_strict_tolerance() {
        let mut lifecycle = BareCsp1dShadowPriceLifecycle::new(0.1);
        lifecycle.initialize(vec!["a".into()]);
        lifecycle.record_update(vec![("a".into(), 1.0)]);
        assert!(!lifecycle.converged());
        lifecycle.record_update(vec![("a".into(), 1.1)]);
        assert!(!lifecycle.converged());
        lifecycle.record_update(vec![("a".into(), 1.100_01)]);
        assert!(lifecycle.converged());
        assert_eq!(lifecycle.iteration(), 3);
    }

    #[test]
    fn new_products_append_their_keys_and_use_zero_for_an_absent_history() {
        let mut lifecycle = BareCsp1dShadowPriceLifecycle::new(0.5);
        lifecycle.initialize(vec!["a".into()]);
        lifecycle.record_update(vec![("b".into(), 0.1)]);
        lifecycle.record_update(vec![("b".into(), 0.2)]);
        assert_eq!(
            lifecycle
                .prices()
                .iter()
                .map(|entry| entry.product.as_str())
                .collect::<Vec<_>>(),
            vec!["a", "b"]
        );
        assert!(lifecycle.converged());
    }

    #[test]
    fn nan_differences_and_negative_tolerances_match_python_max_semantics() {
        let mut with_nan = BareCsp1dShadowPriceLifecycle::new(0.1);
        with_nan.initialize(vec!["a".into()]);
        with_nan.record_update(vec![("a".into(), 1.0)]);
        with_nan.record_update(vec![("a".into(), f64::NAN)]);
        assert!(with_nan.converged());

        let mut negative = BareCsp1dShadowPriceLifecycle::new(-0.1);
        negative.initialize(vec!["a".into()]);
        negative.record_update(vec![("a".into(), 1.0)]);
        negative.record_update(vec![("a".into(), 1.0)]);
        assert!(!negative.converged());
    }
}
