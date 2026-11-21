//! BPP2D 领域错误 / BPP2D domain errors

use ospf_rust_base::error;
use ospf_rust_base::error::{Error, ErrorCode, ErrorPosition, WithErrorPosition};
use ospf_rust_base::error_type;
use std::fmt::{Debug, Display, Formatter};

/// 结构化 BPP2D 校验类别 / Structured BPP2D validation category
///
/// 类别是跨领域调用方可依赖的稳定诊断身份；展示消息仅用于人或日志阅读。
/// The category is the stable diagnostic identity relied on by cross-domain callers;
/// display text is only for people and logs.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Bpp2dValidationKind {
    /// 通用输入校验 / General input validation
    InvalidInput,
    /// 放置位置越出板材 / Placement falls outside the sheet
    BoundaryViolated,
    /// 使用了物品不允许的旋转 / Placement uses a disallowed rotation
    RotationNotAllowed,
    /// 两个放置发生重叠或刀缝不足 / Placements overlap or have insufficient kerf
    OverlapDetected,
}

// BPP2D 校验错误 / BPP2D validation error
error_type!(
    #[derive(Clone, Debug)]
    pub struct Bpp2dValidationError {
        /// 稳定校验类别 / Stable validation category
        pub kind: Bpp2dValidationKind,
        /// 错误详情 / Error detail
        pub detail: Option<String>,
    }
);

impl Display for Bpp2dValidationError {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        match &self.detail {
            Some(detail) => write!(f, "BPP2D 校验错误: {}", detail),
            None => write!(f, "BPP2D 校验错误。"),
        }
    }
}

impl Error for Bpp2dValidationError {
    fn code(&self) -> ErrorCode {
        ErrorCode::IllegalArgument
    }

    fn msg(&self) -> String {
        format!("{}", self)
    }

    fn as_any(&self) -> Option<&(dyn std::any::Any + Send + Sync)> {
        Some(self)
    }
}

// BPP2D 求解错误 / BPP2D solving error
error_type!(
    #[derive(Clone, Debug)]
    pub struct Bpp2dSolvingError {
        /// 错误详情 / Error detail
        pub detail: Option<String>,
    }
);

impl Display for Bpp2dSolvingError {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        match &self.detail {
            Some(detail) => write!(f, "BPP2D 求解错误: {}", detail),
            None => write!(f, "BPP2D 求解错误。"),
        }
    }
}

impl Error for Bpp2dSolvingError {
    fn code(&self) -> ErrorCode {
        ErrorCode::OREngineSolvingException
    }

    fn msg(&self) -> String {
        format!("{}", self)
    }
}

// BPP2D 能力错误 / BPP2D capability error
error_type!(
    #[derive(Clone, Debug)]
    pub struct Bpp2dCapabilityError {
        /// 错误详情 / Error detail
        pub detail: Option<String>,
    }
);

impl Display for Bpp2dCapabilityError {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        match &self.detail {
            Some(detail) => write!(f, "BPP2D 能力错误: {}", detail),
            None => write!(f, "BPP2D 能力错误。"),
        }
    }
}

impl Error for Bpp2dCapabilityError {
    fn code(&self) -> ErrorCode {
        ErrorCode::ApplicationError
    }

    fn msg(&self) -> String {
        format!("{}", self)
    }
}

// BPP2D 内部错误 / BPP2D internal error
error_type!(
    #[derive(Clone, Debug)]
    pub struct Bpp2dInternalError {
        /// 错误详情 / Error detail
        pub detail: Option<String>,
    }
);

impl Display for Bpp2dInternalError {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        match &self.detail {
            Some(detail) => write!(f, "BPP2D 内部错误: {}", detail),
            None => write!(f, "BPP2D 内部错误。"),
        }
    }
}

impl Error for Bpp2dInternalError {
    fn code(&self) -> ErrorCode {
        ErrorCode::ApplicationError
    }

    fn msg(&self) -> String {
        format!("{}", self)
    }
}

/// 构造校验错误 / Build a validation error
pub fn validation_error(detail: impl Into<String>) -> Box<dyn Error> {
    typed_validation_error(Bpp2dValidationKind::InvalidInput, detail)
}

/// 构造带稳定类别的校验错误 / Build a validation error with a stable category
pub fn typed_validation_error(
    kind: Bpp2dValidationKind,
    detail: impl Into<String>,
) -> Box<dyn Error> {
    Box::new(error!(Bpp2dValidationError {
        kind: kind,
        detail: Some(detail.into())
    }))
}

/// 构造求解错误 / Build a solving error
pub fn solving_error(detail: impl Into<String>) -> Box<dyn Error> {
    Box::new(error!(Bpp2dSolvingError {
        detail: Some(detail.into())
    }))
}

/// 构造能力错误 / Build a capability error
pub fn capability_error(detail: impl Into<String>) -> Box<dyn Error> {
    Box::new(error!(Bpp2dCapabilityError {
        detail: Some(detail.into())
    }))
}

/// 构造内部错误 / Build an internal error
pub fn internal_error(detail: impl Into<String>) -> Box<dyn Error> {
    Box::new(error!(Bpp2dInternalError {
        detail: Some(detail.into())
    }))
}

/// BPP2D 结果类型 / BPP2D result type
pub type Bpp2dResult<T> = ospf_rust_base::error::Ret<T>;
