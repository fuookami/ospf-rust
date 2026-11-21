//! Python 兼容的 CSP1D 解增强状态 / Python-compatible CSP1D solution-enrichment state
//!
//! 本模块只持有 KPI、trace 与 render 快照，不解释 render 值的业务类型。
//! This module owns only KPI, trace, and render snapshots; it does not interpret
//! the business type of render values.

/// 解增强快照 / Solution-enrichment snapshot
#[derive(Debug, Clone, PartialEq)]
pub struct BareCsp1dEnrichmentSnapshot<RenderValue> {
    /// 按首次写入顺序排列的 KPI / KPIs in first-write order
    pub kpis: Vec<(String, f64)>,
    /// 按追加顺序排列的 trace / Traces in append order
    pub traces: Vec<String>,
    /// 按首次写入顺序排列的 render 数据 / Render data in first-write order
    pub render_data: Vec<(String, RenderValue)>,
}

/// 唯一的可变解增强状态 / Sole mutable solution-enrichment state
#[derive(Debug, Clone, PartialEq)]
pub struct BareCsp1dSolutionEnrichmentState<RenderValue> {
    kpis: Vec<(String, f64)>,
    traces: Vec<String>,
    render_data: Vec<(String, RenderValue)>,
}

impl<RenderValue> Default for BareCsp1dSolutionEnrichmentState<RenderValue> {
    fn default() -> Self {
        Self {
            kpis: Vec::new(),
            traces: Vec::new(),
            render_data: Vec::new(),
        }
    }
}

impl<RenderValue> BareCsp1dSolutionEnrichmentState<RenderValue> {
    /// 写入 KPI；重复键覆盖值并保留首次写入位置。 /
    /// Write a KPI; duplicate keys overwrite the value and keep the first-write position.
    pub fn add_kpi(&mut self, name: String, value: f64) {
        if let Some((_, current)) = self.kpis.iter_mut().find(|(key, _)| key == &name) {
            *current = value;
        } else {
            self.kpis.push((name, value));
        }
    }

    /// 追加 trace / Append a trace
    pub fn add_trace(&mut self, message: String) {
        self.traces.push(message);
    }

    /// 写入 render 数据；重复键覆盖值并保留首次写入位置。 /
    /// Write render data; duplicate keys overwrite the value and keep the first-write position.
    pub fn set_render_data(&mut self, key: String, value: RenderValue) {
        if let Some((_, current)) = self
            .render_data
            .iter_mut()
            .find(|(current_key, _)| current_key == &key)
        {
            *current = value;
        } else {
            self.render_data.push((key, value));
        }
    }

    /// 清空全部增强数据 / Clear all enrichment data
    pub fn clear(&mut self) {
        self.kpis.clear();
        self.traces.clear();
        self.render_data.clear();
    }

    /// KPI 快照引用 / KPI snapshot reference
    pub fn kpis(&self) -> &[(String, f64)] {
        &self.kpis
    }

    /// trace 快照引用 / Trace snapshot reference
    pub fn traces(&self) -> &[String] {
        &self.traces
    }

    /// render 快照引用 / Render-snapshot reference
    pub fn render_data(&self) -> &[(String, RenderValue)] {
        &self.render_data
    }

    /// KPI 键序列 / KPI key sequence
    pub fn kpi_keys(&self) -> Vec<String> {
        self.kpis.iter().map(|(key, _)| key.clone()).collect()
    }

    /// render 键序列 / Render-key sequence
    pub fn render_keys(&self) -> Vec<String> {
        self.render_data
            .iter()
            .map(|(key, _)| key.clone())
            .collect()
    }
}

impl<RenderValue: Clone> BareCsp1dSolutionEnrichmentState<RenderValue> {
    /// 返回独立快照 / Return a detached snapshot
    pub fn snapshot(&self) -> BareCsp1dEnrichmentSnapshot<RenderValue> {
        BareCsp1dEnrichmentSnapshot {
            kpis: self.kpis.clone(),
            traces: self.traces.clone(),
            render_data: self.render_data.clone(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::BareCsp1dSolutionEnrichmentState;

    #[test]
    fn overwrites_keep_first_write_order_and_traces_append() {
        let mut state = BareCsp1dSolutionEnrichmentState::default();
        state.add_kpi("first".into(), 1.0);
        state.add_kpi("second".into(), 2.0);
        state.add_kpi("first".into(), 3.0);
        state.add_trace("one".into());
        state.add_trace("two".into());
        state.set_render_data("color".into(), "red");
        state.set_render_data("shape".into(), "square");
        state.set_render_data("color".into(), "blue");

        let snapshot = state.snapshot();
        assert_eq!(
            snapshot.kpis,
            vec![("first".into(), 3.0), ("second".into(), 2.0),]
        );
        assert_eq!(snapshot.traces, vec!["one", "two"]);
        assert_eq!(
            snapshot.render_data,
            vec![("color".into(), "blue"), ("shape".into(), "square"),]
        );
    }

    #[test]
    fn clear_removes_every_enrichment_family() {
        let mut state = BareCsp1dSolutionEnrichmentState::default();
        state.add_kpi("k".into(), 1.0);
        state.add_trace("trace".into());
        state.set_render_data("key".into(), 7);

        state.clear();

        let snapshot = state.snapshot();
        assert!(snapshot.kpis.is_empty());
        assert!(snapshot.traces.is_empty());
        assert!(snapshot.render_data.is_empty());
    }
}
