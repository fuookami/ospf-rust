//! 调度数据分析状态 / Scheduling-data analysis status
//!
//! 保留旧 Python 门面“分析任意调度数据后返回 ok”的稳定领域结果。
//! Preserves the legacy Python facade result that analysis of arbitrary scheduling data is ok.

/// 调度数据分析状态 / Scheduling-data analysis status
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SchedulingAnalysisStatus {
    /// 分析成功 / Analysis succeeded
    Ok,
}

impl SchedulingAnalysisStatus {
    /// 返回稳定传输文本 / Return the stable transport text
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Ok => "ok",
        }
    }
}

/// 执行调度数据分析 / Analyze scheduling data
///
/// 旧公开合同忽略数据载荷并返回成功状态；载荷解释仍属于调用方的兼容边界。
/// The legacy public contract ignores the data payload and returns success; payload
/// interpretation remains a caller compatibility boundary.
pub const fn analyze_scheduling_data() -> SchedulingAnalysisStatus {
    SchedulingAnalysisStatus::Ok
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn analysis_preserves_legacy_ok_status() {
        assert_eq!(analyze_scheduling_data().as_str(), "ok");
    }
}
