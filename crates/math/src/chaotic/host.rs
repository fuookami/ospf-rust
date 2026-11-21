//! 宿主数值协议上的混沌系统公式。
//! Chaotic-system formulas over host numeric protocols.
//!
//! 本模块持有混沌系统的参数映射、公式结构和迭代语义；具体数值对象由
//! [`HostChaoticRuntime`] 按宿主运算协议处理。
//! This module owns parameter mappings, formula structure, and iteration semantics. Concrete
//! numeric values are handled by [`HostChaoticRuntime`] through host operations.

use std::fmt;

/// 混沌系统状态在宿主侧的输入形态。
/// Host-side input shape of a chaotic state.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HostChaoticStateKind {
    /// 状态作为一个标量根值传入。
    /// State is passed as one scalar root value.
    Scalar,
    /// 状态按独立位置参数传入。
    /// State values are passed as separate positional arguments.
    Separate,
    /// 状态作为一个元组或可解包序列传入。
    /// State is passed as one tuple or unpackable sequence.
    Tuple,
    /// 状态作为一个向量根对象传入，同时提供其分量视图。
    /// State is passed as one vector root together with component views.
    Vector,
}

/// 混沌系统迭代的公开返回形态。
/// Public return shape of chaotic-system iteration.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HostChaoticIterationOutput {
    /// 只返回终值。
    /// Return only the terminal state.
    Terminal,
    /// 返回初值和每一步状态。
    /// Return the initial state and every step state.
    StatesWithInitial,
}

/// 可由宿主数值协议执行的混沌系统。
/// Chaotic system executable through a host numeric protocol.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HostChaoticSystem {
    AizawaAttractor,
    AnishchenkoAstakhovAttractor,
    AnishchenkoAstakhovAttractorDecay,
    ArneodoAttractor,
    ArnoldsCatMap,
    BakersMap,
    BiologyChaoticModel,
    BogdanovMap,
    BoualiAttractor,
    Brusselator,
    BurkeShawAttractor,
    CapacitanceEquation,
    ChenCelikovskyAttractor,
    ChenLeeAttractor,
    ChenSystem,
    ChuasCircuit,
    ChuaCircuit,
    ChuaAttractor,
    ChuaAttractorNonlinearity,
    CircuitChaotic,
    ComplexQuadraticPolynomial,
    ComplexQuadraticPolynomialComplex,
    ComplexSquaringMap,
    CoulletAttractor,
    CoupledLorenzAttractor,
    DadrasAttractor,
    DequanLiAttractor,
    DoublePendulumSystem,
    DuffingEquation,
    DuffingMap,
    FinanceAttractor,
    FourScrollHyperChaoticAttractor,
    FourWingAttractor,
    GenesioTesiAttractor,
    GingerbreadmanMap,
    HadleyAttractor,
    HalvorsenAttractor,
    HenonMap,
    HindmarshRoseModel,
    IkedaMap,
    IntervalExchangeTransformation,
    KaplanYorkeMap,
    KickedRotator,
    LiuChenAttractor,
    LorenzAttractor,
    LorenzMod1Attractor,
    LorenzMod2Attractor,
    Lorenz96Model,
    Lorenz84Model,
    LorenzSystem,
    LorenzStenfloAttractor,
    LotkaVolterraSystem,
    LoziMap,
    LuChenAttractor,
    LuChenSystem,
    MartinIterate,
    NBodySystem,
    NewtonIterate,
    NewtonLeipnikAttractor,
    NoseHooverAttractor,
    QiAttractor,
    QiChenAttractor,
    RabinovichFabrikantEquation,
    RayleighBenardAttractor,
    RosslerAttractor,
    RucklidgeAttractor,
    SakaryaAttractor,
    ShimizuMoriokaAttractor,
    SymplecticMap,
    ThomasAttractor,
    ThomasCyclicallySymmetricAttractor,
    ThreeScrollUnifiedChaoticSystem,
    TinkerbellMap,
    VanDerPolSystem,
    WangSunAttractor,
    WimolBanlueAttractor,
    YuWangAttractor,
    ZaslavskiiMap,
}

impl HostChaoticSystem {
    /// 按公共 Python 类名解析系统。
    /// Resolve a system by its public Python class name.
    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "AizawaAttractor" => Some(Self::AizawaAttractor),
            "AnishchenkoAstakhovAttractor" => Some(Self::AnishchenkoAstakhovAttractor),
            "AnishchenkoAstakhovAttractorDecay" => Some(Self::AnishchenkoAstakhovAttractorDecay),
            "ArneodoAttractor" => Some(Self::ArneodoAttractor),
            "ArnoldsCatMap" => Some(Self::ArnoldsCatMap),
            "BakersMap" => Some(Self::BakersMap),
            "BiologyChaoticModel" => Some(Self::BiologyChaoticModel),
            "BogdanovMap" => Some(Self::BogdanovMap),
            "BoualiAttractor" => Some(Self::BoualiAttractor),
            "Brusselator" => Some(Self::Brusselator),
            "BurkeShawAttractor" => Some(Self::BurkeShawAttractor),
            "CapacitanceEquation" => Some(Self::CapacitanceEquation),
            "ChenCelikovskyAttractor" => Some(Self::ChenCelikovskyAttractor),
            "ChenLeeAttractor" => Some(Self::ChenLeeAttractor),
            "ChenSystem" => Some(Self::ChenSystem),
            "ChuasCircuit" => Some(Self::ChuasCircuit),
            "ChuaCircuit" => Some(Self::ChuaCircuit),
            "ChuaAttractor" => Some(Self::ChuaAttractor),
            "ChuaAttractorNonlinearity" => Some(Self::ChuaAttractorNonlinearity),
            "CircuitChaotic" => Some(Self::CircuitChaotic),
            "ComplexQuadraticPolynomial" => Some(Self::ComplexQuadraticPolynomial),
            "ComplexQuadraticPolynomialComplex" => Some(Self::ComplexQuadraticPolynomialComplex),
            "ComplexSquaringMap" => Some(Self::ComplexSquaringMap),
            "CoulletAttractor" => Some(Self::CoulletAttractor),
            "CoupledLorenzAttractor" => Some(Self::CoupledLorenzAttractor),
            "DadrasAttractor" => Some(Self::DadrasAttractor),
            "DequanLiAttractor" => Some(Self::DequanLiAttractor),
            "DoublePendulumSystem" => Some(Self::DoublePendulumSystem),
            "DuffingEquation" => Some(Self::DuffingEquation),
            "DuffingMap" => Some(Self::DuffingMap),
            "FinanceAttractor" => Some(Self::FinanceAttractor),
            "FourScrollHyperChaoticAttractor" => Some(Self::FourScrollHyperChaoticAttractor),
            "FourWingAttractor" => Some(Self::FourWingAttractor),
            "GenesioTesiAttractor" => Some(Self::GenesioTesiAttractor),
            "GingerbreadmanMap" => Some(Self::GingerbreadmanMap),
            "HadleyAttractor" => Some(Self::HadleyAttractor),
            "HalvorsenAttractor" => Some(Self::HalvorsenAttractor),
            "HenonMap" => Some(Self::HenonMap),
            "HindmarshRoseModel" => Some(Self::HindmarshRoseModel),
            "IkedaMap" => Some(Self::IkedaMap),
            "IntervalExchangeTransformation" => Some(Self::IntervalExchangeTransformation),
            "KaplanYorkeMap" => Some(Self::KaplanYorkeMap),
            "KickedRotator" => Some(Self::KickedRotator),
            "LiuChenAttractor" => Some(Self::LiuChenAttractor),
            "LorenzAttractor" => Some(Self::LorenzAttractor),
            "LorenzMod1Attractor" => Some(Self::LorenzMod1Attractor),
            "LorenzMod2Attractor" => Some(Self::LorenzMod2Attractor),
            "Lorenz96Model" => Some(Self::Lorenz96Model),
            "Lorenz84Model" => Some(Self::Lorenz84Model),
            "LorenzSystem" => Some(Self::LorenzSystem),
            "LorenzStenfloAttractor" => Some(Self::LorenzStenfloAttractor),
            "LotkaVolterraSystem" => Some(Self::LotkaVolterraSystem),
            "LoziMap" => Some(Self::LoziMap),
            "LuChenAttractor" => Some(Self::LuChenAttractor),
            "LuChenSystem" => Some(Self::LuChenSystem),
            "MartinIterate" => Some(Self::MartinIterate),
            "NBodySystem" => Some(Self::NBodySystem),
            "NewtonIterate" => Some(Self::NewtonIterate),
            "NewtonLeipnikAttractor" => Some(Self::NewtonLeipnikAttractor),
            "NoseHooverAttractor" => Some(Self::NoseHooverAttractor),
            "QiAttractor" => Some(Self::QiAttractor),
            "QiChenAttractor" => Some(Self::QiChenAttractor),
            "RabinovichFabrikantEquation" => Some(Self::RabinovichFabrikantEquation),
            "RayleighBenardAttractor" => Some(Self::RayleighBenardAttractor),
            "RosslerAttractor" => Some(Self::RosslerAttractor),
            "RucklidgeAttractor" => Some(Self::RucklidgeAttractor),
            "SakaryaAttractor" => Some(Self::SakaryaAttractor),
            "ShimizuMoriokaAttractor" => Some(Self::ShimizuMoriokaAttractor),
            "SymplecticMap" => Some(Self::SymplecticMap),
            "ThomasAttractor" => Some(Self::ThomasAttractor),
            "ThomasCyclicallySymmetricAttractor" => Some(Self::ThomasCyclicallySymmetricAttractor),
            "ThreeScrollUnifiedChaoticSystem" => Some(Self::ThreeScrollUnifiedChaoticSystem),
            "TinkerbellMap" => Some(Self::TinkerbellMap),
            "VanDerPolSystem" => Some(Self::VanDerPolSystem),
            "WangSunAttractor" => Some(Self::WangSunAttractor),
            "WimolBanlueAttractor" => Some(Self::WimolBanlueAttractor),
            "YuWangAttractor" => Some(Self::YuWangAttractor),
            "ZaslavskiiMap" => Some(Self::ZaslavskiiMap),
            _ => None,
        }
    }

    /// 返回参数个数。
    /// Return the parameter count.
    pub const fn parameter_count(self) -> usize {
        match self {
            Self::AizawaAttractor
            | Self::FourScrollHyperChaoticAttractor
            | Self::DequanLiAttractor => 7,
            Self::DadrasAttractor => 6,
            Self::ArnoldsCatMap => 4,
            Self::BakersMap
            | Self::ComplexSquaringMap
            | Self::IkedaMap
            | Self::KaplanYorkeMap
            | Self::KickedRotator
            | Self::MartinIterate
            | Self::SymplecticMap => 1,
            Self::AnishchenkoAstakhovAttractorDecay => 0,
            Self::NoseHooverAttractor => 1,
            Self::AnishchenkoAstakhovAttractor
            | Self::BiologyChaoticModel
            | Self::CapacitanceEquation
            | Self::ChuaAttractorNonlinearity
            | Self::ThomasCyclicallySymmetricAttractor
            | Self::WimolBanlueAttractor => 2,
            Self::BogdanovMap | Self::Brusselator => 3,
            Self::ArneodoAttractor => 3,
            Self::ChuasCircuit => 6,
            Self::CircuitChaotic | Self::DoublePendulumSystem => 6,
            Self::ComplexQuadraticPolynomial | Self::ComplexQuadraticPolynomialComplex => 2,
            Self::CoupledLorenzAttractor => 5,
            Self::GingerbreadmanMap => 0,
            Self::IntervalExchangeTransformation | Self::NewtonIterate => 2,
            Self::ZaslavskiiMap => 3,
            Self::ThreeScrollUnifiedChaoticSystem => 5,
            Self::ChuaAttractor
            | Self::CoulletAttractor
            | Self::FourWingAttractor
            | Self::LiuChenAttractor
            | Self::LorenzMod1Attractor
            | Self::LorenzMod2Attractor
            | Self::WangSunAttractor => 5,
            Self::HadleyAttractor
            | Self::LorenzAttractor
            | Self::LuChenAttractor
            | Self::LuChenSystem
            | Self::QiAttractor
            | Self::QiChenAttractor
            | Self::RayleighBenardAttractor
            | Self::YuWangAttractor => 4,
            Self::BoualiAttractor
            | Self::BurkeShawAttractor
            | Self::NewtonLeipnikAttractor
            | Self::RabinovichFabrikantEquation
            | Self::RucklidgeAttractor
            | Self::SakaryaAttractor
            | Self::ShimizuMoriokaAttractor => 3,
            Self::ChenCelikovskyAttractor
            | Self::ChenLeeAttractor
            | Self::ChenSystem
            | Self::FinanceAttractor
            | Self::GenesioTesiAttractor
            | Self::LorenzSystem
            | Self::RosslerAttractor
            | Self::TinkerbellMap => 4,
            Self::ChuaCircuit
            | Self::Lorenz84Model
            | Self::LorenzStenfloAttractor
            | Self::LotkaVolterraSystem => 5,
            Self::DuffingEquation => 6,
            Self::HindmarshRoseModel => 9,
            Self::Lorenz96Model => 3,
            Self::NBodySystem => 4,
            Self::DuffingMap
            | Self::HalvorsenAttractor
            | Self::HenonMap
            | Self::LoziMap
            | Self::ThomasAttractor
            | Self::VanDerPolSystem => 2,
        }
    }

    /// 返回所需状态维度。
    /// Return the required state dimension.
    pub const fn state_dimension(self) -> usize {
        match self {
            Self::BiologyChaoticModel
            | Self::CapacitanceEquation
            | Self::AnishchenkoAstakhovAttractorDecay
            | Self::ChuaAttractorNonlinearity
            | Self::BakersMap
            | Self::ComplexQuadraticPolynomial
            | Self::ComplexSquaringMap
            | Self::IntervalExchangeTransformation
            | Self::MartinIterate
            | Self::NewtonIterate => 1,
            Self::ArnoldsCatMap
            | Self::BogdanovMap
            | Self::Brusselator
            | Self::ComplexQuadraticPolynomialComplex
            | Self::IkedaMap
            | Self::KaplanYorkeMap
            | Self::KickedRotator
            | Self::LoziMap
            | Self::SymplecticMap
            | Self::VanDerPolSystem
            | Self::ZaslavskiiMap => 2,
            Self::GingerbreadmanMap => 2,
            Self::FourScrollHyperChaoticAttractor => 4,
            Self::ThomasAttractor | Self::ThreeScrollUnifiedChaoticSystem => 3,
            Self::CircuitChaotic => 3,
            Self::CoupledLorenzAttractor => 6,
            Self::DoublePendulumSystem => 4,
            Self::LorenzStenfloAttractor => 4,
            Self::DuffingMap | Self::HenonMap | Self::LotkaVolterraSystem | Self::TinkerbellMap => {
                2
            }
            Self::Lorenz96Model | Self::NBodySystem => 0,
            _ => 3,
        }
    }

    /// 返回状态输入形态。
    /// Return the state input shape.
    pub const fn state_kind(self) -> HostChaoticStateKind {
        match self {
            Self::AizawaAttractor
            | Self::AnishchenkoAstakhovAttractor
            | Self::ArneodoAttractor
            | Self::ArnoldsCatMap
            | Self::ChuaAttractor
            | Self::BogdanovMap
            | Self::Brusselator
            | Self::ChuasCircuit
            | Self::CircuitChaotic => HostChaoticStateKind::Vector,
            Self::BakersMap
            | Self::AnishchenkoAstakhovAttractorDecay
            | Self::BiologyChaoticModel
            | Self::CapacitanceEquation
            | Self::ChuaAttractorNonlinearity
            | Self::ComplexQuadraticPolynomial
            | Self::ComplexSquaringMap
            | Self::IntervalExchangeTransformation
            | Self::MartinIterate
            | Self::NewtonIterate => HostChaoticStateKind::Scalar,
            Self::BoualiAttractor
            | Self::BurkeShawAttractor
            | Self::ChenCelikovskyAttractor
            | Self::ChenLeeAttractor
            | Self::ChenSystem
            | Self::ChuaCircuit => HostChaoticStateKind::Vector,
            Self::Lorenz84Model
            | Self::LorenzSystem
            | Self::LorenzStenfloAttractor
            | Self::Lorenz96Model
            | Self::LotkaVolterraSystem
            | Self::NBodySystem
            | Self::NewtonLeipnikAttractor
            | Self::LiuChenAttractor
            | Self::LorenzAttractor
            | Self::LorenzMod1Attractor
            | Self::LorenzMod2Attractor
            | Self::LuChenAttractor
            | Self::LuChenSystem
            | Self::NoseHooverAttractor
            | Self::QiAttractor => HostChaoticStateKind::Tuple,
            Self::GingerbreadmanMap
            | Self::IkedaMap
            | Self::SymplecticMap
            | Self::ThreeScrollUnifiedChaoticSystem
            | Self::CoupledLorenzAttractor
            | Self::DoublePendulumSystem
            | Self::ComplexQuadraticPolynomialComplex
            | Self::ThomasAttractor
            | Self::VanDerPolSystem
            | Self::ZaslavskiiMap => HostChaoticStateKind::Separate,
            Self::KaplanYorkeMap | Self::KickedRotator | Self::LoziMap => {
                HostChaoticStateKind::Tuple
            }
            _ => HostChaoticStateKind::Separate,
        }
    }

    /// 返回迭代结果形态。
    /// Return the iteration-result shape.
    pub const fn iteration_output(self) -> HostChaoticIterationOutput {
        match self {
            Self::AizawaAttractor
            | Self::AnishchenkoAstakhovAttractor
            | Self::ArneodoAttractor
            | Self::ArnoldsCatMap
            | Self::BakersMap
            | Self::BiologyChaoticModel
            | Self::BogdanovMap
            | Self::Brusselator
            | Self::CapacitanceEquation
            | Self::ChuaAttractor
            | Self::ChuasCircuit
            | Self::CircuitChaotic
            | Self::ComplexQuadraticPolynomial
            | Self::ComplexQuadraticPolynomialComplex => {
                HostChaoticIterationOutput::StatesWithInitial
            }
            Self::BoualiAttractor
            | Self::BurkeShawAttractor
            | Self::ChenCelikovskyAttractor
            | Self::ChenLeeAttractor
            | Self::ChenSystem
            | Self::ChuaCircuit => HostChaoticIterationOutput::StatesWithInitial,
            _ => HostChaoticIterationOutput::Terminal,
        }
    }

    /// 返回状态维度是否由参数或当前序列动态决定。
    /// Whether the state dimension is determined dynamically by parameters or the current sequence.
    pub const fn has_dynamic_state(self) -> bool {
        matches!(self, Self::Lorenz96Model | Self::NBodySystem)
    }
}

/// 一次公式求值的宿主输入。
/// Host inputs for one formula evaluation.
#[derive(Debug)]
pub struct HostChaoticInputs<'a, V> {
    /// 按公共类字段顺序排列的参数。
    /// Parameters in public field order.
    pub params: &'a [V],
    /// 向量形态的原始状态根。
    /// Original state root for vector-shaped input.
    pub state_root: Option<&'a V>,
    /// 状态分量视图。
    /// State component views.
    pub state: &'a [V],
}

/// 宿主混沌公式执行错误。
/// Error raised while executing a host chaotic formula.
#[derive(Debug, PartialEq)]
pub enum HostChaoticError<E> {
    /// 系统、参数或状态合同无效。
    /// Invalid system, parameter, or state contract.
    Invalid(String),
    /// 宿主数值运算失败。
    /// Host numeric operation failed.
    Host(E),
}

impl<E: fmt::Display> fmt::Display for HostChaoticError<E> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Invalid(message) => formatter.write_str(message),
            Self::Host(error) => error.fmt(formatter),
        }
    }
}

/// 宿主混沌数值协议。
/// Host numeric protocol for chaotic systems.
///
/// 实现方直接执行宿主运算符、函数和容器构造，因此自定义数值对象、NumPy dtype、
/// 异常和对象身份仍由宿主保留。
/// Implementors perform host operators, functions, and container construction directly, so custom
/// numeric objects, NumPy dtypes, exceptions, and identity remain host-owned.
pub trait HostChaoticRuntime {
    /// 宿主值或值句柄。
    /// Host value or value handle.
    type Value: Clone;

    /// 宿主运算错误。
    /// Host operation error.
    type Error;

    fn float(&mut self, value: f64) -> Result<Self::Value, Self::Error>;

    fn integer(&mut self, value: i64) -> Result<Self::Value, Self::Error>;

    /// 按宿主整数索引协议取得循环维度。/ Resolve a loop dimension through the host index protocol.
    fn index(&mut self, value: &Self::Value) -> Result<i128, Self::Error>;

    fn add(&mut self, left: &Self::Value, right: &Self::Value) -> Result<Self::Value, Self::Error>;

    fn subtract(
        &mut self,
        left: &Self::Value,
        right: &Self::Value,
    ) -> Result<Self::Value, Self::Error>;

    fn multiply(
        &mut self,
        left: &Self::Value,
        right: &Self::Value,
    ) -> Result<Self::Value, Self::Error>;

    fn divide(
        &mut self,
        left: &Self::Value,
        right: &Self::Value,
    ) -> Result<Self::Value, Self::Error>;

    fn remainder(
        &mut self,
        left: &Self::Value,
        right: &Self::Value,
    ) -> Result<Self::Value, Self::Error>;

    fn power(
        &mut self,
        left: &Self::Value,
        right: &Self::Value,
    ) -> Result<Self::Value, Self::Error>;

    fn negate(&mut self, value: &Self::Value) -> Result<Self::Value, Self::Error>;

    fn absolute(&mut self, value: &Self::Value) -> Result<Self::Value, Self::Error>;

    fn less_than(&mut self, left: &Self::Value, right: &Self::Value) -> Result<bool, Self::Error>;

    fn less_equal(&mut self, left: &Self::Value, right: &Self::Value) -> Result<bool, Self::Error>;

    fn greater_than(
        &mut self,
        left: &Self::Value,
        right: &Self::Value,
    ) -> Result<bool, Self::Error>;

    fn length(&mut self, value: &Self::Value) -> Result<usize, Self::Error>;

    fn item(&mut self, value: &Self::Value, index: i128) -> Result<Self::Value, Self::Error>;

    fn cosine(&mut self, value: &Self::Value) -> Result<Self::Value, Self::Error>;

    fn sine(&mut self, value: &Self::Value) -> Result<Self::Value, Self::Error>;

    fn exponential(&mut self, value: &Self::Value) -> Result<Self::Value, Self::Error>;

    fn square_root(&mut self, value: &Self::Value) -> Result<Self::Value, Self::Error>;

    fn hyperbolic_tangent(&mut self, value: &Self::Value) -> Result<Self::Value, Self::Error>;

    fn numpy_array(&mut self, values: Vec<Self::Value>) -> Result<Self::Value, Self::Error>;

    fn tuple(&mut self, values: Vec<Self::Value>) -> Result<Self::Value, Self::Error>;

    fn list(&mut self, values: Vec<Self::Value>) -> Result<Self::Value, Self::Error>;

    fn copy(&mut self, value: &Self::Value) -> Result<Self::Value, Self::Error>;

    /// 在长循环中让宿主检查取消或信号。
    /// Let the host check for cancellation or signals during long loops.
    fn checkpoint(&mut self) -> Result<(), Self::Error>;

    /// 调用宿主子类覆盖的领域辅助函数；没有覆盖时返回 `None`。
    /// Invoke a host subclass domain-helper override, or return `None` when absent.
    fn call_override(&mut self, _value: &Self::Value) -> Result<Option<Self::Value>, Self::Error> {
        Ok(None)
    }
}

/// 标量映射使用的宿主算术协议 / Host arithmetic protocol for scalar maps.
pub trait HostScalarArithmetic {
    /// 宿主值 / Host value.
    type Value;
    /// 宿主运算错误 / Host arithmetic error.
    type Error;

    /// 按宿主协议执行乘法 / Multiply using the host protocol.
    fn multiply(
        &mut self,
        left: &Self::Value,
        right: &Self::Value,
    ) -> Result<Self::Value, Self::Error>;

    /// 按宿主协议执行减法 / Subtract using the host protocol.
    fn subtract(
        &mut self,
        left: &Self::Value,
        right: &Self::Value,
    ) -> Result<Self::Value, Self::Error>;

    /// 按宿主协议执行取模 / Apply the host remainder protocol.
    fn remainder(
        &mut self,
        left: &Self::Value,
        right: &Self::Value,
    ) -> Result<Self::Value, Self::Error>;
}

/// 帐篷映射读取参数和最小值函数的宿主协议。
/// Host protocol for reading a tent-map parameter and minimum function.
pub trait HostTentArithmetic: HostScalarArithmetic {
    /// 读取映射参数 / Read the map parameter.
    fn parameter(&mut self, owner: &Self::Value) -> Result<Self::Value, Self::Error>;

    /// 读取当前最小值函数 / Resolve the current minimum function.
    fn minimum_function(&mut self) -> Result<Self::Value, Self::Error>;

    /// 调用已读取的最小值函数 / Call the resolved minimum function.
    fn minimum(
        &mut self,
        function: &Self::Value,
        left: &Self::Value,
        right: &Self::Value,
    ) -> Result<Self::Value, Self::Error>;
}

/// 标量映射访问宿主数学函数的协议 / Host protocol for scalar math functions.
pub trait HostMathArithmetic: HostScalarArithmetic {
    /// 按宿主协议执行加法 / Add using the host protocol.
    fn add(&mut self, left: &Self::Value, right: &Self::Value) -> Result<Self::Value, Self::Error>;

    /// 按宿主协议执行取负 / Negate using the host protocol.
    fn negate(&mut self, value: &Self::Value) -> Result<Self::Value, Self::Error>;

    /// 按宿主协议执行除法 / Divide using the host protocol.
    fn divide(
        &mut self,
        left: &Self::Value,
        right: &Self::Value,
    ) -> Result<Self::Value, Self::Error>;

    /// 读取全局名称 / Resolve a global name.
    fn global(&mut self, name: &str) -> Result<Self::Value, Self::Error>;

    /// 读取对象属性 / Read an object attribute.
    fn attribute(&mut self, owner: &Self::Value, name: &str) -> Result<Self::Value, Self::Error>;

    /// 调用一元函数 / Call a unary function.
    fn call(
        &mut self,
        function: &Self::Value,
        value: &Self::Value,
    ) -> Result<Self::Value, Self::Error>;
}

/// 保持宿主运算和临时值释放顺序的 Logistic 单步。
/// Execute a Logistic step with host arithmetic and temporary-value lifetimes preserved.
pub fn step_host_logistic<R: HostScalarArithmetic>(
    runtime: &mut R,
    rate: R::Value,
    value: &R::Value,
    one: &R::Value,
) -> Result<R::Value, R::Error> {
    let product = runtime.multiply(&rate, value);
    drop(rate);
    let product = product?;
    let difference = runtime.subtract(one, value)?;
    runtime.multiply(&product, &difference)
}

/// 保持宿主运算顺序的二进变换单步 / Execute a dyadic step in host operation order.
pub fn step_host_dyadic<R: HostScalarArithmetic>(
    runtime: &mut R,
    value: &R::Value,
    two: &R::Value,
    one: &R::Value,
) -> Result<R::Value, R::Error> {
    let product = runtime.multiply(two, value)?;
    runtime.remainder(&product, one)
}

/// 按宿主求值顺序执行帐篷映射 / Execute a tent step in host evaluation order.
pub fn step_host_tent<R: HostTentArithmetic>(
    runtime: &mut R,
    owner: &R::Value,
    value: &R::Value,
    one: &R::Value,
) -> Result<R::Value, R::Error> {
    let parameter = runtime.parameter(owner)?;
    let function = runtime.minimum_function()?;
    let difference = runtime.subtract(one, value)?;
    let minimum = runtime.minimum(&function, value, &difference);
    drop(difference);
    drop(function);
    let minimum = minimum?;
    let result = runtime.multiply(&parameter, &minimum);
    drop(minimum);
    drop(parameter);
    result
}

/// 按宿主求值顺序执行 Gauss 映射 / Execute a Gauss step in host evaluation order.
pub fn step_host_gauss<R: HostMathArithmetic>(
    runtime: &mut R,
    value: &R::Value,
    one: &R::Value,
) -> Result<R::Value, R::Error> {
    let inverse = runtime.divide(one, value)?;
    let math = runtime.global("math")?;
    let floor = runtime.attribute(&math, "floor");
    drop(math);
    let floor = floor?;
    let rounded = runtime.call(&floor, &inverse);
    drop(floor);
    let rounded = rounded?;
    let result = runtime.subtract(&inverse, &rounded);
    drop(rounded);
    drop(inverse);
    result
}

/// 按宿主求值顺序执行 Sinus 映射 / Execute a Sinus step in host evaluation order.
pub fn step_host_sinus<R: HostMathArithmetic>(
    runtime: &mut R,
    value: &R::Value,
) -> Result<R::Value, R::Error> {
    let math = runtime.global("math")?;
    let sine = runtime.attribute(&math, "sin");
    drop(math);
    let sine = sine?;
    let math = runtime.global("math")?;
    let pi = runtime.attribute(&math, "pi");
    drop(math);
    let pi = pi?;
    let product = runtime.multiply(&pi, value);
    drop(pi);
    let product = product?;
    let result = runtime.call(&sine, &product);
    drop(product);
    drop(sine);
    result
}

/// 按宿主求值顺序执行 Sine 映射 / Execute a Sine step in host evaluation order.
pub fn step_host_sine<R: HostMathArithmetic>(
    runtime: &mut R,
    owner: &R::Value,
    value: &R::Value,
) -> Result<R::Value, R::Error> {
    let parameter = runtime.attribute(owner, "a")?;
    let sine = step_host_sinus(runtime, value)?;
    let result = runtime.multiply(&parameter, &sine);
    drop(sine);
    drop(parameter);
    result
}

/// 按宿主求值顺序执行 Gauss 迭代映射 / Execute a Gauss iterated step in host order.
pub fn step_host_gauss_iterated<R: HostMathArithmetic>(
    runtime: &mut R,
    owner: &R::Value,
    value: &R::Value,
) -> Result<R::Value, R::Error> {
    let math = runtime.global("math")?;
    let function = runtime.attribute(&math, "exp");
    drop(math);
    let function = function?;
    let alpha = runtime.attribute(owner, "alpha")?;
    let negated = runtime.negate(&alpha);
    drop(alpha);
    let negated = negated?;
    let product = runtime.multiply(&negated, value);
    drop(negated);
    let product = product?;
    let argument = runtime.multiply(&product, value);
    drop(product);
    let argument = argument?;
    let exponential = runtime.call(&function, &argument);
    drop(argument);
    drop(function);
    let exponential = exponential?;
    let beta = runtime.attribute(owner, "beta")?;
    let result = runtime.add(&exponential, &beta);
    drop(beta);
    drop(exponential);
    result
}

/// 按宿主求值顺序执行指数映射 / Execute an exponential step in host order.
pub fn step_host_exponential<R: HostMathArithmetic>(
    runtime: &mut R,
    owner: &R::Value,
    value: &R::Value,
    one: &R::Value,
) -> Result<R::Value, R::Error> {
    let math = runtime.global("math")?;
    let function = runtime.attribute(&math, "exp");
    drop(math);
    let function = function?;
    let rate = runtime.attribute(owner, "r")?;
    let difference = runtime.subtract(one, value)?;
    let argument = runtime.multiply(&rate, &difference);
    drop(difference);
    drop(rate);
    let argument = argument?;
    let exponential = runtime.call(&function, &argument);
    drop(argument);
    drop(function);
    let exponential = exponential?;
    let result = runtime.multiply(value, &exponential);
    drop(exponential);
    result
}

/// 按宿主求值顺序执行正弦型映射 / Execute a sinusoidal step in host order.
pub fn step_host_sinusoidal<R: HostMathArithmetic>(
    runtime: &mut R,
    owner: &R::Value,
    value: &R::Value,
) -> Result<R::Value, R::Error> {
    let parameter = runtime.attribute(owner, "a")?;
    let product = runtime.multiply(&parameter, value);
    drop(parameter);
    let product = product?;
    let product_again = runtime.multiply(&product, value);
    drop(product);
    let product_again = product_again?;
    let sine = step_host_sinus(runtime, value)?;
    let result = runtime.multiply(&product_again, &sine);
    drop(sine);
    drop(product_again);
    result
}

/// 按宿主求值顺序执行不取模的圆映射 / Execute a non-modular circle step in host order.
pub fn step_host_circle<R: HostMathArithmetic>(
    runtime: &mut R,
    owner: &R::Value,
    value: &R::Value,
    two: &R::Value,
) -> Result<R::Value, R::Error> {
    let omega = runtime.attribute(owner, "omega")?;
    let offset = runtime.add(value, &omega);
    drop(omega);
    let offset = offset?;
    let k = runtime.attribute(owner, "k")?;
    let math = runtime.global("math")?;
    let pi = runtime.attribute(&math, "pi");
    drop(math);
    let pi = pi?;
    let denominator = runtime.multiply(two, &pi);
    drop(pi);
    let denominator = denominator?;
    let ratio = runtime.divide(&k, &denominator);
    drop(denominator);
    drop(k);
    let ratio = ratio?;
    let math = runtime.global("math")?;
    let sine = runtime.attribute(&math, "sin");
    drop(math);
    let sine = sine?;
    let math = runtime.global("math")?;
    let pi = runtime.attribute(&math, "pi");
    drop(math);
    let pi = pi?;
    let period = runtime.multiply(two, &pi);
    drop(pi);
    let period = period?;
    let argument = runtime.multiply(&period, value);
    drop(period);
    let argument = argument?;
    let wave = runtime.call(&sine, &argument);
    drop(argument);
    drop(sine);
    let wave = wave?;
    let correction = runtime.multiply(&ratio, &wave);
    drop(wave);
    drop(ratio);
    let correction = correction?;
    let result = runtime.subtract(&offset, &correction);
    drop(correction);
    drop(offset);
    result
}

/// 按宿主求值顺序执行 Chebyshev 映射 / Execute a Chebyshev step in host order.
pub fn step_host_chebyshev<R: HostMathArithmetic>(
    runtime: &mut R,
    owner: &R::Value,
    value: &R::Value,
) -> Result<R::Value, R::Error> {
    let math = runtime.global("math")?;
    let cosine = runtime.attribute(&math, "cos");
    drop(math);
    let cosine = cosine?;
    let degree = runtime.attribute(owner, "n")?;
    let math = runtime.global("math")?;
    let arccosine = runtime.attribute(&math, "acos");
    drop(math);
    let arccosine = arccosine?;
    let angle = runtime.call(&arccosine, value);
    drop(arccosine);
    let angle = angle?;
    let scaled = runtime.multiply(&degree, &angle);
    drop(angle);
    drop(degree);
    let scaled = scaled?;
    let result = runtime.call(&cosine, &scaled);
    drop(scaled);
    drop(cosine);
    result
}

/// 按宿主求值顺序执行 Singer 映射 / Execute a Singer step in host order.
pub fn step_host_singer<R: HostMathArithmetic>(
    runtime: &mut R,
    owner: &R::Value,
    value: &R::Value,
) -> Result<R::Value, R::Error> {
    let mu = runtime.attribute(owner, "mu")?;
    let a1 = runtime.attribute(owner, "a1")?;
    let linear = runtime.multiply(&a1, value);
    drop(a1);
    let linear = linear?;
    let a2 = runtime.attribute(owner, "a2")?;
    let quadratic = runtime.multiply(&a2, value);
    drop(a2);
    let quadratic = quadratic?;
    let quadratic_again = runtime.multiply(&quadratic, value);
    drop(quadratic);
    let quadratic_again = quadratic_again?;
    let difference = runtime.subtract(&linear, &quadratic_again);
    drop(quadratic_again);
    drop(linear);
    let difference = difference?;
    let a3 = runtime.attribute(owner, "a3")?;
    let cubic = runtime.multiply(&a3, value);
    drop(a3);
    let cubic = cubic?;
    let cubic_again = runtime.multiply(&cubic, value);
    drop(cubic);
    let cubic_again = cubic_again?;
    let cubic_final = runtime.multiply(&cubic_again, value);
    drop(cubic_again);
    let cubic_final = cubic_final?;
    let polynomial = runtime.subtract(&difference, &cubic_final);
    drop(cubic_final);
    drop(difference);
    let polynomial = polynomial?;
    let result = runtime.multiply(&mu, &polynomial);
    drop(polynomial);
    drop(mu);
    result
}

/// 根据宿主迭代器与单步回调执行完整标量迭代。
/// Run scalar iteration using a host iterator and step callback.
/// 失败时由宿主暂存最后一个迭代项，保持异常追踪期间的生命周期。
/// On failure the host retains the last iteration item for its traceback lifetime.
pub fn iterate_host_scalar<V, I, E>(
    mut current: V,
    mut next: impl FnMut() -> Result<Option<I>, E>,
    mut step: impl FnMut(&V) -> Result<V, E>,
    mut retain_on_error: impl FnMut(I),
) -> Result<V, E> {
    let mut previous = None;
    let outcome = loop {
        match next() {
            Ok(Some(item)) => drop(previous.replace(item)),
            Ok(None) => break Ok(()),
            Err(error) => break Err(error),
        }
        match step(&current) {
            Ok(value) => current = value,
            Err(error) => break Err(error),
        }
    };
    drop(next);
    if outcome.is_err() {
        if let Some(item) = previous.take() {
            retain_on_error(item);
        }
    }
    drop(previous);
    outcome.map(|()| current)
}

/// 逐步向宿主序列追加标量结果，失败时暂存最后一个迭代项。
/// Append each scalar step to a host sequence and retain its last iteration item on failure.
pub fn iterate_host_scalar_sequence<V, I, E>(
    mut current: V,
    mut next: impl FnMut() -> Result<Option<I>, E>,
    mut step: impl FnMut(&V) -> Result<V, E>,
    mut append: impl FnMut(&V) -> Result<(), E>,
    mut retain_on_error: impl FnMut(I),
) -> Result<(), E> {
    let mut previous = None;
    let outcome = loop {
        match next() {
            Ok(Some(item)) => drop(previous.replace(item)),
            Ok(None) => break Ok(()),
            Err(error) => break Err(error),
        }
        match step(&current) {
            Ok(value) => current = value,
            Err(error) => break Err(error),
        }
        if let Err(error) = append(&current) {
            break Err(error);
        }
    };
    drop(next);
    if outcome.is_err() {
        if let Some(item) = previous.take() {
            retain_on_error(item);
        }
    }
    drop(previous);
    outcome
}

fn float<R: HostChaoticRuntime>(
    runtime: &mut R,
    value: f64,
) -> Result<R::Value, HostChaoticError<R::Error>> {
    runtime.float(value).map_err(HostChaoticError::Host)
}

fn integer<R: HostChaoticRuntime>(
    runtime: &mut R,
    value: i64,
) -> Result<R::Value, HostChaoticError<R::Error>> {
    runtime.integer(value).map_err(HostChaoticError::Host)
}

fn index<R: HostChaoticRuntime>(
    runtime: &mut R,
    value: &R::Value,
) -> Result<i128, HostChaoticError<R::Error>> {
    runtime.index(value).map_err(HostChaoticError::Host)
}

fn add<R: HostChaoticRuntime>(
    runtime: &mut R,
    left: &R::Value,
    right: &R::Value,
) -> Result<R::Value, HostChaoticError<R::Error>> {
    runtime.add(left, right).map_err(HostChaoticError::Host)
}

fn subtract<R: HostChaoticRuntime>(
    runtime: &mut R,
    left: &R::Value,
    right: &R::Value,
) -> Result<R::Value, HostChaoticError<R::Error>> {
    runtime
        .subtract(left, right)
        .map_err(HostChaoticError::Host)
}

fn multiply<R: HostChaoticRuntime>(
    runtime: &mut R,
    left: &R::Value,
    right: &R::Value,
) -> Result<R::Value, HostChaoticError<R::Error>> {
    runtime
        .multiply(left, right)
        .map_err(HostChaoticError::Host)
}

fn divide<R: HostChaoticRuntime>(
    runtime: &mut R,
    left: &R::Value,
    right: &R::Value,
) -> Result<R::Value, HostChaoticError<R::Error>> {
    runtime.divide(left, right).map_err(HostChaoticError::Host)
}

fn remainder<R: HostChaoticRuntime>(
    runtime: &mut R,
    left: &R::Value,
    right: &R::Value,
) -> Result<R::Value, HostChaoticError<R::Error>> {
    runtime
        .remainder(left, right)
        .map_err(HostChaoticError::Host)
}

fn power<R: HostChaoticRuntime>(
    runtime: &mut R,
    left: &R::Value,
    right: &R::Value,
) -> Result<R::Value, HostChaoticError<R::Error>> {
    runtime.power(left, right).map_err(HostChaoticError::Host)
}

fn negate<R: HostChaoticRuntime>(
    runtime: &mut R,
    value: &R::Value,
) -> Result<R::Value, HostChaoticError<R::Error>> {
    runtime.negate(value).map_err(HostChaoticError::Host)
}

fn absolute<R: HostChaoticRuntime>(
    runtime: &mut R,
    value: &R::Value,
) -> Result<R::Value, HostChaoticError<R::Error>> {
    runtime.absolute(value).map_err(HostChaoticError::Host)
}

fn less_than<R: HostChaoticRuntime>(
    runtime: &mut R,
    left: &R::Value,
    right: &R::Value,
) -> Result<bool, HostChaoticError<R::Error>> {
    runtime
        .less_than(left, right)
        .map_err(HostChaoticError::Host)
}

fn less_equal<R: HostChaoticRuntime>(
    runtime: &mut R,
    left: &R::Value,
    right: &R::Value,
) -> Result<bool, HostChaoticError<R::Error>> {
    runtime
        .less_equal(left, right)
        .map_err(HostChaoticError::Host)
}

fn greater_than<R: HostChaoticRuntime>(
    runtime: &mut R,
    left: &R::Value,
    right: &R::Value,
) -> Result<bool, HostChaoticError<R::Error>> {
    runtime
        .greater_than(left, right)
        .map_err(HostChaoticError::Host)
}

fn length<R: HostChaoticRuntime>(
    runtime: &mut R,
    value: &R::Value,
) -> Result<usize, HostChaoticError<R::Error>> {
    runtime.length(value).map_err(HostChaoticError::Host)
}

fn item<R: HostChaoticRuntime>(
    runtime: &mut R,
    value: &R::Value,
    index: i128,
) -> Result<R::Value, HostChaoticError<R::Error>> {
    runtime.item(value, index).map_err(HostChaoticError::Host)
}

fn cosine<R: HostChaoticRuntime>(
    runtime: &mut R,
    value: &R::Value,
) -> Result<R::Value, HostChaoticError<R::Error>> {
    runtime.cosine(value).map_err(HostChaoticError::Host)
}

fn sine<R: HostChaoticRuntime>(
    runtime: &mut R,
    value: &R::Value,
) -> Result<R::Value, HostChaoticError<R::Error>> {
    runtime.sine(value).map_err(HostChaoticError::Host)
}

fn exponential<R: HostChaoticRuntime>(
    runtime: &mut R,
    value: &R::Value,
) -> Result<R::Value, HostChaoticError<R::Error>> {
    runtime.exponential(value).map_err(HostChaoticError::Host)
}

fn square_root<R: HostChaoticRuntime>(
    runtime: &mut R,
    value: &R::Value,
) -> Result<R::Value, HostChaoticError<R::Error>> {
    runtime.square_root(value).map_err(HostChaoticError::Host)
}

fn hyperbolic_tangent<R: HostChaoticRuntime>(
    runtime: &mut R,
    value: &R::Value,
) -> Result<R::Value, HostChaoticError<R::Error>> {
    runtime
        .hyperbolic_tangent(value)
        .map_err(HostChaoticError::Host)
}

fn numpy_array<R: HostChaoticRuntime>(
    runtime: &mut R,
    values: Vec<R::Value>,
) -> Result<R::Value, HostChaoticError<R::Error>> {
    runtime.numpy_array(values).map_err(HostChaoticError::Host)
}

fn tuple<R: HostChaoticRuntime>(
    runtime: &mut R,
    values: Vec<R::Value>,
) -> Result<R::Value, HostChaoticError<R::Error>> {
    runtime.tuple(values).map_err(HostChaoticError::Host)
}

/// 通过宿主数值协议执行一次混沌系统步骤。
/// Execute one chaotic-system step through the host numeric protocol.
pub fn step_host_chaotic_system<R: HostChaoticRuntime>(
    system: HostChaoticSystem,
    inputs: HostChaoticInputs<'_, R::Value>,
    runtime: &mut R,
) -> Result<R::Value, HostChaoticError<R::Error>> {
    if inputs.params.len() != system.parameter_count() {
        return Err(HostChaoticError::Invalid(format!(
            "参数个数应为 {} 个 / Expected {} parameters, got {}",
            system.parameter_count(),
            system.parameter_count(),
            inputs.params.len()
        )));
    }
    if !system.has_dynamic_state() && inputs.state.len() < system.state_dimension() {
        return Err(HostChaoticError::Invalid(format!(
            "状态维度应为 {} / Expected state dimension {}, got {}",
            system.state_dimension(),
            system.state_dimension(),
            inputs.state.len()
        )));
    }
    if system.state_kind() == HostChaoticStateKind::Vector && inputs.state_root.is_none() {
        return Err(HostChaoticError::Invalid(
            "向量系统缺少原始状态 / Vector system is missing its state root".into(),
        ));
    }

    match system {
        HostChaoticSystem::AizawaAttractor => aizawa_attractor(inputs.params, &inputs, runtime),
        HostChaoticSystem::AnishchenkoAstakhovAttractor => {
            anishchenko_astakhov_attractor(inputs.params, &inputs, runtime)
        }
        HostChaoticSystem::AnishchenkoAstakhovAttractorDecay => {
            anishchenko_astakhov_attractor_decay(inputs.params, &inputs, runtime)
        }
        HostChaoticSystem::ArneodoAttractor => arneodo_attractor(inputs.params, &inputs, runtime),
        HostChaoticSystem::ArnoldsCatMap => arnolds_cat_map(inputs.params, &inputs, runtime),
        HostChaoticSystem::BakersMap => bakers_map(inputs.params, &inputs, runtime),
        HostChaoticSystem::BiologyChaoticModel => {
            biology_chaotic_model(inputs.params, &inputs, runtime)
        }
        HostChaoticSystem::BogdanovMap => bogdanov_map(inputs.params, &inputs, runtime),
        HostChaoticSystem::BoualiAttractor => bouali_attractor(inputs.params, &inputs, runtime),
        HostChaoticSystem::Brusselator => brusselator(inputs.params, &inputs, runtime),
        HostChaoticSystem::BurkeShawAttractor => {
            burke_shaw_attractor(inputs.params, &inputs, runtime)
        }
        HostChaoticSystem::CapacitanceEquation => {
            capacitance_equation(inputs.params, &inputs, runtime)
        }
        HostChaoticSystem::ChenCelikovskyAttractor => {
            chen_celikovsky_attractor(inputs.params, &inputs, runtime)
        }
        HostChaoticSystem::ChenLeeAttractor => chen_lee_attractor(inputs.params, &inputs, runtime),
        HostChaoticSystem::ChenSystem => chen_system(inputs.params, &inputs, runtime),
        HostChaoticSystem::ChuasCircuit => chuas_circuit(inputs.params, &inputs, runtime),
        HostChaoticSystem::ChuaCircuit => chua_circuit(inputs.params, &inputs, runtime),
        HostChaoticSystem::ChuaAttractor => chua_attractor(inputs.params, &inputs, runtime),
        HostChaoticSystem::ChuaAttractorNonlinearity => {
            chua_attractor_nonlinearity(inputs.params, &inputs, runtime)
        }
        HostChaoticSystem::CircuitChaotic => circuit_chaotic(inputs.params, &inputs, runtime),
        HostChaoticSystem::ComplexQuadraticPolynomial => {
            complex_quadratic_polynomial(inputs.params, &inputs, runtime)
        }
        HostChaoticSystem::ComplexQuadraticPolynomialComplex => {
            complex_quadratic_polynomial_complex(inputs.params, &inputs, runtime)
        }
        HostChaoticSystem::ComplexSquaringMap => {
            complex_squaring_map(inputs.params, &inputs, runtime)
        }
        HostChaoticSystem::CoulletAttractor => coullet_attractor(inputs.params, &inputs, runtime),
        HostChaoticSystem::CoupledLorenzAttractor => {
            coupled_lorenz_attractor(inputs.params, &inputs, runtime)
        }
        HostChaoticSystem::DadrasAttractor => dadras_attractor(inputs.params, &inputs, runtime),
        HostChaoticSystem::DequanLiAttractor => {
            dequan_li_attractor(inputs.params, &inputs, runtime)
        }
        HostChaoticSystem::DoublePendulumSystem => {
            double_pendulum_system(inputs.params, &inputs, runtime)
        }
        HostChaoticSystem::DuffingEquation => duffing_equation(inputs.params, &inputs, runtime),
        HostChaoticSystem::DuffingMap => duffing_map(inputs.params, &inputs, runtime),
        HostChaoticSystem::FinanceAttractor => finance_attractor(inputs.params, &inputs, runtime),
        HostChaoticSystem::FourScrollHyperChaoticAttractor => {
            four_scroll_hyper_chaotic_attractor(inputs.params, &inputs, runtime)
        }
        HostChaoticSystem::FourWingAttractor => {
            four_wing_attractor(inputs.params, &inputs, runtime)
        }
        HostChaoticSystem::GenesioTesiAttractor => {
            genesio_tesi_attractor(inputs.params, &inputs, runtime)
        }
        HostChaoticSystem::GingerbreadmanMap => gingerbreadman_map(inputs.params, &inputs, runtime),
        HostChaoticSystem::HadleyAttractor => hadley_attractor(inputs.params, &inputs, runtime),
        HostChaoticSystem::HalvorsenAttractor => {
            halvorsen_attractor(inputs.params, &inputs, runtime)
        }
        HostChaoticSystem::HenonMap => henon_map(inputs.params, &inputs, runtime),
        HostChaoticSystem::HindmarshRoseModel => {
            hindmarsh_rose_model(inputs.params, &inputs, runtime)
        }
        HostChaoticSystem::IkedaMap => ikeda_map(inputs.params, &inputs, runtime),
        HostChaoticSystem::IntervalExchangeTransformation => {
            interval_exchange_transformation(inputs.params, &inputs, runtime)
        }
        HostChaoticSystem::KaplanYorkeMap => kaplan_yorke_map(inputs.params, &inputs, runtime),
        HostChaoticSystem::KickedRotator => kicked_rotator(inputs.params, &inputs, runtime),
        HostChaoticSystem::LiuChenAttractor => liu_chen_attractor(inputs.params, &inputs, runtime),
        HostChaoticSystem::LorenzAttractor => lorenz_attractor(inputs.params, &inputs, runtime),
        HostChaoticSystem::LorenzMod1Attractor => {
            lorenz_mod1_attractor(inputs.params, &inputs, runtime)
        }
        HostChaoticSystem::LorenzMod2Attractor => {
            lorenz_mod2_attractor(inputs.params, &inputs, runtime)
        }
        HostChaoticSystem::Lorenz96Model => lorenz96_model(inputs.params, &inputs, runtime),
        HostChaoticSystem::Lorenz84Model => lorenz84_model(inputs.params, &inputs, runtime),
        HostChaoticSystem::LorenzSystem => lorenz_system(inputs.params, &inputs, runtime),
        HostChaoticSystem::LorenzStenfloAttractor => {
            lorenz_stenflo_attractor(inputs.params, &inputs, runtime)
        }
        HostChaoticSystem::LotkaVolterraSystem => {
            lotka_volterra_system(inputs.params, &inputs, runtime)
        }
        HostChaoticSystem::LoziMap => lozi_map(inputs.params, &inputs, runtime),
        HostChaoticSystem::LuChenAttractor | HostChaoticSystem::LuChenSystem => {
            lu_chen(inputs.params, &inputs, runtime)
        }
        HostChaoticSystem::MartinIterate => martin_iterate(inputs.params, &inputs, runtime),
        HostChaoticSystem::NBodySystem => n_body_system(inputs.params, &inputs, runtime),
        HostChaoticSystem::NewtonIterate => newton_iterate(inputs.params, &inputs, runtime),
        HostChaoticSystem::NewtonLeipnikAttractor => {
            newton_leipnik_attractor(inputs.params, &inputs, runtime)
        }
        HostChaoticSystem::NoseHooverAttractor => {
            nose_hoover_attractor(inputs.params, &inputs, runtime)
        }
        HostChaoticSystem::QiAttractor => qi_attractor(inputs.params, &inputs, runtime),
        HostChaoticSystem::QiChenAttractor => qi_chen_attractor(inputs.params, &inputs, runtime),
        HostChaoticSystem::RabinovichFabrikantEquation => {
            rabinovich_fabrikant_equation(inputs.params, &inputs, runtime)
        }
        HostChaoticSystem::RayleighBenardAttractor => {
            rayleigh_benard_attractor(inputs.params, &inputs, runtime)
        }
        HostChaoticSystem::RosslerAttractor => rossler_attractor(inputs.params, &inputs, runtime),
        HostChaoticSystem::RucklidgeAttractor => {
            rucklidge_attractor(inputs.params, &inputs, runtime)
        }
        HostChaoticSystem::SakaryaAttractor => sakarya_attractor(inputs.params, &inputs, runtime),
        HostChaoticSystem::ShimizuMoriokaAttractor => {
            shimizu_morioka_attractor(inputs.params, &inputs, runtime)
        }
        HostChaoticSystem::SymplecticMap => symplectic_map(inputs.params, &inputs, runtime),
        HostChaoticSystem::ThomasAttractor => thomas_attractor(inputs.params, &inputs, runtime),
        HostChaoticSystem::ThomasCyclicallySymmetricAttractor => {
            thomas_cyclically_symmetric_attractor(inputs.params, &inputs, runtime)
        }
        HostChaoticSystem::ThreeScrollUnifiedChaoticSystem => {
            three_scroll_unified_chaotic_system(inputs.params, &inputs, runtime)
        }
        HostChaoticSystem::TinkerbellMap => tinkerbell_map(inputs.params, &inputs, runtime),
        HostChaoticSystem::VanDerPolSystem => van_der_pol_system(inputs.params, &inputs, runtime),
        HostChaoticSystem::WangSunAttractor => wang_sun_attractor(inputs.params, &inputs, runtime),
        HostChaoticSystem::WimolBanlueAttractor => {
            wimol_banlue_attractor(inputs.params, &inputs, runtime)
        }
        HostChaoticSystem::YuWangAttractor => yu_wang_attractor(inputs.params, &inputs, runtime),
        HostChaoticSystem::ZaslavskiiMap => zaslavskii_map(inputs.params, &inputs, runtime),
    }
}

fn aizawa_attractor<R: HostChaoticRuntime>(
    params: &[R::Value],
    inputs: &HostChaoticInputs<'_, R::Value>,
    runtime: &mut R,
) -> Result<R::Value, HostChaoticError<R::Error>> {
    let [a, b, c, d, e, f, dt] = params else {
        return Err(HostChaoticError::Invalid(
            "AizawaAttractor 参数元数无效 / Invalid AizawaAttractor parameters".into(),
        ));
    };
    let x = &inputs.state[0];
    let y = &inputs.state[1];
    let z = &inputs.state[2];
    let root = inputs.state_root.ok_or_else(|| {
        HostChaoticError::Invalid(
            "缺少 AizawaAttractor 状态根 / Missing AizawaAttractor state root".into(),
        )
    })?;

    let z_minus_b = subtract(runtime, z, b)?;
    let first_x_term = multiply(runtime, &z_minus_b, x)?;
    let dy_term = multiply(runtime, d, y)?;
    let dx = subtract(runtime, &first_x_term, &dy_term)?;

    let dx_term = multiply(runtime, d, x)?;
    let z_minus_b = subtract(runtime, z, b)?;
    let second_y_term = multiply(runtime, &z_minus_b, y)?;
    let dy = add(runtime, &dx_term, &second_y_term)?;

    let az = multiply(runtime, a, z)?;
    let first = add(runtime, c, &az)?;
    let three = integer(runtime, 3)?;
    let z_cubed = power(runtime, z, &three)?;
    let three_float = float(runtime, 3.0)?;
    let z_term = divide(runtime, &z_cubed, &three_float)?;
    let second = subtract(runtime, &first, &z_term)?;
    let two = integer(runtime, 2)?;
    let x_squared = power(runtime, x, &two)?;
    let y_squared = power(runtime, y, &two)?;
    let radial_squared = add(runtime, &x_squared, &y_squared)?;
    let ez = multiply(runtime, e, z)?;
    let one = float(runtime, 1.0)?;
    let radial_factor = add(runtime, &one, &ez)?;
    let radial = multiply(runtime, &radial_squared, &radial_factor)?;
    let third = subtract(runtime, &second, &radial)?;
    let x_cubed = power(runtime, x, &three)?;
    let fz = multiply(runtime, f, z)?;
    let fzx = multiply(runtime, &fz, &x_cubed)?;
    let dz = add(runtime, &third, &fzx)?;

    finish_vector(runtime, root, dt, vec![dx, dy, dz])
}

fn anishchenko_astakhov_attractor<R: HostChaoticRuntime>(
    params: &[R::Value],
    inputs: &HostChaoticInputs<'_, R::Value>,
    runtime: &mut R,
) -> Result<R::Value, HostChaoticError<R::Error>> {
    let [mu, dt] = params else {
        return Err(HostChaoticError::Invalid(
            "AnishchenkoAstakhovAttractor 参数元数无效 / \
             Invalid AnishchenkoAstakhovAttractor parameters"
                .into(),
        ));
    };
    let x = &inputs.state[0];
    let y = &inputs.state[1];
    let z = &inputs.state[2];
    let root = inputs.state_root.ok_or_else(|| {
        HostChaoticError::Invalid(
            "缺少 AnishchenkoAstakhovAttractor 状态根 / \
             Missing AnishchenkoAstakhovAttractor state root"
                .into(),
        )
    })?;

    let mu_x = multiply(runtime, mu, x)?;
    let first = subtract(runtime, &mu_x, y)?;
    let xz = multiply(runtime, x, z)?;
    let dx = subtract(runtime, &first, &xz)?;
    let dy = x.clone();

    let decay = match runtime.call_override(z).map_err(HostChaoticError::Host)? {
        Some(value) => value,
        None => anishchenko_astakhov_decay_value(runtime, z)?,
    };
    let negative_decay = negate(runtime, &decay)?;
    let two = integer(runtime, 2)?;
    let x_squared = power(runtime, x, &two)?;
    let mu_x_squared = multiply(runtime, mu, &x_squared)?;
    let dz = add(runtime, &negative_decay, &mu_x_squared)?;

    finish_vector(runtime, root, dt, vec![dx, dy, dz])
}

fn anishchenko_astakhov_attractor_decay<R: HostChaoticRuntime>(
    params: &[R::Value],
    inputs: &HostChaoticInputs<'_, R::Value>,
    runtime: &mut R,
) -> Result<R::Value, HostChaoticError<R::Error>> {
    if !params.is_empty() {
        return Err(HostChaoticError::Invalid(
            "AnishchenkoAstakhovAttractorDecay 参数元数无效 / \
             Invalid AnishchenkoAstakhovAttractorDecay parameters"
                .into(),
        ));
    }
    anishchenko_astakhov_decay_value(runtime, &inputs.state[0])
}

fn anishchenko_astakhov_decay_value<R: HostChaoticRuntime>(
    runtime: &mut R,
    z: &R::Value,
) -> Result<R::Value, HostChaoticError<R::Error>> {
    let comparison_zero = integer(runtime, 0)?;
    if greater_than(runtime, z, &comparison_zero)? {
        let one = float(runtime, 1.0)?;
        let one_minus_z = subtract(runtime, &one, z)?;
        multiply(runtime, z, &one_minus_z)
    } else {
        float(runtime, 0.0)
    }
}

fn arneodo_attractor<R: HostChaoticRuntime>(
    params: &[R::Value],
    inputs: &HostChaoticInputs<'_, R::Value>,
    runtime: &mut R,
) -> Result<R::Value, HostChaoticError<R::Error>> {
    let [a, b, dt] = params else {
        return Err(HostChaoticError::Invalid(
            "ArneodoAttractor 参数元数无效 / Invalid ArneodoAttractor parameters".into(),
        ));
    };
    let x = &inputs.state[0];
    let y = &inputs.state[1];
    let z = &inputs.state[2];
    let root = inputs.state_root.ok_or_else(|| {
        HostChaoticError::Invalid(
            "缺少 ArneodoAttractor 状态根 / Missing ArneodoAttractor state root".into(),
        )
    })?;

    let negative_a = negate(runtime, a)?;
    let ax = multiply(runtime, &negative_a, x)?;
    let by = multiply(runtime, b, y)?;
    let first = subtract(runtime, &ax, &by)?;
    let second = subtract(runtime, &first, z)?;
    let three = integer(runtime, 3)?;
    let x_cubed = power(runtime, x, &three)?;
    let dz = add(runtime, &second, &x_cubed)?;

    finish_vector(runtime, root, dt, vec![y.clone(), z.clone(), dz])
}

fn biology_chaotic_model<R: HostChaoticRuntime>(
    params: &[R::Value],
    inputs: &HostChaoticInputs<'_, R::Value>,
    runtime: &mut R,
) -> Result<R::Value, HostChaoticError<R::Error>> {
    let [r, k] = params else {
        return Err(HostChaoticError::Invalid(
            "BiologyChaoticModel 参数元数无效 / Invalid BiologyChaoticModel parameters".into(),
        ));
    };
    let x = &inputs.state[0];
    let quotient = divide(runtime, x, k)?;
    let one = float(runtime, 1.0)?;
    let difference = subtract(runtime, &one, &quotient)?;
    let rate = multiply(runtime, r, &difference)?;
    let exponential = exponential(runtime, &rate)?;
    multiply(runtime, x, &exponential)
}

fn capacitance_equation<R: HostChaoticRuntime>(
    params: &[R::Value],
    inputs: &HostChaoticInputs<'_, R::Value>,
    runtime: &mut R,
) -> Result<R::Value, HostChaoticError<R::Error>> {
    let [alpha, beta] = params else {
        return Err(HostChaoticError::Invalid(
            "CapacitanceEquation 参数元数无效 / Invalid CapacitanceEquation parameters".into(),
        ));
    };
    let x = &inputs.state[0];
    let pi = float(runtime, std::f64::consts::PI)?;
    let angle = multiply(runtime, &pi, x)?;
    let wave = sine(runtime, &angle)?;
    let first = multiply(runtime, alpha, &wave)?;
    let second = multiply(runtime, beta, x)?;
    add(runtime, &first, &second)
}

fn chua_attractor<R: HostChaoticRuntime>(
    params: &[R::Value],
    inputs: &HostChaoticInputs<'_, R::Value>,
    runtime: &mut R,
) -> Result<R::Value, HostChaoticError<R::Error>> {
    let [alpha, beta, m0, m1, dt] = params else {
        return Err(HostChaoticError::Invalid(
            "ChuaAttractor 参数元数无效 / Invalid ChuaAttractor parameters".into(),
        ));
    };
    let x = &inputs.state[0];
    let y = &inputs.state[1];
    let z = &inputs.state[2];
    let root = inputs.state_root.ok_or_else(|| {
        HostChaoticError::Invalid(
            "缺少 ChuaAttractor 状态根 / Missing ChuaAttractor state root".into(),
        )
    })?;

    let y_minus_x = subtract(runtime, y, x)?;
    let nonlinear = match runtime.call_override(x).map_err(HostChaoticError::Host)? {
        Some(value) => value,
        None => chua_nonlinearity_value(runtime, x, m0, m1)?,
    };
    let inner = subtract(runtime, &y_minus_x, &nonlinear)?;
    let dx = multiply(runtime, alpha, &inner)?;
    let x_minus_y = subtract(runtime, x, y)?;
    let dy = add(runtime, &x_minus_y, z)?;
    let negative_beta = negate(runtime, beta)?;
    let dz = multiply(runtime, &negative_beta, y)?;

    finish_vector(runtime, root, dt, vec![dx, dy, dz])
}

fn chua_attractor_nonlinearity<R: HostChaoticRuntime>(
    params: &[R::Value],
    inputs: &HostChaoticInputs<'_, R::Value>,
    runtime: &mut R,
) -> Result<R::Value, HostChaoticError<R::Error>> {
    let [m0, m1] = params else {
        return Err(HostChaoticError::Invalid(
            "ChuaAttractorNonlinearity 参数元数无效 / \
             Invalid ChuaAttractorNonlinearity parameters"
                .into(),
        ));
    };
    chua_nonlinearity_value(runtime, &inputs.state[0], m0, m1)
}

fn chua_nonlinearity_value<R: HostChaoticRuntime>(
    runtime: &mut R,
    x: &R::Value,
    m0: &R::Value,
    m1: &R::Value,
) -> Result<R::Value, HostChaoticError<R::Error>> {
    let m1_x = multiply(runtime, m1, x)?;
    let m0_minus_m1 = subtract(runtime, m0, m1)?;
    let one = float(runtime, 1.0)?;
    let x_plus_one = add(runtime, x, &one)?;
    let abs_plus = absolute(runtime, &x_plus_one)?;
    let x_minus_one = subtract(runtime, x, &one)?;
    let abs_minus = absolute(runtime, &x_minus_one)?;
    let abs_delta = subtract(runtime, &abs_plus, &abs_minus)?;
    let correction = multiply(runtime, &m0_minus_m1, &abs_delta)?;
    let two = float(runtime, 2.0)?;
    let half_correction = divide(runtime, &correction, &two)?;
    add(runtime, &m1_x, &half_correction)
}

fn coullet_attractor<R: HostChaoticRuntime>(
    params: &[R::Value],
    inputs: &HostChaoticInputs<'_, R::Value>,
    runtime: &mut R,
) -> Result<R::Value, HostChaoticError<R::Error>> {
    let [a, b, c, d, dt] = params else {
        return Err(HostChaoticError::Invalid(
            "CoulletAttractor 参数元数无效 / Invalid CoulletAttractor parameters".into(),
        ));
    };
    let x = &inputs.state[0];
    let y = &inputs.state[1];
    let z = &inputs.state[2];

    let negative_a = negate(runtime, a)?;
    let ax = multiply(runtime, &negative_a, x)?;
    let by = multiply(runtime, b, y)?;
    let first = subtract(runtime, &ax, &by)?;
    let cz = multiply(runtime, c, z)?;
    let second = subtract(runtime, &first, &cz)?;
    let dx_term = multiply(runtime, d, x)?;
    let dxx = multiply(runtime, &dx_term, x)?;
    let dxxx = multiply(runtime, &dxx, x)?;
    let dz = add(runtime, &second, &dxxx)?;

    finish_tuple_step(runtime, [x, y, z], [y, z, &dz], dt)
}

fn dadras_attractor<R: HostChaoticRuntime>(
    params: &[R::Value],
    inputs: &HostChaoticInputs<'_, R::Value>,
    runtime: &mut R,
) -> Result<R::Value, HostChaoticError<R::Error>> {
    let [a, b, c, d, h, dt] = params else {
        return Err(HostChaoticError::Invalid(
            "DadrasAttractor 参数元数无效 / Invalid DadrasAttractor parameters".into(),
        ));
    };
    let x = &inputs.state[0];
    let y = &inputs.state[1];
    let z = &inputs.state[2];

    let ax = multiply(runtime, a, x)?;
    let first_x = subtract(runtime, y, &ax)?;
    let by = multiply(runtime, b, y)?;
    let byz = multiply(runtime, &by, z)?;
    let dx = add(runtime, &first_x, &byz)?;

    let cy = multiply(runtime, c, y)?;
    let one = float(runtime, 1.0)?;
    let one_minus_x = subtract(runtime, &one, x)?;
    let z_term = multiply(runtime, z, &one_minus_x)?;
    let dy = add(runtime, &cy, &z_term)?;

    let dx_term = multiply(runtime, d, x)?;
    let dxy = multiply(runtime, &dx_term, y)?;
    let hz = multiply(runtime, h, z)?;
    let dz = subtract(runtime, &dxy, &hz)?;

    finish_tuple_step(runtime, [x, y, z], [&dx, &dy, &dz], dt)
}

fn four_scroll_hyper_chaotic_attractor<R: HostChaoticRuntime>(
    params: &[R::Value],
    inputs: &HostChaoticInputs<'_, R::Value>,
    runtime: &mut R,
) -> Result<R::Value, HostChaoticError<R::Error>> {
    let [a, b, c, d, e, f, dt] = params else {
        return Err(HostChaoticError::Invalid(
            "FourScrollHyperChaoticAttractor 参数元数无效 / \
             Invalid FourScrollHyperChaoticAttractor parameters"
                .into(),
        ));
    };
    let x = &inputs.state[0];
    let y = &inputs.state[1];
    let z = &inputs.state[2];
    let w = &inputs.state[3];

    let y_minus_x = subtract(runtime, y, x)?;
    let a_delta = multiply(runtime, a, &y_minus_x)?;
    let dx = add(runtime, &a_delta, w)?;
    let d_x = multiply(runtime, d, x)?;
    let xz = multiply(runtime, x, z)?;
    let first_dy = subtract(runtime, &d_x, &xz)?;
    let cy = multiply(runtime, c, y)?;
    let dy = add(runtime, &first_dy, &cy)?;
    let xy = multiply(runtime, x, y)?;
    let bz = multiply(runtime, b, z)?;
    let dz = subtract(runtime, &xy, &bz)?;
    let negative_e = negate(runtime, e)?;
    let ey = multiply(runtime, &negative_e, y)?;
    let fw = multiply(runtime, f, w)?;
    let dw = subtract(runtime, &ey, &fw)?;

    let dx_dt = multiply(runtime, &dx, dt)?;
    let next_x = add(runtime, x, &dx_dt)?;
    let dy_dt = multiply(runtime, &dy, dt)?;
    let next_y = add(runtime, y, &dy_dt)?;
    let dz_dt = multiply(runtime, &dz, dt)?;
    let next_z = add(runtime, z, &dz_dt)?;
    let dw_dt = multiply(runtime, &dw, dt)?;
    let next_w = add(runtime, w, &dw_dt)?;
    tuple(runtime, vec![next_x, next_y, next_z, next_w])
}

fn four_wing_attractor<R: HostChaoticRuntime>(
    params: &[R::Value],
    inputs: &HostChaoticInputs<'_, R::Value>,
    runtime: &mut R,
) -> Result<R::Value, HostChaoticError<R::Error>> {
    let [a, b, c, d, dt] = params else {
        return Err(HostChaoticError::Invalid(
            "FourWingAttractor 参数元数无效 / Invalid FourWingAttractor parameters".into(),
        ));
    };
    let x = &inputs.state[0];
    let y = &inputs.state[1];
    let z = &inputs.state[2];

    let ax = multiply(runtime, a, x)?;
    let yz = multiply(runtime, y, z)?;
    let dx = add(runtime, &ax, &yz)?;
    let by = multiply(runtime, b, y)?;
    let xz = multiply(runtime, x, z)?;
    let dy = add(runtime, &by, &xz)?;
    let cz = multiply(runtime, c, z)?;
    let d_x = multiply(runtime, d, x)?;
    let dxy = multiply(runtime, &d_x, y)?;
    let dz = add(runtime, &cz, &dxy)?;

    finish_tuple_step(runtime, [x, y, z], [&dx, &dy, &dz], dt)
}

fn hadley_attractor<R: HostChaoticRuntime>(
    params: &[R::Value],
    inputs: &HostChaoticInputs<'_, R::Value>,
    runtime: &mut R,
) -> Result<R::Value, HostChaoticError<R::Error>> {
    let [a, alpha, beta, dt] = params else {
        return Err(HostChaoticError::Invalid(
            "HadleyAttractor 参数元数无效 / Invalid HadleyAttractor parameters".into(),
        ));
    };
    let x = &inputs.state[0];
    let y = &inputs.state[1];
    let z = &inputs.state[2];

    let negative_y = negate(runtime, y)?;
    let yy = multiply(runtime, &negative_y, y)?;
    let zz = multiply(runtime, z, z)?;
    let first = subtract(runtime, &yy, &zz)?;
    let ax = multiply(runtime, a, x)?;
    let second = subtract(runtime, &first, &ax)?;
    let a_alpha = multiply(runtime, a, alpha)?;
    let dx = add(runtime, &second, &a_alpha)?;

    let xy = multiply(runtime, x, y)?;
    let beta_x = multiply(runtime, beta, x)?;
    let beta_xz = multiply(runtime, &beta_x, z)?;
    let first_dy = subtract(runtime, &xy, &beta_xz)?;
    let second_dy = subtract(runtime, &first_dy, y)?;
    let one = float(runtime, 1.0)?;
    let dy = add(runtime, &second_dy, &one)?;

    let beta_x = multiply(runtime, beta, x)?;
    let beta_xy = multiply(runtime, &beta_x, y)?;
    let xz = multiply(runtime, x, z)?;
    let first_dz = add(runtime, &beta_xy, &xz)?;
    let dz = subtract(runtime, &first_dz, z)?;

    finish_tuple_step(runtime, [x, y, z], [&dx, &dy, &dz], dt)
}

fn liu_chen_attractor<R: HostChaoticRuntime>(
    params: &[R::Value],
    inputs: &HostChaoticInputs<'_, R::Value>,
    runtime: &mut R,
) -> Result<R::Value, HostChaoticError<R::Error>> {
    let [a, b, c, k, dt] = params else {
        return Err(HostChaoticError::Invalid(
            "LiuChenAttractor 参数元数无效 / Invalid LiuChenAttractor parameters".into(),
        ));
    };
    let x = &inputs.state[0];
    let y = &inputs.state[1];
    let z = &inputs.state[2];
    let y_minus_x = subtract(runtime, y, x)?;
    let dx = multiply(runtime, a, &y_minus_x)?;
    let bx = multiply(runtime, b, x)?;
    let kx = multiply(runtime, k, x)?;
    let kxz = multiply(runtime, &kx, z)?;
    let dy = subtract(runtime, &bx, &kxz)?;
    let negative_c = negate(runtime, c)?;
    let cz = multiply(runtime, &negative_c, z)?;
    let xy = multiply(runtime, x, y)?;
    let dz = add(runtime, &cz, &xy)?;
    finish_tuple_step(runtime, [x, y, z], [&dx, &dy, &dz], dt)
}

fn lorenz_attractor<R: HostChaoticRuntime>(
    params: &[R::Value],
    inputs: &HostChaoticInputs<'_, R::Value>,
    runtime: &mut R,
) -> Result<R::Value, HostChaoticError<R::Error>> {
    let [sigma, rho, beta, dt] = params else {
        return Err(HostChaoticError::Invalid(
            "LorenzAttractor 参数元数无效 / Invalid LorenzAttractor parameters".into(),
        ));
    };
    let x = &inputs.state[0];
    let y = &inputs.state[1];
    let z = &inputs.state[2];
    let y_minus_x = subtract(runtime, y, x)?;
    let dx = multiply(runtime, sigma, &y_minus_x)?;
    let rho_minus_z = subtract(runtime, rho, z)?;
    let first_dy = multiply(runtime, x, &rho_minus_z)?;
    let dy = subtract(runtime, &first_dy, y)?;
    let xy = multiply(runtime, x, y)?;
    let beta_z = multiply(runtime, beta, z)?;
    let dz = subtract(runtime, &xy, &beta_z)?;
    finish_tuple_step(runtime, [x, y, z], [&dx, &dy, &dz], dt)
}

fn lorenz_mod1_attractor<R: HostChaoticRuntime>(
    params: &[R::Value],
    inputs: &HostChaoticInputs<'_, R::Value>,
    runtime: &mut R,
) -> Result<R::Value, HostChaoticError<R::Error>> {
    let [a, b, c, d, dt] = params else {
        return Err(HostChaoticError::Invalid(
            "LorenzMod1Attractor 参数元数无效 / Invalid LorenzMod1Attractor parameters".into(),
        ));
    };
    let x = &inputs.state[0];
    let y = &inputs.state[1];
    let z = &inputs.state[2];

    let negative_a = negate(runtime, a)?;
    let negative_ax = multiply(runtime, &negative_a, x)?;
    let ay = multiply(runtime, a, y)?;
    let first = add(runtime, &negative_ax, &ay)?;
    let ay = multiply(runtime, a, y)?;
    let ayz = multiply(runtime, &ay, z)?;
    let dx = subtract(runtime, &first, &ayz)?;

    let cx = multiply(runtime, c, x)?;
    let dy_term = multiply(runtime, d, y)?;
    let first_dy = add(runtime, &cx, &dy_term)?;
    let xz = multiply(runtime, x, z)?;
    let dy = subtract(runtime, &first_dy, &xz)?;

    let negative_b = negate(runtime, b)?;
    let bz = multiply(runtime, &negative_b, z)?;
    let xy = multiply(runtime, x, y)?;
    let dz = add(runtime, &bz, &xy)?;
    finish_tuple_step(runtime, [x, y, z], [&dx, &dy, &dz], dt)
}

fn lorenz_mod2_attractor<R: HostChaoticRuntime>(
    params: &[R::Value],
    inputs: &HostChaoticInputs<'_, R::Value>,
    runtime: &mut R,
) -> Result<R::Value, HostChaoticError<R::Error>> {
    let [a, b, c, d, dt] = params else {
        return Err(HostChaoticError::Invalid(
            "LorenzMod2Attractor 参数元数无效 / Invalid LorenzMod2Attractor parameters".into(),
        ));
    };
    let x = &inputs.state[0];
    let y = &inputs.state[1];
    let z = &inputs.state[2];

    let negative_a = negate(runtime, a)?;
    let negative_ax = multiply(runtime, &negative_a, x)?;
    let ay = multiply(runtime, a, y)?;
    let first = add(runtime, &negative_ax, &ay)?;
    let yz = multiply(runtime, y, z)?;
    let dx = subtract(runtime, &first, &yz)?;

    let cx = multiply(runtime, c, x)?;
    let dy_term = multiply(runtime, d, y)?;
    let first_dy = add(runtime, &cx, &dy_term)?;
    let xz = multiply(runtime, x, z)?;
    let dy = add(runtime, &first_dy, &xz)?;

    let negative_b = negate(runtime, b)?;
    let bz = multiply(runtime, &negative_b, z)?;
    let xy = multiply(runtime, x, y)?;
    let three = float(runtime, 3.0)?;
    let xy_over_three = divide(runtime, &xy, &three)?;
    let dz = add(runtime, &bz, &xy_over_three)?;
    finish_tuple_step(runtime, [x, y, z], [&dx, &dy, &dz], dt)
}

fn lu_chen<R: HostChaoticRuntime>(
    params: &[R::Value],
    inputs: &HostChaoticInputs<'_, R::Value>,
    runtime: &mut R,
) -> Result<R::Value, HostChaoticError<R::Error>> {
    let [a, b, c, dt] = params else {
        return Err(HostChaoticError::Invalid(
            "LuChen 参数元数无效 / Invalid LuChen parameters".into(),
        ));
    };
    let x = &inputs.state[0];
    let y = &inputs.state[1];
    let z = &inputs.state[2];
    let y_minus_x = subtract(runtime, y, x)?;
    let dx = multiply(runtime, a, &y_minus_x)?;
    let negative_x = negate(runtime, x)?;
    let negative_xz = multiply(runtime, &negative_x, z)?;
    let cy = multiply(runtime, c, y)?;
    let dy = add(runtime, &negative_xz, &cy)?;
    let xy = multiply(runtime, x, y)?;
    let bz = multiply(runtime, b, z)?;
    let dz = subtract(runtime, &xy, &bz)?;
    finish_tuple_step(runtime, [x, y, z], [&dx, &dy, &dz], dt)
}

fn nose_hoover_attractor<R: HostChaoticRuntime>(
    params: &[R::Value],
    inputs: &HostChaoticInputs<'_, R::Value>,
    runtime: &mut R,
) -> Result<R::Value, HostChaoticError<R::Error>> {
    let [dt] = params else {
        return Err(HostChaoticError::Invalid(
            "NoseHooverAttractor 参数元数无效 / Invalid NoseHooverAttractor parameters".into(),
        ));
    };
    let x = &inputs.state[0];
    let y = &inputs.state[1];
    let z = &inputs.state[2];
    let negative_x = negate(runtime, x)?;
    let yz = multiply(runtime, y, z)?;
    let dy = add(runtime, &negative_x, &yz)?;
    let yy = multiply(runtime, y, y)?;
    let one = float(runtime, 1.0)?;
    let dz = subtract(runtime, &one, &yy)?;
    finish_tuple_step(runtime, [x, y, z], [y, &dy, &dz], dt)
}

fn qi_attractor<R: HostChaoticRuntime>(
    params: &[R::Value],
    inputs: &HostChaoticInputs<'_, R::Value>,
    runtime: &mut R,
) -> Result<R::Value, HostChaoticError<R::Error>> {
    let [a, b, c, dt] = params else {
        return Err(HostChaoticError::Invalid(
            "QiAttractor 参数元数无效 / Invalid QiAttractor parameters".into(),
        ));
    };
    let x = &inputs.state[0];
    let y = &inputs.state[1];
    let z = &inputs.state[2];
    let y_minus_x = subtract(runtime, y, x)?;
    let first = multiply(runtime, a, &y_minus_x)?;
    let yz = multiply(runtime, y, z)?;
    let dx = add(runtime, &first, &yz)?;
    let cx = multiply(runtime, c, x)?;
    let xz = multiply(runtime, x, z)?;
    let first_dy = subtract(runtime, &cx, &xz)?;
    let dy = add(runtime, &first_dy, y)?;
    let negative_b = negate(runtime, b)?;
    let bz = multiply(runtime, &negative_b, z)?;
    let xy = multiply(runtime, x, y)?;
    let dz = add(runtime, &bz, &xy)?;
    finish_tuple_step(runtime, [x, y, z], [&dx, &dy, &dz], dt)
}

fn qi_chen_attractor<R: HostChaoticRuntime>(
    params: &[R::Value],
    inputs: &HostChaoticInputs<'_, R::Value>,
    runtime: &mut R,
) -> Result<R::Value, HostChaoticError<R::Error>> {
    let [a, b, c, dt] = params else {
        return Err(HostChaoticError::Invalid(
            "QiChenAttractor 参数元数无效 / Invalid QiChenAttractor parameters".into(),
        ));
    };
    let x = &inputs.state[0];
    let y = &inputs.state[1];
    let z = &inputs.state[2];
    let y_minus_x = subtract(runtime, y, x)?;
    let first = multiply(runtime, a, &y_minus_x)?;
    let yz = multiply(runtime, y, z)?;
    let dx = add(runtime, &first, &yz)?;
    let cx = multiply(runtime, c, x)?;
    let first_dy = add(runtime, &cx, y)?;
    let xz = multiply(runtime, x, z)?;
    let dy = subtract(runtime, &first_dy, &xz)?;
    let negative_b = negate(runtime, b)?;
    let bz = multiply(runtime, &negative_b, z)?;
    let xy = multiply(runtime, x, y)?;
    let dz = add(runtime, &bz, &xy)?;
    finish_tuple_step(runtime, [x, y, z], [&dx, &dy, &dz], dt)
}

fn rayleigh_benard_attractor<R: HostChaoticRuntime>(
    params: &[R::Value],
    inputs: &HostChaoticInputs<'_, R::Value>,
    runtime: &mut R,
) -> Result<R::Value, HostChaoticError<R::Error>> {
    let [sigma, r, b, dt] = params else {
        return Err(HostChaoticError::Invalid(
            "RayleighBenardAttractor 参数元数无效 / Invalid RayleighBenardAttractor parameters"
                .into(),
        ));
    };
    let x = &inputs.state[0];
    let y = &inputs.state[1];
    let z = &inputs.state[2];
    let negative_sigma = negate(runtime, sigma)?;
    let first = multiply(runtime, &negative_sigma, x)?;
    let sigma_y = multiply(runtime, sigma, y)?;
    let dx = add(runtime, &first, &sigma_y)?;
    let rx = multiply(runtime, r, x)?;
    let first_dy = subtract(runtime, &rx, y)?;
    let xz = multiply(runtime, x, z)?;
    let dy = subtract(runtime, &first_dy, &xz)?;
    let negative_b = negate(runtime, b)?;
    let bz = multiply(runtime, &negative_b, z)?;
    let xy = multiply(runtime, x, y)?;
    let dz = add(runtime, &bz, &xy)?;
    finish_tuple_step(runtime, [x, y, z], [&dx, &dy, &dz], dt)
}

fn thomas_cyclically_symmetric_attractor<R: HostChaoticRuntime>(
    params: &[R::Value],
    inputs: &HostChaoticInputs<'_, R::Value>,
    runtime: &mut R,
) -> Result<R::Value, HostChaoticError<R::Error>> {
    let [b, dt] = params else {
        return Err(HostChaoticError::Invalid(
            "ThomasCyclicallySymmetricAttractor 参数元数无效 / \
             Invalid ThomasCyclicallySymmetricAttractor parameters"
                .into(),
        ));
    };
    let x = &inputs.state[0];
    let y = &inputs.state[1];
    let z = &inputs.state[2];
    let sine_y = sine(runtime, y)?;
    let bx = multiply(runtime, b, x)?;
    let dx = subtract(runtime, &sine_y, &bx)?;
    let sine_z = sine(runtime, z)?;
    let by = multiply(runtime, b, y)?;
    let dy = subtract(runtime, &sine_z, &by)?;
    let sine_x = sine(runtime, x)?;
    let bz = multiply(runtime, b, z)?;
    let dz = subtract(runtime, &sine_x, &bz)?;
    finish_tuple_step(runtime, [x, y, z], [&dx, &dy, &dz], dt)
}

fn wang_sun_attractor<R: HostChaoticRuntime>(
    params: &[R::Value],
    inputs: &HostChaoticInputs<'_, R::Value>,
    runtime: &mut R,
) -> Result<R::Value, HostChaoticError<R::Error>> {
    let [a, b, c, d, dt] = params else {
        return Err(HostChaoticError::Invalid(
            "WangSunAttractor 参数元数无效 / Invalid WangSunAttractor parameters".into(),
        ));
    };
    let x = &inputs.state[0];
    let y = &inputs.state[1];
    let z = &inputs.state[2];
    let ax = multiply(runtime, a, x)?;
    let cy = multiply(runtime, c, y)?;
    let cyz = multiply(runtime, &cy, z)?;
    let dx = add(runtime, &ax, &cyz)?;
    let bx = multiply(runtime, b, x)?;
    let dy_term = multiply(runtime, d, y)?;
    let first_dy = add(runtime, &bx, &dy_term)?;
    let xz = multiply(runtime, x, z)?;
    let dy = subtract(runtime, &first_dy, &xz)?;
    let negative_z = negate(runtime, z)?;
    let xy = multiply(runtime, x, y)?;
    let dz = subtract(runtime, &negative_z, &xy)?;
    finish_tuple_step(runtime, [x, y, z], [&dx, &dy, &dz], dt)
}

fn wimol_banlue_attractor<R: HostChaoticRuntime>(
    params: &[R::Value],
    inputs: &HostChaoticInputs<'_, R::Value>,
    runtime: &mut R,
) -> Result<R::Value, HostChaoticError<R::Error>> {
    let [a, dt] = params else {
        return Err(HostChaoticError::Invalid(
            "WimolBanlueAttractor 参数元数无效 / Invalid WimolBanlueAttractor parameters".into(),
        ));
    };
    let x = &inputs.state[0];
    let y = &inputs.state[1];
    let z = &inputs.state[2];
    let dx = subtract(runtime, y, x)?;
    let negative_z = negate(runtime, z)?;
    let tangent = hyperbolic_tangent(runtime, x)?;
    let dy = multiply(runtime, &negative_z, &tangent)?;
    let negative_a = negate(runtime, a)?;
    let xy = multiply(runtime, x, y)?;
    let first_dz = add(runtime, &negative_a, &xy)?;
    let abs_y = absolute(runtime, y)?;
    let dz = add(runtime, &first_dz, &abs_y)?;
    finish_tuple_step(runtime, [x, y, z], [&dx, &dy, &dz], dt)
}

fn yu_wang_attractor<R: HostChaoticRuntime>(
    params: &[R::Value],
    inputs: &HostChaoticInputs<'_, R::Value>,
    runtime: &mut R,
) -> Result<R::Value, HostChaoticError<R::Error>> {
    let [a, b, c, dt] = params else {
        return Err(HostChaoticError::Invalid(
            "YuWangAttractor 参数元数无效 / Invalid YuWangAttractor parameters".into(),
        ));
    };
    let x = &inputs.state[0];
    let y = &inputs.state[1];
    let z = &inputs.state[2];
    let y_minus_x = subtract(runtime, y, x)?;
    let dx = multiply(runtime, a, &y_minus_x)?;
    let bx = multiply(runtime, b, x)?;
    let xz = multiply(runtime, x, z)?;
    let dy = subtract(runtime, &bx, &xz)?;
    let negative_c = negate(runtime, c)?;
    let cz = multiply(runtime, &negative_c, z)?;
    let xy = multiply(runtime, x, y)?;
    let dz = add(runtime, &cz, &xy)?;
    finish_tuple_step(runtime, [x, y, z], [&dx, &dy, &dz], dt)
}

fn arnolds_cat_map<R: HostChaoticRuntime>(
    params: &[R::Value],
    inputs: &HostChaoticInputs<'_, R::Value>,
    runtime: &mut R,
) -> Result<R::Value, HostChaoticError<R::Error>> {
    let [a, b, c, d] = params else {
        return Err(HostChaoticError::Invalid(
            "ArnoldsCatMap 参数元数无效 / Invalid ArnoldsCatMap parameters".into(),
        ));
    };
    let x = &inputs.state[0];
    let y = &inputs.state[1];

    let ax = multiply(runtime, a, x)?;
    let by = multiply(runtime, b, y)?;
    let first = add(runtime, &ax, &by)?;
    let cx = multiply(runtime, c, x)?;
    let dy = multiply(runtime, d, y)?;
    let second = add(runtime, &cx, &dy)?;
    let one = float(runtime, 1.0)?;
    let first = remainder(runtime, &first, &one)?;
    let second = remainder(runtime, &second, &one)?;
    numpy_array(runtime, vec![first, second])
}

fn bakers_map<R: HostChaoticRuntime>(
    params: &[R::Value],
    inputs: &HostChaoticInputs<'_, R::Value>,
    runtime: &mut R,
) -> Result<R::Value, HostChaoticError<R::Error>> {
    let [stretch] = params else {
        return Err(HostChaoticError::Invalid(
            "BakersMap 参数元数无效 / Invalid BakersMap parameters".into(),
        ));
    };
    let x = &inputs.state[0];
    let half = float(runtime, 0.5)?;
    let scaled = multiply(runtime, stretch, x)?;
    if less_than(runtime, x, &half)? {
        return Ok(scaled);
    }
    let one = float(runtime, 1.0)?;
    subtract(runtime, &scaled, &one)
}

fn bogdanov_map<R: HostChaoticRuntime>(
    params: &[R::Value],
    inputs: &HostChaoticInputs<'_, R::Value>,
    runtime: &mut R,
) -> Result<R::Value, HostChaoticError<R::Error>> {
    let [epsilon, k, mu] = params else {
        return Err(HostChaoticError::Invalid(
            "BogdanovMap 参数元数无效 / Invalid BogdanovMap parameters".into(),
        ));
    };
    let x = &inputs.state[0];
    let y = &inputs.state[1];

    let epsilon_y = multiply(runtime, epsilon, y)?;
    let first = add(runtime, y, &epsilon_y)?;
    let one = float(runtime, 1.0)?;
    let x_minus_one = subtract(runtime, x, &one)?;
    let kx = multiply(runtime, k, x)?;
    let quadratic = multiply(runtime, &kx, &x_minus_one)?;
    let second = add(runtime, &first, &quadratic)?;
    let mu_x = multiply(runtime, mu, x)?;
    let mixed = multiply(runtime, &mu_x, y)?;
    let new_y = add(runtime, &second, &mixed)?;
    let new_x = add(runtime, x, &new_y)?;
    numpy_array(runtime, vec![new_x, new_y])
}

fn brusselator<R: HostChaoticRuntime>(
    params: &[R::Value],
    inputs: &HostChaoticInputs<'_, R::Value>,
    runtime: &mut R,
) -> Result<R::Value, HostChaoticError<R::Error>> {
    let [a, b, dt] = params else {
        return Err(HostChaoticError::Invalid(
            "Brusselator 参数元数无效 / Invalid Brusselator parameters".into(),
        ));
    };
    let x = &inputs.state[0];
    let y = &inputs.state[1];
    let root = inputs.state_root.ok_or_else(|| {
        HostChaoticError::Invalid("缺少 Brusselator 状态根 / Missing Brusselator state root".into())
    })?;

    let one = float(runtime, 1.0)?;
    let b_plus_one = add(runtime, b, &one)?;
    let linear = multiply(runtime, &b_plus_one, x)?;
    let first = subtract(runtime, a, &linear)?;
    let two = integer(runtime, 2)?;
    let x_squared = power(runtime, x, &two)?;
    let quadratic = multiply(runtime, &x_squared, y)?;
    let dx = add(runtime, &first, &quadratic)?;

    let bx = multiply(runtime, b, x)?;
    let x_squared_again = power(runtime, x, &two)?;
    let quadratic_again = multiply(runtime, &x_squared_again, y)?;
    let dy = subtract(runtime, &bx, &quadratic_again)?;

    finish_vector(runtime, root, dt, vec![dx, dy])
}

fn bouali_attractor<R: HostChaoticRuntime>(
    params: &[R::Value],
    inputs: &HostChaoticInputs<'_, R::Value>,
    runtime: &mut R,
) -> Result<R::Value, HostChaoticError<R::Error>> {
    let [a, b, dt] = params else {
        return Err(HostChaoticError::Invalid(
            "BoualiAttractor 参数元数无效 / Invalid BoualiAttractor parameters".into(),
        ));
    };
    let x = &inputs.state[0];
    let y = &inputs.state[1];
    let z = &inputs.state[2];
    let root = inputs.state_root.ok_or_else(|| {
        HostChaoticError::Invalid(
            "缺少 BoualiAttractor 状态根 / Missing BoualiAttractor state root".into(),
        )
    })?;

    let four = float(runtime, 4.0)?;
    let four_minus_y = subtract(runtime, &four, y)?;
    let x_term = multiply(runtime, x, &four_minus_y)?;
    let a_z = multiply(runtime, a, z)?;
    let dx = add(runtime, &x_term, &a_z)?;

    let negative_y = negate(runtime, y)?;
    let one = float(runtime, 1.0)?;
    let two = integer(runtime, 2)?;
    let x_squared = power(runtime, x, &two)?;
    let one_minus_x_squared = subtract(runtime, &one, &x_squared)?;
    let dy = multiply(runtime, &negative_y, &one_minus_x_squared)?;

    let one_point_five = float(runtime, 1.5)?;
    let negative_x = negate(runtime, x)?;
    let b_z = multiply(runtime, b, z)?;
    let one_point_five_minus_b_z = subtract(runtime, &one_point_five, &b_z)?;
    let first_dz_term = multiply(runtime, &negative_x, &one_point_five_minus_b_z)?;
    let zero_point_zero_five = float(runtime, 0.05)?;
    let second_dz_term = multiply(runtime, &zero_point_zero_five, z)?;
    let dz = subtract(runtime, &first_dz_term, &second_dz_term)?;

    let increments = numpy_array(runtime, vec![dx, dy, dz])?;
    let scaled_increments = multiply(runtime, dt, &increments)?;
    add(runtime, root, &scaled_increments)
}

fn chuas_circuit<R: HostChaoticRuntime>(
    params: &[R::Value],
    inputs: &HostChaoticInputs<'_, R::Value>,
    runtime: &mut R,
) -> Result<R::Value, HostChaoticError<R::Error>> {
    let [alpha, beta, gamma, a, b, dt] = params else {
        return Err(HostChaoticError::Invalid(
            "ChuasCircuit 参数元数无效 / Invalid ChuasCircuit parameters".into(),
        ));
    };
    let x = &inputs.state[0];
    let y = &inputs.state[1];
    let z = &inputs.state[2];
    let root = inputs.state_root.ok_or_else(|| {
        HostChaoticError::Invalid(
            "缺少 ChuasCircuit 状态根 / Missing ChuasCircuit state root".into(),
        )
    })?;

    let one = float(runtime, 1.0)?;
    let x_plus_one = add(runtime, x, &one)?;
    let abs_plus = absolute(runtime, &x_plus_one)?;
    let x_minus_one = subtract(runtime, x, &one)?;
    let abs_minus = absolute(runtime, &x_minus_one)?;
    let abs_delta = subtract(runtime, &abs_plus, &abs_minus)?;
    let a_minus_b = subtract(runtime, a, b)?;
    let half = float(runtime, 0.5)?;
    let half_delta = multiply(runtime, &half, &a_minus_b)?;
    let correction = multiply(runtime, &half_delta, &abs_delta)?;
    let bx = multiply(runtime, b, x)?;
    let nonlinear = add(runtime, &bx, &correction)?;

    let y_minus_x = subtract(runtime, y, x)?;
    let inner = subtract(runtime, &y_minus_x, &nonlinear)?;
    let dx = multiply(runtime, alpha, &inner)?;
    let x_minus_y = subtract(runtime, x, y)?;
    let dy = add(runtime, &x_minus_y, z)?;
    let beta_y = multiply(runtime, beta, y)?;
    let gamma_z = multiply(runtime, gamma, z)?;
    let dz_sum = add(runtime, &beta_y, &gamma_z)?;
    let dz = negate(runtime, &dz_sum)?;

    let increments = numpy_array(runtime, vec![dx, dy, dz])?;
    let scaled_increments = multiply(runtime, dt, &increments)?;
    add(runtime, root, &scaled_increments)
}

fn circuit_chaotic<R: HostChaoticRuntime>(
    params: &[R::Value],
    inputs: &HostChaoticInputs<'_, R::Value>,
    runtime: &mut R,
) -> Result<R::Value, HostChaoticError<R::Error>> {
    let [alpha, beta, gamma, a, b, dt] = params else {
        return Err(HostChaoticError::Invalid(
            "CircuitChaotic 参数元数无效 / Invalid CircuitChaotic parameters".into(),
        ));
    };
    let x = &inputs.state[0];
    let y = &inputs.state[1];
    let z = &inputs.state[2];
    let root = inputs.state_root.ok_or_else(|| {
        HostChaoticError::Invalid(
            "缺少 CircuitChaotic 状态根 / Missing CircuitChaotic state root".into(),
        )
    })?;

    let bx = multiply(runtime, b, x)?;
    let a_minus_b = subtract(runtime, a, b)?;
    let half = float(runtime, 0.5)?;
    let half_delta = multiply(runtime, &half, &a_minus_b)?;
    let one = float(runtime, 1.0)?;
    let x_plus_one = add(runtime, x, &one)?;
    let abs_plus = absolute(runtime, &x_plus_one)?;
    let x_minus_one = subtract(runtime, x, &one)?;
    let abs_minus = absolute(runtime, &x_minus_one)?;
    let abs_delta = subtract(runtime, &abs_plus, &abs_minus)?;
    let correction = multiply(runtime, &half_delta, &abs_delta)?;
    let nonlinear = add(runtime, &bx, &correction)?;
    let y_minus_nonlinear = subtract(runtime, y, &nonlinear)?;
    let dx = multiply(runtime, alpha, &y_minus_nonlinear)?;

    let x_minus_y = subtract(runtime, x, y)?;
    let dy = add(runtime, &x_minus_y, z)?;
    let negative_beta = negate(runtime, beta)?;
    let beta_y = multiply(runtime, &negative_beta, y)?;
    let gamma_z = multiply(runtime, gamma, z)?;
    let dz = subtract(runtime, &beta_y, &gamma_z)?;

    finish_vector(runtime, root, dt, vec![dx, dy, dz])
}

fn complex_quadratic_polynomial<R: HostChaoticRuntime>(
    params: &[R::Value],
    inputs: &HostChaoticInputs<'_, R::Value>,
    runtime: &mut R,
) -> Result<R::Value, HostChaoticError<R::Error>> {
    let [c, _ci] = params else {
        return Err(HostChaoticError::Invalid(
            "ComplexQuadraticPolynomial 参数元数无效 / Invalid ComplexQuadraticPolynomial parameters"
                .into(),
        ));
    };
    let x = &inputs.state[0];
    let square = multiply(runtime, x, x)?;
    let linear = subtract(runtime, &square, x)?;
    add(runtime, &linear, c)
}

fn complex_quadratic_polynomial_complex<R: HostChaoticRuntime>(
    params: &[R::Value],
    inputs: &HostChaoticInputs<'_, R::Value>,
    runtime: &mut R,
) -> Result<R::Value, HostChaoticError<R::Error>> {
    let [cr, ci] = params else {
        return Err(HostChaoticError::Invalid(
            "ComplexQuadraticPolynomialComplex 参数元数无效 / Invalid ComplexQuadraticPolynomialComplex parameters"
                .into(),
        ));
    };
    let zr = &inputs.state[0];
    let zi = &inputs.state[1];

    let real_squared = multiply(runtime, zr, zr)?;
    let imaginary_squared = multiply(runtime, zi, zi)?;
    let real_difference = subtract(runtime, &real_squared, &imaginary_squared)?;
    let new_real = add(runtime, &real_difference, cr)?;

    let two = float(runtime, 2.0)?;
    let two_real = multiply(runtime, &two, zr)?;
    let product = multiply(runtime, &two_real, zi)?;
    let new_imaginary = add(runtime, &product, ci)?;
    tuple(runtime, vec![new_real, new_imaginary])
}

fn ikeda_map<R: HostChaoticRuntime>(
    params: &[R::Value],
    inputs: &HostChaoticInputs<'_, R::Value>,
    runtime: &mut R,
) -> Result<R::Value, HostChaoticError<R::Error>> {
    let [u] = params else {
        return Err(HostChaoticError::Invalid(
            "IkedaMap 参数元数无效 / Invalid IkedaMap parameters".into(),
        ));
    };
    let x = &inputs.state[0];
    let y = &inputs.state[1];

    let one = float(runtime, 1.0)?;
    let x_squared = multiply(runtime, x, x)?;
    let y_squared = multiply(runtime, y, y)?;
    let x_plus_y = add(runtime, &one, &x_squared)?;
    let denominator = add(runtime, &x_plus_y, &y_squared)?;
    let six = float(runtime, 6.0)?;
    let quotient = divide(runtime, &six, &denominator)?;
    let point_four = float(runtime, 0.4)?;
    let angle = subtract(runtime, &point_four, &quotient)?;
    let cosine = cosine(runtime, &angle)?;
    let sine = sine(runtime, &angle)?;

    let x_cosine = multiply(runtime, x, &cosine)?;
    let y_sine = multiply(runtime, y, &sine)?;
    let real_inner = subtract(runtime, &x_cosine, &y_sine)?;
    let real_scaled = multiply(runtime, u, &real_inner)?;
    let next_x = add(runtime, &one, &real_scaled)?;

    let x_sine = multiply(runtime, x, &sine)?;
    let y_cosine = multiply(runtime, y, &cosine)?;
    let imaginary_inner = add(runtime, &x_sine, &y_cosine)?;
    let next_y = multiply(runtime, u, &imaginary_inner)?;
    tuple(runtime, vec![next_x, next_y])
}

fn kaplan_yorke_map<R: HostChaoticRuntime>(
    params: &[R::Value],
    inputs: &HostChaoticInputs<'_, R::Value>,
    runtime: &mut R,
) -> Result<R::Value, HostChaoticError<R::Error>> {
    let [alpha] = params else {
        return Err(HostChaoticError::Invalid(
            "KaplanYorkeMap 参数元数无效 / Invalid KaplanYorkeMap parameters".into(),
        ));
    };
    let x = &inputs.state[0];
    let y = &inputs.state[1];
    let one = float(runtime, 1.0)?;

    let two = float(runtime, 2.0)?;
    let doubled = multiply(runtime, &two, x)?;
    let next_x = remainder(runtime, &doubled, &one)?;

    let four = float(runtime, 4.0)?;
    let pi = float(runtime, std::f64::consts::PI)?;
    let four_pi = multiply(runtime, &four, &pi)?;
    let angle = multiply(runtime, &four_pi, x)?;
    let wave = cosine(runtime, &angle)?;
    let contracted = multiply(runtime, alpha, y)?;
    let combined = add(runtime, &contracted, &wave)?;
    let next_y = remainder(runtime, &combined, &one)?;
    tuple(runtime, vec![next_x, next_y])
}

fn kicked_rotator<R: HostChaoticRuntime>(
    params: &[R::Value],
    inputs: &HostChaoticInputs<'_, R::Value>,
    runtime: &mut R,
) -> Result<R::Value, HostChaoticError<R::Error>> {
    let [k] = params else {
        return Err(HostChaoticError::Invalid(
            "KickedRotator 参数元数无效 / Invalid KickedRotator parameters".into(),
        ));
    };
    let theta = &inputs.state[0];
    let momentum = &inputs.state[1];
    let wave = sine(runtime, theta)?;
    let kick = multiply(runtime, k, &wave)?;
    let next_momentum = add(runtime, momentum, &kick)?;
    let next_theta = add(runtime, theta, &next_momentum)?;
    tuple(runtime, vec![next_theta, next_momentum])
}

fn lozi_map<R: HostChaoticRuntime>(
    params: &[R::Value],
    inputs: &HostChaoticInputs<'_, R::Value>,
    runtime: &mut R,
) -> Result<R::Value, HostChaoticError<R::Error>> {
    let [a, b] = params else {
        return Err(HostChaoticError::Invalid(
            "LoziMap 参数元数无效 / Invalid LoziMap parameters".into(),
        ));
    };
    let x = &inputs.state[0];
    let y = &inputs.state[1];
    let one = float(runtime, 1.0)?;
    let offset = add(runtime, &one, y)?;
    let absolute = absolute(runtime, x)?;
    let nonlinear = multiply(runtime, a, &absolute)?;
    let next_x = subtract(runtime, &offset, &nonlinear)?;
    let next_y = multiply(runtime, b, x)?;
    tuple(runtime, vec![next_x, next_y])
}

fn martin_iterate<R: HostChaoticRuntime>(
    params: &[R::Value],
    inputs: &HostChaoticInputs<'_, R::Value>,
    runtime: &mut R,
) -> Result<R::Value, HostChaoticError<R::Error>> {
    let [a] = params else {
        return Err(HostChaoticError::Invalid(
            "MartinIterate 参数元数无效 / Invalid MartinIterate parameters".into(),
        ));
    };
    let product = multiply(runtime, a, &inputs.state[0])?;
    sine(runtime, &product)
}

fn symplectic_map<R: HostChaoticRuntime>(
    params: &[R::Value],
    inputs: &HostChaoticInputs<'_, R::Value>,
    runtime: &mut R,
) -> Result<R::Value, HostChaoticError<R::Error>> {
    let [k] = params else {
        return Err(HostChaoticError::Invalid(
            "SymplecticMap 参数元数无效 / Invalid SymplecticMap parameters".into(),
        ));
    };
    let x = &inputs.state[0];
    let y = &inputs.state[1];
    let wave = sine(runtime, y)?;
    let kick = multiply(runtime, k, &wave)?;
    let next_x = add(runtime, x, &kick)?;
    let next_y = add(runtime, y, &next_x)?;
    tuple(runtime, vec![next_x, next_y])
}

fn thomas_attractor<R: HostChaoticRuntime>(
    params: &[R::Value],
    inputs: &HostChaoticInputs<'_, R::Value>,
    runtime: &mut R,
) -> Result<R::Value, HostChaoticError<R::Error>> {
    let [b, dt] = params else {
        return Err(HostChaoticError::Invalid(
            "ThomasAttractor 参数元数无效 / Invalid ThomasAttractor parameters".into(),
        ));
    };
    let x = &inputs.state[0];
    let y = &inputs.state[1];
    let z = &inputs.state[2];

    let sine_y = sine(runtime, y)?;
    let bx = multiply(runtime, b, x)?;
    let dx = subtract(runtime, &sine_y, &bx)?;
    let dx_dt = multiply(runtime, &dx, dt)?;
    let next_x = add(runtime, x, &dx_dt)?;

    let sine_z = sine(runtime, z)?;
    let by = multiply(runtime, b, y)?;
    let dy = subtract(runtime, &sine_z, &by)?;
    let dy_dt = multiply(runtime, &dy, dt)?;
    let next_y = add(runtime, y, &dy_dt)?;

    let sine_x = sine(runtime, x)?;
    let bz = multiply(runtime, b, z)?;
    let dz = subtract(runtime, &sine_x, &bz)?;
    let dz_dt = multiply(runtime, &dz, dt)?;
    let next_z = add(runtime, z, &dz_dt)?;
    tuple(runtime, vec![next_x, next_y, next_z])
}

fn van_der_pol_system<R: HostChaoticRuntime>(
    params: &[R::Value],
    inputs: &HostChaoticInputs<'_, R::Value>,
    runtime: &mut R,
) -> Result<R::Value, HostChaoticError<R::Error>> {
    let [mu, dt] = params else {
        return Err(HostChaoticError::Invalid(
            "VanDerPolSystem 参数元数无效 / Invalid VanDerPolSystem parameters".into(),
        ));
    };
    let x = &inputs.state[0];
    let y = &inputs.state[1];
    let dx_dt = multiply(runtime, y, dt)?;
    let next_x = add(runtime, x, &dx_dt)?;

    let one = integer(runtime, 1)?;
    let x_squared = multiply(runtime, x, x)?;
    let one_minus_square = subtract(runtime, &one, &x_squared)?;
    let damped = multiply(runtime, mu, &one_minus_square)?;
    let damped_y = multiply(runtime, &damped, y)?;
    let dy = subtract(runtime, &damped_y, x)?;
    let dy_dt = multiply(runtime, &dy, dt)?;
    let next_y = add(runtime, y, &dy_dt)?;
    tuple(runtime, vec![next_x, next_y])
}

fn zaslavskii_map<R: HostChaoticRuntime>(
    params: &[R::Value],
    inputs: &HostChaoticInputs<'_, R::Value>,
    runtime: &mut R,
) -> Result<R::Value, HostChaoticError<R::Error>> {
    let [epsilon, mu, r] = params else {
        return Err(HostChaoticError::Invalid(
            "ZaslavskiiMap 参数元数无效 / Invalid ZaslavskiiMap parameters".into(),
        ));
    };
    let x = &inputs.state[0];
    let y = &inputs.state[1];
    let two = integer(runtime, 2)?;
    let pi = float(runtime, std::f64::consts::PI)?;
    let two_pi = multiply(runtime, &two, &pi)?;
    let phase = multiply(runtime, &two_pi, x)?;
    let wave = cosine(runtime, &phase)?;

    let mu_y = multiply(runtime, mu, y)?;
    let one = integer(runtime, 1)?;
    let periodic = add(runtime, &one, &mu_y)?;
    let epsilon_periodic = multiply(runtime, epsilon, &periodic)?;
    let x_offset = add(runtime, x, &epsilon_periodic)?;
    let r_mu = multiply(runtime, r, mu)?;
    let r_mu_wave = multiply(runtime, &r_mu, &wave)?;
    let combined = add(runtime, &x_offset, &r_mu_wave)?;
    let modulus = integer(runtime, 1)?;
    let next_x = remainder(runtime, &combined, &modulus)?;

    let negative_r = negate(runtime, r)?;
    let damping = exponential(runtime, &negative_r)?;
    let epsilon_wave = multiply(runtime, epsilon, &wave)?;
    let y_offset = add(runtime, y, &epsilon_wave)?;
    let next_y = multiply(runtime, &damping, &y_offset)?;
    tuple(runtime, vec![next_x, next_y])
}

fn complex_squaring_map<R: HostChaoticRuntime>(
    params: &[R::Value],
    inputs: &HostChaoticInputs<'_, R::Value>,
    runtime: &mut R,
) -> Result<R::Value, HostChaoticError<R::Error>> {
    let [c] = params else {
        return Err(HostChaoticError::Invalid(
            "ComplexSquaringMap 参数元数无效 / Invalid ComplexSquaringMap parameters".into(),
        ));
    };
    let z = &inputs.state[0];
    let squared = multiply(runtime, z, z)?;
    add(runtime, &squared, c)
}

fn coupled_lorenz_attractor<R: HostChaoticRuntime>(
    params: &[R::Value],
    inputs: &HostChaoticInputs<'_, R::Value>,
    runtime: &mut R,
) -> Result<R::Value, HostChaoticError<R::Error>> {
    let [sigma, r, b, k, dt] = params else {
        return Err(HostChaoticError::Invalid(
            "CoupledLorenzAttractor 参数元数无效 / Invalid CoupledLorenzAttractor parameters"
                .into(),
        ));
    };
    let x1 = &inputs.state[0];
    let y1 = &inputs.state[1];
    let z1 = &inputs.state[2];
    let x2 = &inputs.state[3];
    let y2 = &inputs.state[4];
    let z2 = &inputs.state[5];

    let y1_minus_x1 = subtract(runtime, y1, x1)?;
    let dx1 = multiply(runtime, sigma, &y1_minus_x1)?;
    let r_x1 = multiply(runtime, r, x1)?;
    let first_dy1 = subtract(runtime, &r_x1, y1)?;
    let x1_z1 = multiply(runtime, x1, z1)?;
    let dy1 = subtract(runtime, &first_dy1, &x1_z1)?;
    let negative_b = negate(runtime, b)?;
    let negative_b_z1 = multiply(runtime, &negative_b, z1)?;
    let x1_y1 = multiply(runtime, x1, y1)?;
    let dz1 = add(runtime, &negative_b_z1, &x1_y1)?;

    let y2_minus_x2 = subtract(runtime, y2, x2)?;
    let sigma_term = multiply(runtime, sigma, &y2_minus_x2)?;
    let x1_minus_x2 = subtract(runtime, x1, x2)?;
    let coupling = multiply(runtime, k, &x1_minus_x2)?;
    let dx2 = add(runtime, &sigma_term, &coupling)?;
    let r_x2 = multiply(runtime, r, x2)?;
    let first_dy2 = subtract(runtime, &r_x2, y2)?;
    let x2_z2 = multiply(runtime, x2, z2)?;
    let dy2 = subtract(runtime, &first_dy2, &x2_z2)?;
    let negative_b = negate(runtime, b)?;
    let negative_b_z2 = multiply(runtime, &negative_b, z2)?;
    let x2_y2 = multiply(runtime, x2, y2)?;
    let dz2 = add(runtime, &negative_b_z2, &x2_y2)?;

    let dx1_dt = multiply(runtime, &dx1, dt)?;
    let next_x1 = add(runtime, x1, &dx1_dt)?;
    let dy1_dt = multiply(runtime, &dy1, dt)?;
    let next_y1 = add(runtime, y1, &dy1_dt)?;
    let dz1_dt = multiply(runtime, &dz1, dt)?;
    let next_z1 = add(runtime, z1, &dz1_dt)?;
    let dx2_dt = multiply(runtime, &dx2, dt)?;
    let next_x2 = add(runtime, x2, &dx2_dt)?;
    let dy2_dt = multiply(runtime, &dy2, dt)?;
    let next_y2 = add(runtime, y2, &dy2_dt)?;
    let dz2_dt = multiply(runtime, &dz2, dt)?;
    let next_z2 = add(runtime, z2, &dz2_dt)?;
    tuple(
        runtime,
        vec![next_x1, next_y1, next_z1, next_x2, next_y2, next_z2],
    )
}

fn double_pendulum_system<R: HostChaoticRuntime>(
    params: &[R::Value],
    inputs: &HostChaoticInputs<'_, R::Value>,
    runtime: &mut R,
) -> Result<R::Value, HostChaoticError<R::Error>> {
    let [m1, m2, l1, l2, g, dt] = params else {
        return Err(HostChaoticError::Invalid(
            "DoublePendulumSystem 参数元数无效 / Invalid DoublePendulumSystem parameters".into(),
        ));
    };
    let theta1 = &inputs.state[0];
    let omega1 = &inputs.state[1];
    let theta2 = &inputs.state[2];
    let omega2 = &inputs.state[3];

    let two = integer(runtime, 2)?;
    let delta = subtract(runtime, theta1, theta2)?;
    let sin_delta = sine(runtime, &delta)?;
    let cos_delta = cosine(runtime, &delta)?;

    let two_m1 = multiply(runtime, &two, m1)?;
    let two_m1_plus_m2 = add(runtime, &two_m1, m2)?;
    let two_delta = multiply(runtime, &two, &delta)?;
    let cos_two_delta = cosine(runtime, &two_delta)?;
    let m2_cos_two_delta = multiply(runtime, m2, &cos_two_delta)?;
    let denominator_inner = subtract(runtime, &two_m1_plus_m2, &m2_cos_two_delta)?;
    let den1 = multiply(runtime, l1, &denominator_inner)?;
    let l2_den1 = multiply(runtime, l2, &den1)?;
    let den2 = divide(runtime, &l2_den1, l1)?;

    let negative_g = negate(runtime, g)?;
    let negative_g_times_sum = multiply(runtime, &negative_g, &two_m1_plus_m2)?;
    let sin_theta1 = sine(runtime, theta1)?;
    let first_d_omega1 = multiply(runtime, &negative_g_times_sum, &sin_theta1)?;

    let m2_g = multiply(runtime, m2, g)?;
    let two_theta2 = multiply(runtime, &two, theta2)?;
    let theta1_minus_two_theta2 = subtract(runtime, theta1, &two_theta2)?;
    let sin_difference = sine(runtime, &theta1_minus_two_theta2)?;
    let second_d_omega1 = multiply(runtime, &m2_g, &sin_difference)?;
    let sum_d_omega1 = subtract(runtime, &first_d_omega1, &second_d_omega1)?;

    let omega2_squared = multiply(runtime, omega2, omega2)?;
    let omega2_l2 = multiply(runtime, &omega2_squared, l2)?;
    let omega1_squared = multiply(runtime, omega1, omega1)?;
    let omega1_l1 = multiply(runtime, &omega1_squared, l1)?;
    let omega1_l1_cos = multiply(runtime, &omega1_l1, &cos_delta)?;
    let third_inner = add(runtime, &omega2_l2, &omega1_l1_cos)?;
    let two_sin_delta = multiply(runtime, &two, &sin_delta)?;
    let two_sin_delta_m2 = multiply(runtime, &two_sin_delta, m2)?;
    let third_d_omega1 = multiply(runtime, &two_sin_delta_m2, &third_inner)?;
    let d_omega1_numerator = subtract(runtime, &sum_d_omega1, &third_d_omega1)?;
    let d_omega1 = divide(runtime, &d_omega1_numerator, &den1)?;

    let omega1_squared = multiply(runtime, omega1, omega1)?;
    let omega1_l1 = multiply(runtime, &omega1_squared, l1)?;
    let m1_plus_m2 = add(runtime, m1, m2)?;
    let first_d_omega2 = multiply(runtime, &omega1_l1, &m1_plus_m2)?;
    let m1_plus_m2 = add(runtime, m1, m2)?;
    let g_times_mass = multiply(runtime, g, &m1_plus_m2)?;
    let cos_theta1 = cosine(runtime, theta1)?;
    let second_d_omega2 = multiply(runtime, &g_times_mass, &cos_theta1)?;
    let first_two_d_omega2 = add(runtime, &first_d_omega2, &second_d_omega2)?;
    let omega2_squared = multiply(runtime, omega2, omega2)?;
    let omega2_l2 = multiply(runtime, &omega2_squared, l2)?;
    let omega2_l2_m2 = multiply(runtime, &omega2_l2, m2)?;
    let third_d_omega2 = multiply(runtime, &omega2_l2_m2, &cos_delta)?;
    let second_two_d_omega2 = add(runtime, &first_two_d_omega2, &third_d_omega2)?;
    let two_sin_delta = multiply(runtime, &two, &sin_delta)?;
    let d_omega2_numerator = multiply(runtime, &two_sin_delta, &second_two_d_omega2)?;
    let d_omega2 = divide(runtime, &d_omega2_numerator, &den2)?;

    let omega1_dt = multiply(runtime, omega1, dt)?;
    let next_theta1 = add(runtime, theta1, &omega1_dt)?;
    let d_omega1_dt = multiply(runtime, &d_omega1, dt)?;
    let next_omega1 = add(runtime, omega1, &d_omega1_dt)?;
    let omega2_dt = multiply(runtime, omega2, dt)?;
    let next_theta2 = add(runtime, theta2, &omega2_dt)?;
    let d_omega2_dt = multiply(runtime, &d_omega2, dt)?;
    let next_omega2 = add(runtime, omega2, &d_omega2_dt)?;
    tuple(
        runtime,
        vec![next_theta1, next_omega1, next_theta2, next_omega2],
    )
}

fn burke_shaw_attractor<R: HostChaoticRuntime>(
    params: &[R::Value],
    inputs: &HostChaoticInputs<'_, R::Value>,
    runtime: &mut R,
) -> Result<R::Value, HostChaoticError<R::Error>> {
    let [s, v, dt] = params else {
        return Err(HostChaoticError::Invalid(
            "BurkeShawAttractor 参数元数无效 / Invalid BurkeShawAttractor parameters".into(),
        ));
    };
    let x = &inputs.state[0];
    let y = &inputs.state[1];
    let z = &inputs.state[2];
    let root = inputs.state_root.ok_or_else(|| {
        HostChaoticError::Invalid(
            "缺少 BurkeShawAttractor 状态根 / Missing BurkeShawAttractor state root".into(),
        )
    })?;

    let negative_s = negate(runtime, s)?;
    let x_plus_y = add(runtime, x, y)?;
    let dx = multiply(runtime, &negative_s, &x_plus_y)?;

    let negative_y = negate(runtime, y)?;
    let sx = multiply(runtime, s, x)?;
    let sxz = multiply(runtime, &sx, z)?;
    let dy = subtract(runtime, &negative_y, &sxz)?;

    let sx_dz = multiply(runtime, s, x)?;
    let sxy = multiply(runtime, &sx_dz, y)?;
    let dz = add(runtime, &sxy, v)?;

    finish_vector(runtime, root, dt, vec![dx, dy, dz])
}

fn chen_celikovsky_attractor<R: HostChaoticRuntime>(
    params: &[R::Value],
    inputs: &HostChaoticInputs<'_, R::Value>,
    runtime: &mut R,
) -> Result<R::Value, HostChaoticError<R::Error>> {
    let [a, b, c, dt] = params else {
        return Err(HostChaoticError::Invalid(
            "ChenCelikovskyAttractor 参数元数无效 / Invalid ChenCelikovskyAttractor parameters"
                .into(),
        ));
    };
    let x = &inputs.state[0];
    let y = &inputs.state[1];
    let z = &inputs.state[2];
    let root = inputs.state_root.ok_or_else(|| {
        HostChaoticError::Invalid(
            "缺少 ChenCelikovskyAttractor 状态根 / Missing ChenCelikovskyAttractor state root"
                .into(),
        )
    })?;

    let y_minus_x = subtract(runtime, y, x)?;
    let dx = multiply(runtime, a, &y_minus_x)?;

    let negative_x = negate(runtime, x)?;
    let negative_x_z = multiply(runtime, &negative_x, z)?;
    let cy = multiply(runtime, c, y)?;
    let dy = add(runtime, &negative_x_z, &cy)?;

    let xy = multiply(runtime, x, y)?;
    let bz = multiply(runtime, b, z)?;
    let dz = subtract(runtime, &xy, &bz)?;

    finish_vector(runtime, root, dt, vec![dx, dy, dz])
}

fn chen_lee_attractor<R: HostChaoticRuntime>(
    params: &[R::Value],
    inputs: &HostChaoticInputs<'_, R::Value>,
    runtime: &mut R,
) -> Result<R::Value, HostChaoticError<R::Error>> {
    let [a, b, c, dt] = params else {
        return Err(HostChaoticError::Invalid(
            "ChenLeeAttractor 参数元数无效 / Invalid ChenLeeAttractor parameters".into(),
        ));
    };
    let x = &inputs.state[0];
    let y = &inputs.state[1];
    let z = &inputs.state[2];
    let root = inputs.state_root.ok_or_else(|| {
        HostChaoticError::Invalid(
            "缺少 ChenLeeAttractor 状态根 / Missing ChenLeeAttractor state root".into(),
        )
    })?;

    let ax = multiply(runtime, a, x)?;
    let yz = multiply(runtime, y, z)?;
    let dx = subtract(runtime, &ax, &yz)?;

    let by = multiply(runtime, b, y)?;
    let xz = multiply(runtime, x, z)?;
    let dy = add(runtime, &by, &xz)?;

    let cz = multiply(runtime, c, z)?;
    let xy = multiply(runtime, x, y)?;
    let three = float(runtime, 3.0)?;
    let xy_over_three = divide(runtime, &xy, &three)?;
    let dz = add(runtime, &cz, &xy_over_three)?;

    finish_vector(runtime, root, dt, vec![dx, dy, dz])
}

fn chen_system<R: HostChaoticRuntime>(
    params: &[R::Value],
    inputs: &HostChaoticInputs<'_, R::Value>,
    runtime: &mut R,
) -> Result<R::Value, HostChaoticError<R::Error>> {
    let [a, b, c, dt] = params else {
        return Err(HostChaoticError::Invalid(
            "ChenSystem 参数元数无效 / Invalid ChenSystem parameters".into(),
        ));
    };
    let x = &inputs.state[0];
    let y = &inputs.state[1];
    let z = &inputs.state[2];
    let root = inputs.state_root.ok_or_else(|| {
        HostChaoticError::Invalid("缺少 ChenSystem 状态根 / Missing ChenSystem state root".into())
    })?;

    let y_minus_x = subtract(runtime, y, x)?;
    let dx = multiply(runtime, a, &y_minus_x)?;

    let c_minus_a = subtract(runtime, c, a)?;
    let c_minus_a_x = multiply(runtime, &c_minus_a, x)?;
    let xz = multiply(runtime, x, z)?;
    let first_dy = subtract(runtime, &c_minus_a_x, &xz)?;
    let cy = multiply(runtime, c, y)?;
    let dy = add(runtime, &first_dy, &cy)?;

    let xy = multiply(runtime, x, y)?;
    let bz = multiply(runtime, b, z)?;
    let dz = subtract(runtime, &xy, &bz)?;

    finish_vector(runtime, root, dt, vec![dx, dy, dz])
}

fn chua_circuit<R: HostChaoticRuntime>(
    params: &[R::Value],
    inputs: &HostChaoticInputs<'_, R::Value>,
    runtime: &mut R,
) -> Result<R::Value, HostChaoticError<R::Error>> {
    let [alpha, beta, m0, m1, dt] = params else {
        return Err(HostChaoticError::Invalid(
            "ChuaCircuit 参数元数无效 / Invalid ChuaCircuit parameters".into(),
        ));
    };
    let v1 = &inputs.state[0];
    let v2 = &inputs.state[1];
    let current = &inputs.state[2];
    let root = inputs.state_root.ok_or_else(|| {
        HostChaoticError::Invalid("缺少 ChuaCircuit 状态根 / Missing ChuaCircuit state root".into())
    })?;

    let v2_minus_v1 = subtract(runtime, v2, v1)?;

    let m1_v1 = multiply(runtime, m1, v1)?;
    let m0_minus_m1 = subtract(runtime, m0, m1)?;
    let half = float(runtime, 0.5)?;
    let half_slope = multiply(runtime, &half, &m0_minus_m1)?;
    let one = float(runtime, 1.0)?;
    let v1_plus_one = add(runtime, v1, &one)?;
    let abs_plus = absolute(runtime, &v1_plus_one)?;
    let v1_minus_one = subtract(runtime, v1, &one)?;
    let abs_minus = absolute(runtime, &v1_minus_one)?;
    let abs_difference = subtract(runtime, &abs_plus, &abs_minus)?;
    let nonlinear_correction = multiply(runtime, &half_slope, &abs_difference)?;
    let nonlinear = add(runtime, &m1_v1, &nonlinear_correction)?;

    let inner_dv1 = subtract(runtime, &v2_minus_v1, &nonlinear)?;
    let dv1 = multiply(runtime, alpha, &inner_dv1)?;

    let v1_minus_v2 = subtract(runtime, v1, v2)?;
    let dv2 = add(runtime, &v1_minus_v2, current)?;

    let negative_beta = negate(runtime, beta)?;
    let di_current = multiply(runtime, &negative_beta, v2)?;

    finish_vector(runtime, root, dt, vec![dv1, dv2, di_current])
}

fn dequan_li_attractor<R: HostChaoticRuntime>(
    params: &[R::Value],
    inputs: &HostChaoticInputs<'_, R::Value>,
    runtime: &mut R,
) -> Result<R::Value, HostChaoticError<R::Error>> {
    let [a, d, k, f, c, e, dt] = params else {
        return Err(HostChaoticError::Invalid(
            "DequanLiAttractor 参数元数无效 / Invalid DequanLiAttractor parameters".into(),
        ));
    };
    let x = &inputs.state[0];
    let y = &inputs.state[1];
    let z = &inputs.state[2];

    let y_minus_x = subtract(runtime, y, x)?;
    let a_y_minus_x = multiply(runtime, a, &y_minus_x)?;
    let dx_term = multiply(runtime, d, x)?;
    let dx_term = multiply(runtime, &dx_term, z)?;
    let dx = add(runtime, &a_y_minus_x, &dx_term)?;

    let kx = multiply(runtime, k, x)?;
    let fy = multiply(runtime, f, y)?;
    let first_dy = add(runtime, &kx, &fy)?;
    let xz = multiply(runtime, x, z)?;
    let dy = subtract(runtime, &first_dy, &xz)?;

    let cz = multiply(runtime, c, z)?;
    let xy = multiply(runtime, x, y)?;
    let first_dz = add(runtime, &cz, &xy)?;
    let ex = multiply(runtime, e, x)?;
    let exx = multiply(runtime, &ex, x)?;
    let dz = subtract(runtime, &first_dz, &exx)?;

    finish_tuple_step(runtime, [x, y, z], [&dx, &dy, &dz], dt)
}

fn duffing_equation<R: HostChaoticRuntime>(
    params: &[R::Value],
    inputs: &HostChaoticInputs<'_, R::Value>,
    runtime: &mut R,
) -> Result<R::Value, HostChaoticError<R::Error>> {
    let [delta, alpha, beta, gamma, omega, dt] = params else {
        return Err(HostChaoticError::Invalid(
            "DuffingEquation 参数元数无效 / Invalid DuffingEquation parameters".into(),
        ));
    };
    let x = &inputs.state[0];
    let y = &inputs.state[1];
    let time = &inputs.state[2];
    let dx = y.clone();

    let negative_delta = negate(runtime, delta)?;
    let delta_y = multiply(runtime, &negative_delta, y)?;
    let alpha_x = multiply(runtime, alpha, x)?;
    let first_dy = subtract(runtime, &delta_y, &alpha_x)?;
    let beta_x = multiply(runtime, beta, x)?;
    let beta_xx = multiply(runtime, &beta_x, x)?;
    let beta_xxx = multiply(runtime, &beta_xx, x)?;
    let second_dy = subtract(runtime, &first_dy, &beta_xxx)?;
    let omega_t = multiply(runtime, omega, time)?;
    let forcing_wave = cosine(runtime, &omega_t)?;
    let forcing = multiply(runtime, gamma, &forcing_wave)?;
    let dy = add(runtime, &second_dy, &forcing)?;

    let dx_dt = multiply(runtime, &dx, dt)?;
    let next_x = add(runtime, x, &dx_dt)?;
    let dy_dt = multiply(runtime, &dy, dt)?;
    let next_y = add(runtime, y, &dy_dt)?;
    let next_time = add(runtime, time, dt)?;
    tuple(runtime, vec![next_x, next_y, next_time])
}

fn duffing_map<R: HostChaoticRuntime>(
    params: &[R::Value],
    inputs: &HostChaoticInputs<'_, R::Value>,
    runtime: &mut R,
) -> Result<R::Value, HostChaoticError<R::Error>> {
    let [a, b] = params else {
        return Err(HostChaoticError::Invalid(
            "DuffingMap 参数元数无效 / Invalid DuffingMap parameters".into(),
        ));
    };
    let x = &inputs.state[0];
    let y = &inputs.state[1];

    let next_x = y.clone();
    let negative_b = negate(runtime, b)?;
    let negative_b_x = multiply(runtime, &negative_b, x)?;
    let ay = multiply(runtime, a, y)?;
    let first = add(runtime, &negative_b_x, &ay)?;
    let yy = multiply(runtime, y, y)?;
    let yyy = multiply(runtime, &yy, y)?;
    let next_y = subtract(runtime, &first, &yyy)?;
    tuple(runtime, vec![next_x, next_y])
}

fn finance_attractor<R: HostChaoticRuntime>(
    params: &[R::Value],
    inputs: &HostChaoticInputs<'_, R::Value>,
    runtime: &mut R,
) -> Result<R::Value, HostChaoticError<R::Error>> {
    let [a, b, c, dt] = params else {
        return Err(HostChaoticError::Invalid(
            "FinanceAttractor 参数元数无效 / Invalid FinanceAttractor parameters".into(),
        ));
    };
    let x = &inputs.state[0];
    let y = &inputs.state[1];
    let z = &inputs.state[2];

    let one = float(runtime, 1.0)?;
    let inverse_b = divide(runtime, &one, b)?;
    let inverse_b_minus_a = subtract(runtime, &inverse_b, a)?;
    let first_dx = multiply(runtime, &inverse_b_minus_a, x)?;
    let first_dx = add(runtime, &first_dx, z)?;
    let xy = multiply(runtime, x, y)?;
    let dx = add(runtime, &first_dx, &xy)?;

    let negative_b = negate(runtime, b)?;
    let negative_b_y = multiply(runtime, &negative_b, y)?;
    let xx = multiply(runtime, x, x)?;
    let dy = subtract(runtime, &negative_b_y, &xx)?;

    let negative_x = negate(runtime, x)?;
    let cz = multiply(runtime, c, z)?;
    let dz = subtract(runtime, &negative_x, &cz)?;

    finish_tuple_step(runtime, [x, y, z], [&dx, &dy, &dz], dt)
}

fn genesio_tesi_attractor<R: HostChaoticRuntime>(
    params: &[R::Value],
    inputs: &HostChaoticInputs<'_, R::Value>,
    runtime: &mut R,
) -> Result<R::Value, HostChaoticError<R::Error>> {
    let [a, b, c, dt] = params else {
        return Err(HostChaoticError::Invalid(
            "GenesioTesiAttractor 参数元数无效 / Invalid GenesioTesiAttractor parameters".into(),
        ));
    };
    let x = &inputs.state[0];
    let y = &inputs.state[1];
    let z = &inputs.state[2];
    let dx = y.clone();
    let dy = z.clone();

    let negative_c = negate(runtime, c)?;
    let negative_c_z = multiply(runtime, &negative_c, z)?;
    let b_y = multiply(runtime, b, y)?;
    let first_dz = subtract(runtime, &negative_c_z, &b_y)?;
    let a_x = multiply(runtime, a, x)?;
    let second_dz = subtract(runtime, &first_dz, &a_x)?;
    let xx = multiply(runtime, x, x)?;
    let dz = add(runtime, &second_dz, &xx)?;

    finish_tuple_step(runtime, [x, y, z], [&dx, &dy, &dz], dt)
}

fn gingerbreadman_map<R: HostChaoticRuntime>(
    _params: &[R::Value],
    inputs: &HostChaoticInputs<'_, R::Value>,
    runtime: &mut R,
) -> Result<R::Value, HostChaoticError<R::Error>> {
    let x = &inputs.state[0];
    let y = &inputs.state[1];
    let one = float(runtime, 1.0)?;
    let one_minus_y = subtract(runtime, &one, y)?;
    let abs_x = absolute(runtime, x)?;
    let next_x = add(runtime, &one_minus_y, &abs_x)?;
    tuple(runtime, vec![next_x, x.clone()])
}

fn halvorsen_attractor<R: HostChaoticRuntime>(
    params: &[R::Value],
    inputs: &HostChaoticInputs<'_, R::Value>,
    runtime: &mut R,
) -> Result<R::Value, HostChaoticError<R::Error>> {
    let [a, dt] = params else {
        return Err(HostChaoticError::Invalid(
            "HalvorsenAttractor 参数元数无效 / Invalid HalvorsenAttractor parameters".into(),
        ));
    };
    let x = &inputs.state[0];
    let y = &inputs.state[1];
    let z = &inputs.state[2];

    let negative_a_x = negate(runtime, a)?;
    let negative_a_x = multiply(runtime, &negative_a_x, x)?;
    let four = float(runtime, 4.0)?;
    let four_y = multiply(runtime, &four, y)?;
    let first_dx = subtract(runtime, &negative_a_x, &four_y)?;
    let four_z = multiply(runtime, &four, z)?;
    let second_dx = subtract(runtime, &first_dx, &four_z)?;
    let yy = multiply(runtime, y, y)?;
    let dx = subtract(runtime, &second_dx, &yy)?;

    let negative_a_y = negate(runtime, a)?;
    let negative_a_y = multiply(runtime, &negative_a_y, y)?;
    let four_z = multiply(runtime, &four, z)?;
    let first_dy = subtract(runtime, &negative_a_y, &four_z)?;
    let four_x = multiply(runtime, &four, x)?;
    let second_dy = subtract(runtime, &first_dy, &four_x)?;
    let zz = multiply(runtime, z, z)?;
    let dy = subtract(runtime, &second_dy, &zz)?;

    let negative_a_z = negate(runtime, a)?;
    let negative_a_z = multiply(runtime, &negative_a_z, z)?;
    let four_x = multiply(runtime, &four, x)?;
    let first_dz = subtract(runtime, &negative_a_z, &four_x)?;
    let four_y = multiply(runtime, &four, y)?;
    let second_dz = subtract(runtime, &first_dz, &four_y)?;
    let xx = multiply(runtime, x, x)?;
    let dz = subtract(runtime, &second_dz, &xx)?;

    finish_tuple_step(runtime, [x, y, z], [&dx, &dy, &dz], dt)
}

fn henon_map<R: HostChaoticRuntime>(
    params: &[R::Value],
    inputs: &HostChaoticInputs<'_, R::Value>,
    runtime: &mut R,
) -> Result<R::Value, HostChaoticError<R::Error>> {
    let [a, b] = params else {
        return Err(HostChaoticError::Invalid(
            "HenonMap 参数元数无效 / Invalid HenonMap parameters".into(),
        ));
    };
    let x = &inputs.state[0];
    let y = &inputs.state[1];

    let ax = multiply(runtime, a, x)?;
    let axx = multiply(runtime, &ax, x)?;
    let one = float(runtime, 1.0)?;
    let first = subtract(runtime, &one, &axx)?;
    let next_x = add(runtime, &first, y)?;
    let next_y = multiply(runtime, b, x)?;
    tuple(runtime, vec![next_x, next_y])
}

fn hindmarsh_rose_model<R: HostChaoticRuntime>(
    params: &[R::Value],
    inputs: &HostChaoticInputs<'_, R::Value>,
    runtime: &mut R,
) -> Result<R::Value, HostChaoticError<R::Error>> {
    let [a, b, c, d, r, s, x0, external, dt] = params else {
        return Err(HostChaoticError::Invalid(
            "HindmarshRoseModel 参数元数无效 / Invalid HindmarshRoseModel parameters".into(),
        ));
    };
    let x = &inputs.state[0];
    let y = &inputs.state[1];
    let z = &inputs.state[2];

    let ax = multiply(runtime, a, x)?;
    let axx = multiply(runtime, &ax, x)?;
    let axxx = multiply(runtime, &axx, x)?;
    let first_dx = subtract(runtime, y, &axxx)?;
    let bx = multiply(runtime, b, x)?;
    let bxx = multiply(runtime, &bx, x)?;
    let second_dx = add(runtime, &first_dx, &bxx)?;
    let third_dx = subtract(runtime, &second_dx, z)?;
    let dx = add(runtime, &third_dx, external)?;

    let dx_product = multiply(runtime, d, x)?;
    let dxx = multiply(runtime, &dx_product, x)?;
    let first_dy = subtract(runtime, c, &dxx)?;
    let dy = subtract(runtime, &first_dy, y)?;

    let x_minus_x0 = subtract(runtime, x, x0)?;
    let s_x = multiply(runtime, s, &x_minus_x0)?;
    let inside_dz = subtract(runtime, &s_x, z)?;
    let dz = multiply(runtime, r, &inside_dz)?;

    finish_tuple_step(runtime, [x, y, z], [&dx, &dy, &dz], dt)
}

fn interval_exchange_transformation<R: HostChaoticRuntime>(
    params: &[R::Value],
    inputs: &HostChaoticInputs<'_, R::Value>,
    runtime: &mut R,
) -> Result<R::Value, HostChaoticError<R::Error>> {
    let [endpoints, permutation] = params else {
        return Err(HostChaoticError::Invalid(
            "IntervalExchangeTransformation 参数元数无效 / \
             Invalid IntervalExchangeTransformation parameters"
                .into(),
        ));
    };
    let x = &inputs.state[0];
    let count = length(runtime, permutation)?;
    for offset in 0..count {
        let offset = i128::try_from(offset).map_err(|_| {
            HostChaoticError::Invalid(
                "区间交换索引超出平台上限 / Interval-exchange index exceeds the platform limit"
                    .into(),
            )
        })?;
        let lower = item(runtime, endpoints, offset)?;
        if !less_equal(runtime, &lower, x)? {
            continue;
        }
        let upper = item(runtime, endpoints, offset + 1)?;
        if !less_than(runtime, x, &upper)? {
            continue;
        }
        let permutation_item = item(runtime, permutation, offset)?;
        let endpoint_index = index(runtime, &permutation_item)?;
        let target = item(runtime, endpoints, endpoint_index)?;
        let shifted = add(runtime, &target, x)?;
        return subtract(runtime, &shifted, &lower);
    }
    Ok(x.clone())
}

fn lorenz96_model<R: HostChaoticRuntime>(
    params: &[R::Value],
    inputs: &HostChaoticInputs<'_, R::Value>,
    runtime: &mut R,
) -> Result<R::Value, HostChaoticError<R::Error>> {
    let [_, forcing, dt] = params else {
        return Err(HostChaoticError::Invalid(
            "Lorenz96Model 参数元数无效 / Invalid Lorenz96Model parameters".into(),
        ));
    };
    let mut derivatives = Vec::new();
    derivatives
        .try_reserve_exact(inputs.state.len())
        .map_err(|_| {
            HostChaoticError::Invalid(
                "Lorenz96Model 状态分配失败 / Failed to allocate Lorenz96Model state".into(),
            )
        })?;
    let size = inputs.state.len();
    for i in 0..size {
        let ip1 = (i + 1) % size;
        let im1 = (i + size - 1) % size;
        let im2 = (i + size - 2) % size;
        let difference = subtract(runtime, &inputs.state[ip1], &inputs.state[im2])?;
        let product = multiply(runtime, &difference, &inputs.state[im1])?;
        let first = subtract(runtime, &product, &inputs.state[i])?;
        derivatives.push(add(runtime, &first, forcing)?);
    }

    let mut result = Vec::new();
    result.try_reserve_exact(size).map_err(|_| {
        HostChaoticError::Invalid(
            "Lorenz96Model 结果分配失败 / Failed to allocate Lorenz96Model result".into(),
        )
    })?;
    for (value, derivative) in inputs.state.iter().zip(&derivatives) {
        let scaled = multiply(runtime, derivative, dt)?;
        result.push(add(runtime, value, &scaled)?);
    }
    tuple(runtime, result)
}

fn lorenz84_model<R: HostChaoticRuntime>(
    params: &[R::Value],
    inputs: &HostChaoticInputs<'_, R::Value>,
    runtime: &mut R,
) -> Result<R::Value, HostChaoticError<R::Error>> {
    let [a, b, f_parameter, g, dt] = params else {
        return Err(HostChaoticError::Invalid(
            "Lorenz84Model 参数元数无效 / Invalid Lorenz84Model parameters".into(),
        ));
    };
    let x = &inputs.state[0];
    let y = &inputs.state[1];
    let z = &inputs.state[2];

    let negative_y = negate(runtime, y)?;
    let negative_yy = multiply(runtime, &negative_y, y)?;
    let zz = multiply(runtime, z, z)?;
    let first_dx = subtract(runtime, &negative_yy, &zz)?;
    let ax = multiply(runtime, a, x)?;
    let second_dx = subtract(runtime, &first_dx, &ax)?;
    let af = multiply(runtime, a, f_parameter)?;
    let dx = add(runtime, &second_dx, &af)?;

    let xy = multiply(runtime, x, y)?;
    let bx = multiply(runtime, b, x)?;
    let bxz = multiply(runtime, &bx, z)?;
    let first_dy = subtract(runtime, &xy, &bxz)?;
    let second_dy = subtract(runtime, &first_dy, y)?;
    let dy = add(runtime, &second_dy, g)?;

    let bx_dz = multiply(runtime, b, x)?;
    let bxy = multiply(runtime, &bx_dz, y)?;
    let xz = multiply(runtime, x, z)?;
    let first_dz = add(runtime, &bxy, &xz)?;
    let dz = subtract(runtime, &first_dz, z)?;

    finish_tuple_step(runtime, [x, y, z], [&dx, &dy, &dz], dt)
}

fn lorenz_system<R: HostChaoticRuntime>(
    params: &[R::Value],
    inputs: &HostChaoticInputs<'_, R::Value>,
    runtime: &mut R,
) -> Result<R::Value, HostChaoticError<R::Error>> {
    let [sigma, rho, beta, dt] = params else {
        return Err(HostChaoticError::Invalid(
            "LorenzSystem 参数元数无效 / Invalid LorenzSystem parameters".into(),
        ));
    };
    let x = &inputs.state[0];
    let y = &inputs.state[1];
    let z = &inputs.state[2];

    let y_minus_x = subtract(runtime, y, x)?;
    let dx = multiply(runtime, sigma, &y_minus_x)?;

    let rho_x = multiply(runtime, rho, x)?;
    let first_dy = subtract(runtime, &rho_x, y)?;
    let xz = multiply(runtime, x, z)?;
    let dy = subtract(runtime, &first_dy, &xz)?;

    let xy = multiply(runtime, x, y)?;
    let beta_z = multiply(runtime, beta, z)?;
    let dz = subtract(runtime, &xy, &beta_z)?;

    finish_tuple_step(runtime, [x, y, z], [&dx, &dy, &dz], dt)
}

fn lorenz_stenflo_attractor<R: HostChaoticRuntime>(
    params: &[R::Value],
    inputs: &HostChaoticInputs<'_, R::Value>,
    runtime: &mut R,
) -> Result<R::Value, HostChaoticError<R::Error>> {
    let [a, b, c, d, dt] = params else {
        return Err(HostChaoticError::Invalid(
            "LorenzStenfloAttractor 参数元数无效 / Invalid LorenzStenfloAttractor parameters"
                .into(),
        ));
    };
    let x = &inputs.state[0];
    let y = &inputs.state[1];
    let z = &inputs.state[2];
    let w = &inputs.state[3];

    let y_minus_x = subtract(runtime, y, x)?;
    let a_y_minus_x = multiply(runtime, a, &y_minus_x)?;
    let dw = multiply(runtime, d, w)?;
    let dx = add(runtime, &a_y_minus_x, &dw)?;

    let c_minus_z = subtract(runtime, c, z)?;
    let x_c_minus_z = multiply(runtime, x, &c_minus_z)?;
    let dy = subtract(runtime, &x_c_minus_z, y)?;

    let xy = multiply(runtime, x, y)?;
    let bz = multiply(runtime, b, z)?;
    let dz = subtract(runtime, &xy, &bz)?;

    let negative_x = negate(runtime, x)?;
    let aw = multiply(runtime, a, w)?;
    let dw_value = subtract(runtime, &negative_x, &aw)?;

    let dx_dt = multiply(runtime, &dx, dt)?;
    let next_x = add(runtime, x, &dx_dt)?;
    let dy_dt = multiply(runtime, &dy, dt)?;
    let next_y = add(runtime, y, &dy_dt)?;
    let dz_dt = multiply(runtime, &dz, dt)?;
    let next_z = add(runtime, z, &dz_dt)?;
    let dw_dt = multiply(runtime, &dw_value, dt)?;
    let next_w = add(runtime, w, &dw_dt)?;
    tuple(runtime, vec![next_x, next_y, next_z, next_w])
}

fn lotka_volterra_system<R: HostChaoticRuntime>(
    params: &[R::Value],
    inputs: &HostChaoticInputs<'_, R::Value>,
    runtime: &mut R,
) -> Result<R::Value, HostChaoticError<R::Error>> {
    let [a, b, c, d, dt] = params else {
        return Err(HostChaoticError::Invalid(
            "LotkaVolterraSystem 参数元数无效 / Invalid LotkaVolterraSystem parameters".into(),
        ));
    };
    let x = &inputs.state[0];
    let y = &inputs.state[1];

    let ax = multiply(runtime, a, x)?;
    let bx = multiply(runtime, b, x)?;
    let bxy = multiply(runtime, &bx, y)?;
    let dx = subtract(runtime, &ax, &bxy)?;

    let dx_product = multiply(runtime, d, x)?;
    let dxy = multiply(runtime, &dx_product, y)?;
    let cy = multiply(runtime, c, y)?;
    let dy = subtract(runtime, &dxy, &cy)?;

    let dx_dt = multiply(runtime, &dx, dt)?;
    let next_x = add(runtime, x, &dx_dt)?;
    let dy_dt = multiply(runtime, &dy, dt)?;
    let next_y = add(runtime, y, &dy_dt)?;
    tuple(runtime, vec![next_x, next_y])
}

fn n_body_system<R: HostChaoticRuntime>(
    params: &[R::Value],
    inputs: &HostChaoticInputs<'_, R::Value>,
    runtime: &mut R,
) -> Result<R::Value, HostChaoticError<R::Error>> {
    let [n_bodies, grav_const, softening, dt] = params else {
        return Err(HostChaoticError::Invalid(
            "NBodySystem 参数元数无效 / Invalid NBodySystem parameters".into(),
        ));
    };
    let raw_count = index(runtime, n_bodies)?;
    let count = if raw_count <= 0 {
        0
    } else {
        usize::try_from(raw_count).map_err(|_| {
            HostChaoticError::Invalid(
                "NBodySystem 天体数量超出平台上限 / NBodySystem body count exceeds the platform limit"
                    .into(),
            )
        })?
    };
    let state_len = count.checked_mul(4).ok_or_else(|| {
        HostChaoticError::Invalid(
            "NBodySystem 状态维度超出平台上限 / NBodySystem state dimension exceeds the platform limit"
                .into(),
        )
    })?;
    if inputs.state.len() < state_len {
        return Err(HostChaoticError::Invalid(format!(
            "NBodySystem 状态维度不足，应为 {state_len} / NBodySystem state has fewer than {state_len} values"
        )));
    }

    let eps2 = multiply(runtime, softening, softening)?;
    let zero = float(runtime, 0.0)?;
    let mut ax = Vec::new();
    let mut ay = Vec::new();
    ax.try_reserve_exact(count).map_err(|_| {
        HostChaoticError::Invalid(
            "NBodySystem 加速度分配失败 / Failed to allocate NBodySystem acceleration".into(),
        )
    })?;
    ay.try_reserve_exact(count).map_err(|_| {
        HostChaoticError::Invalid(
            "NBodySystem 加速度分配失败 / Failed to allocate NBodySystem acceleration".into(),
        )
    })?;
    for _ in 0..count {
        ax.push(zero.clone());
        ay.push(zero.clone());
    }

    for i in 0..count {
        let xi = &inputs.state[4 * i];
        let yi = &inputs.state[4 * i + 1];
        for j in 0..count {
            if i == j {
                continue;
            }
            let xj = &inputs.state[4 * j];
            let yj = &inputs.state[4 * j + 1];
            let dx = subtract(runtime, xj, xi)?;
            let dy = subtract(runtime, yj, yi)?;
            let dx2 = multiply(runtime, &dx, &dx)?;
            let dy2 = multiply(runtime, &dy, &dy)?;
            let first_r2 = add(runtime, &dx2, &dy2)?;
            let r2 = add(runtime, &first_r2, &eps2)?;
            let root = square_root(runtime, &r2)?;
            let r3 = multiply(runtime, &r2, &root)?;
            let g_dx = multiply(runtime, grav_const, &dx)?;
            let acceleration_x = divide(runtime, &g_dx, &r3)?;
            ax[i] = add(runtime, &ax[i], &acceleration_x)?;
            let g_dy = multiply(runtime, grav_const, &dy)?;
            let acceleration_y = divide(runtime, &g_dy, &r3)?;
            ay[i] = add(runtime, &ay[i], &acceleration_y)?;
        }
    }

    let mut result = Vec::new();
    result.try_reserve_exact(state_len).map_err(|_| {
        HostChaoticError::Invalid(
            "NBodySystem 结果分配失败 / Failed to allocate NBodySystem result".into(),
        )
    })?;
    for i in 0..count {
        let px = &inputs.state[4 * i];
        let py = &inputs.state[4 * i + 1];
        let vx = &inputs.state[4 * i + 2];
        let vy = &inputs.state[4 * i + 3];
        let vx_dt = multiply(runtime, vx, dt)?;
        result.push(add(runtime, px, &vx_dt)?);
        let vy_dt = multiply(runtime, vy, dt)?;
        result.push(add(runtime, py, &vy_dt)?);
        let ax_dt = multiply(runtime, &ax[i], dt)?;
        result.push(add(runtime, vx, &ax_dt)?);
        let ay_dt = multiply(runtime, &ay[i], dt)?;
        result.push(add(runtime, vy, &ay_dt)?);
    }
    tuple(runtime, result)
}

fn newton_iterate<R: HostChaoticRuntime>(
    params: &[R::Value],
    inputs: &HostChaoticInputs<'_, R::Value>,
    runtime: &mut R,
) -> Result<R::Value, HostChaoticError<R::Error>> {
    let [power_value, damping] = params else {
        return Err(HostChaoticError::Invalid(
            "NewtonIterate 参数元数无效 / Invalid NewtonIterate parameters".into(),
        ));
    };
    let x = &inputs.state[0];
    let one_integer = integer(runtime, 1)?;
    let exponent = subtract(runtime, power_value, &one_integer)?;
    let numerator_power = power(runtime, x, power_value)?;
    let denominator_power = power(runtime, x, &exponent)?;
    let denominator = multiply(runtime, power_value, &denominator_power)?;
    let magnitude = absolute(runtime, &denominator)?;
    let threshold = float(runtime, 1e-15)?;
    if less_than(runtime, &magnitude, &threshold)? {
        return Ok(x.clone());
    }
    let one = float(runtime, 1.0)?;
    let numerator_delta = subtract(runtime, &numerator_power, &one)?;
    let scaled = multiply(runtime, damping, &numerator_delta)?;
    let ratio = divide(runtime, &scaled, &denominator)?;
    subtract(runtime, x, &ratio)
}

fn newton_leipnik_attractor<R: HostChaoticRuntime>(
    params: &[R::Value],
    inputs: &HostChaoticInputs<'_, R::Value>,
    runtime: &mut R,
) -> Result<R::Value, HostChaoticError<R::Error>> {
    let [a, b, dt] = params else {
        return Err(HostChaoticError::Invalid(
            "NewtonLeipnikAttractor 参数元数无效 / Invalid NewtonLeipnikAttractor parameters"
                .into(),
        ));
    };
    let x = &inputs.state[0];
    let y = &inputs.state[1];
    let z = &inputs.state[2];

    let negative_a = negate(runtime, a)?;
    let negative_a_x = multiply(runtime, &negative_a, x)?;
    let first_dx = add(runtime, &negative_a_x, y)?;
    let ten = float(runtime, 10.0)?;
    let ten_y = multiply(runtime, &ten, y)?;
    let ten_y_z = multiply(runtime, &ten_y, z)?;
    let dx = add(runtime, &first_dx, &ten_y_z)?;

    let negative_x = negate(runtime, x)?;
    let point_four = float(runtime, 0.4)?;
    let point_four_y = multiply(runtime, &point_four, y)?;
    let first_dy = subtract(runtime, &negative_x, &point_four_y)?;
    let five = float(runtime, 5.0)?;
    let five_x = multiply(runtime, &five, x)?;
    let five_x_z = multiply(runtime, &five_x, z)?;
    let dy = add(runtime, &first_dy, &five_x_z)?;

    let bz = multiply(runtime, b, z)?;
    let five_x = multiply(runtime, &five, x)?;
    let five_x_y = multiply(runtime, &five_x, y)?;
    let dz = subtract(runtime, &bz, &five_x_y)?;

    finish_tuple_step(runtime, [x, y, z], [&dx, &dy, &dz], dt)
}

fn rabinovich_fabrikant_equation<R: HostChaoticRuntime>(
    params: &[R::Value],
    inputs: &HostChaoticInputs<'_, R::Value>,
    runtime: &mut R,
) -> Result<R::Value, HostChaoticError<R::Error>> {
    let [alpha, gamma, dt] = params else {
        return Err(HostChaoticError::Invalid(
            "RabinovichFabrikantEquation 参数元数无效 / Invalid RabinovichFabrikantEquation parameters"
                .into(),
        ));
    };
    let x = &inputs.state[0];
    let y = &inputs.state[1];
    let z = &inputs.state[2];

    let one = integer(runtime, 1)?;
    let z_minus_one = subtract(runtime, z, &one)?;
    let xx = multiply(runtime, x, x)?;
    let dx_factor = add(runtime, &z_minus_one, &xx)?;
    let dx_product = multiply(runtime, y, &dx_factor)?;
    let gamma_x = multiply(runtime, gamma, x)?;
    let dx = add(runtime, &dx_product, &gamma_x)?;

    let three = integer(runtime, 3)?;
    let three_z = multiply(runtime, &three, z)?;
    let three_z_plus_one = add(runtime, &three_z, &one)?;
    let xx_dy = multiply(runtime, x, x)?;
    let dy_factor = subtract(runtime, &three_z_plus_one, &xx_dy)?;
    let dy_product = multiply(runtime, x, &dy_factor)?;
    let gamma_y = multiply(runtime, gamma, y)?;
    let dy = add(runtime, &dy_product, &gamma_y)?;

    let two = integer(runtime, -2)?;
    let negative_two_z = multiply(runtime, &two, z)?;
    let xy = multiply(runtime, x, y)?;
    let alpha_plus_xy = add(runtime, alpha, &xy)?;
    let dz = multiply(runtime, &negative_two_z, &alpha_plus_xy)?;

    finish_tuple_step(runtime, [x, y, z], [&dx, &dy, &dz], dt)
}

fn rossler_attractor<R: HostChaoticRuntime>(
    params: &[R::Value],
    inputs: &HostChaoticInputs<'_, R::Value>,
    runtime: &mut R,
) -> Result<R::Value, HostChaoticError<R::Error>> {
    let [a, b, c, dt] = params else {
        return Err(HostChaoticError::Invalid(
            "RosslerAttractor 参数元数无效 / Invalid RosslerAttractor parameters".into(),
        ));
    };
    let x = &inputs.state[0];
    let y = &inputs.state[1];
    let z = &inputs.state[2];

    let negative_y = negate(runtime, y)?;
    let dx = subtract(runtime, &negative_y, z)?;

    let ay = multiply(runtime, a, y)?;
    let dy = add(runtime, x, &ay)?;

    let x_minus_c = subtract(runtime, x, c)?;
    let z_x_minus_c = multiply(runtime, z, &x_minus_c)?;
    let dz = add(runtime, b, &z_x_minus_c)?;

    finish_tuple_step(runtime, [x, y, z], [&dx, &dy, &dz], dt)
}

fn rucklidge_attractor<R: HostChaoticRuntime>(
    params: &[R::Value],
    inputs: &HostChaoticInputs<'_, R::Value>,
    runtime: &mut R,
) -> Result<R::Value, HostChaoticError<R::Error>> {
    let [kappa, alpha, dt] = params else {
        return Err(HostChaoticError::Invalid(
            "RucklidgeAttractor 参数元数无效 / Invalid RucklidgeAttractor parameters".into(),
        ));
    };
    let x = &inputs.state[0];
    let y = &inputs.state[1];
    let z = &inputs.state[2];

    let negative_kappa = negate(runtime, kappa)?;
    let negative_kappa_x = multiply(runtime, &negative_kappa, x)?;
    let alpha_y = multiply(runtime, alpha, y)?;
    let first_dx = add(runtime, &negative_kappa_x, &alpha_y)?;
    let yz = multiply(runtime, y, z)?;
    let dx = subtract(runtime, &first_dx, &yz)?;
    let dy = x.clone();

    let negative_z = negate(runtime, z)?;
    let yy = multiply(runtime, y, y)?;
    let dz = add(runtime, &negative_z, &yy)?;

    finish_tuple_step(runtime, [x, y, z], [&dx, &dy, &dz], dt)
}

fn sakarya_attractor<R: HostChaoticRuntime>(
    params: &[R::Value],
    inputs: &HostChaoticInputs<'_, R::Value>,
    runtime: &mut R,
) -> Result<R::Value, HostChaoticError<R::Error>> {
    let [a, b, dt] = params else {
        return Err(HostChaoticError::Invalid(
            "SakaryaAttractor 参数元数无效 / Invalid SakaryaAttractor parameters".into(),
        ));
    };
    let x = &inputs.state[0];
    let y = &inputs.state[1];
    let z = &inputs.state[2];

    let negative_x = negate(runtime, x)?;
    let first_dx = add(runtime, &negative_x, y)?;
    let yz = multiply(runtime, y, z)?;
    let dx = add(runtime, &first_dx, &yz)?;

    let negative_x = negate(runtime, x)?;
    let first_dy = subtract(runtime, &negative_x, y)?;
    let ax = multiply(runtime, a, x)?;
    let axz = multiply(runtime, &ax, z)?;
    let dy = add(runtime, &first_dy, &axz)?;

    let bx = multiply(runtime, b, x)?;
    let bxy = multiply(runtime, &bx, y)?;
    let dz = subtract(runtime, z, &bxy)?;

    finish_tuple_step(runtime, [x, y, z], [&dx, &dy, &dz], dt)
}

fn shimizu_morioka_attractor<R: HostChaoticRuntime>(
    params: &[R::Value],
    inputs: &HostChaoticInputs<'_, R::Value>,
    runtime: &mut R,
) -> Result<R::Value, HostChaoticError<R::Error>> {
    let [a, b, dt] = params else {
        return Err(HostChaoticError::Invalid(
            "ShimizuMoriokaAttractor 参数元数无效 / Invalid ShimizuMoriokaAttractor parameters"
                .into(),
        ));
    };
    let x = &inputs.state[0];
    let y = &inputs.state[1];
    let z = &inputs.state[2];
    let dx = y.clone();

    let ay = multiply(runtime, a, y)?;
    let first_dy = subtract(runtime, x, &ay)?;
    let xz = multiply(runtime, x, z)?;
    let dy = subtract(runtime, &first_dy, &xz)?;

    let negative_b = negate(runtime, b)?;
    let negative_b_z = multiply(runtime, &negative_b, z)?;
    let xx = multiply(runtime, x, x)?;
    let dz = add(runtime, &negative_b_z, &xx)?;

    finish_tuple_step(runtime, [x, y, z], [&dx, &dy, &dz], dt)
}

fn three_scroll_unified_chaotic_system<R: HostChaoticRuntime>(
    params: &[R::Value],
    inputs: &HostChaoticInputs<'_, R::Value>,
    runtime: &mut R,
) -> Result<R::Value, HostChaoticError<R::Error>> {
    let [a, b, c, d, dt] = params else {
        return Err(HostChaoticError::Invalid(
            "ThreeScrollUnifiedChaoticSystem 参数元数无效 / \
             Invalid ThreeScrollUnifiedChaoticSystem parameters"
                .into(),
        ));
    };
    let x = &inputs.state[0];
    let y = &inputs.state[1];
    let z = &inputs.state[2];

    let y_minus_x = subtract(runtime, y, x)?;
    let linear_x = multiply(runtime, a, &y_minus_x)?;
    let xz = multiply(runtime, x, z)?;
    let nonlinear_x = multiply(runtime, d, &xz)?;
    let dx = subtract(runtime, &linear_x, &nonlinear_x)?;

    let bx = multiply(runtime, b, x)?;
    let bx_minus_xz = subtract(runtime, &bx, &xz)?;
    let cy = multiply(runtime, c, y)?;
    let dy = add(runtime, &bx_minus_xz, &cy)?;

    let xy = multiply(runtime, x, y)?;
    let dz = subtract(runtime, &xy, z)?;

    let next_x_delta = multiply(runtime, &dx, dt)?;
    let next_x = add(runtime, x, &next_x_delta)?;
    let next_y_delta = multiply(runtime, &dy, dt)?;
    let next_y = add(runtime, y, &next_y_delta)?;
    let next_z_delta = multiply(runtime, &dz, dt)?;
    let next_z = add(runtime, z, &next_z_delta)?;
    tuple(runtime, vec![next_x, next_y, next_z])
}

fn tinkerbell_map<R: HostChaoticRuntime>(
    params: &[R::Value],
    inputs: &HostChaoticInputs<'_, R::Value>,
    runtime: &mut R,
) -> Result<R::Value, HostChaoticError<R::Error>> {
    let [a, b, c, d] = params else {
        return Err(HostChaoticError::Invalid(
            "TinkerbellMap 参数元数无效 / Invalid TinkerbellMap parameters".into(),
        ));
    };
    let x = &inputs.state[0];
    let y = &inputs.state[1];

    let xx = multiply(runtime, x, x)?;
    let yy = multiply(runtime, y, y)?;
    let first_x = subtract(runtime, &xx, &yy)?;
    let ax = multiply(runtime, a, x)?;
    let second_x = add(runtime, &first_x, &ax)?;
    let by = multiply(runtime, b, y)?;
    let next_x = add(runtime, &second_x, &by)?;

    let two = integer(runtime, 2)?;
    let two_x = multiply(runtime, &two, x)?;
    let two_xy = multiply(runtime, &two_x, y)?;
    let cx = multiply(runtime, c, x)?;
    let first_y = add(runtime, &two_xy, &cx)?;
    let dy = multiply(runtime, d, y)?;
    let next_y = add(runtime, &first_y, &dy)?;

    tuple(runtime, vec![next_x, next_y])
}

fn finish_vector<R: HostChaoticRuntime>(
    runtime: &mut R,
    root: &R::Value,
    dt: &R::Value,
    increments: Vec<R::Value>,
) -> Result<R::Value, HostChaoticError<R::Error>> {
    let increments = numpy_array(runtime, increments)?;
    let scaled_increments = multiply(runtime, dt, &increments)?;
    add(runtime, root, &scaled_increments)
}

fn finish_tuple_step<R: HostChaoticRuntime>(
    runtime: &mut R,
    state: [&R::Value; 3],
    derivatives: [&R::Value; 3],
    dt: &R::Value,
) -> Result<R::Value, HostChaoticError<R::Error>> {
    let dx_dt = multiply(runtime, derivatives[0], dt)?;
    let next_x = add(runtime, state[0], &dx_dt)?;
    let dy_dt = multiply(runtime, derivatives[1], dt)?;
    let next_y = add(runtime, state[1], &dy_dt)?;
    let dz_dt = multiply(runtime, derivatives[2], dt)?;
    let next_z = add(runtime, state[2], &dz_dt)?;
    tuple(runtime, vec![next_x, next_y, next_z])
}

/// 在 Rust 中执行完整迭代循环。
/// Run the complete iteration loop in Rust.
///
/// 初值和每步状态按系统合同交给宿主复制或构造容器；首个状态位于结果为
/// `StatesWithInitial` 的系统的索引 0。
/// The initial and per-step states are copied or constructed by the host according to the system
/// contract; systems whose result is `StatesWithInitial` place the initial state at index 0.
pub fn iterate_host_chaotic_system<R, S>(
    system: HostChaoticSystem,
    params: &[R::Value],
    initial_root: &R::Value,
    steps: usize,
    runtime: &mut R,
    unpack: S,
) -> Result<R::Value, HostChaoticError<R::Error>>
where
    R: HostChaoticRuntime,
    S: Fn(&R::Value) -> Result<Vec<R::Value>, R::Error>,
{
    iterate_host_chaotic_system_with_step(
        system,
        initial_root,
        steps,
        runtime,
        |current_root, runtime| {
            let current_state = unpack(current_root).map_err(HostChaoticError::Host)?;
            step_host_chaotic_system(
                system,
                HostChaoticInputs {
                    params,
                    state_root: Some(current_root),
                    state: &current_state,
                },
                runtime,
            )
        },
    )
}

/// 使用宿主提供的单步回调执行完整迭代。
/// Run the complete iteration through a host-provided step callback.
///
/// 该入口用于保留公共类子类覆盖 `__call__` 的既有语义；循环、信号检查和
/// `StatesWithInitial` 容器装配仍由 Rust 控制。
/// This entry preserves subclasses that override `__call__`; Rust still owns the loop, signal
/// checks, and `StatesWithInitial` container assembly.
pub fn iterate_host_chaotic_system_with_callback<R, F>(
    system: HostChaoticSystem,
    initial_root: &R::Value,
    steps: usize,
    runtime: &mut R,
    mut callback: F,
) -> Result<R::Value, HostChaoticError<R::Error>>
where
    R: HostChaoticRuntime,
    F: FnMut(&R::Value) -> Result<R::Value, R::Error>,
{
    iterate_host_chaotic_system_with_step(
        system,
        initial_root,
        steps,
        runtime,
        |current_root, _| callback(current_root).map_err(HostChaoticError::Host),
    )
}

fn iterate_host_chaotic_system_with_step<R, F>(
    system: HostChaoticSystem,
    initial_root: &R::Value,
    steps: usize,
    runtime: &mut R,
    mut step: F,
) -> Result<R::Value, HostChaoticError<R::Error>>
where
    R: HostChaoticRuntime,
    F: FnMut(&R::Value, &mut R) -> Result<R::Value, HostChaoticError<R::Error>>,
{
    let mut current_root = initial_root.clone();

    match system.iteration_output() {
        HostChaoticIterationOutput::Terminal => {
            for ordinal in 0..steps {
                if ordinal % 4096 == 0 {
                    runtime.checkpoint().map_err(HostChaoticError::Host)?;
                }
                current_root = step(&current_root, runtime)?;
            }
            Ok(current_root)
        }
        HostChaoticIterationOutput::StatesWithInitial => {
            let capacity = steps.checked_add(1).ok_or_else(|| {
                HostChaoticError::Invalid(
                    "迭代长度超出平台上限 / Iteration length exceeds the platform limit".into(),
                )
            })?;
            let mut values = Vec::new();
            values.try_reserve_exact(capacity).map_err(|_| {
                HostChaoticError::Invalid(
                    "迭代序列分配失败 / Failed to allocate iteration sequence".into(),
                )
            })?;
            if system.state_kind() == HostChaoticStateKind::Scalar {
                values.push(current_root.clone());
            } else {
                current_root = runtime
                    .copy(&current_root)
                    .map_err(HostChaoticError::Host)?;
                values.push(
                    runtime
                        .copy(&current_root)
                        .map_err(HostChaoticError::Host)?,
                );
            }
            for ordinal in 0..steps {
                if ordinal % 4096 == 0 {
                    runtime.checkpoint().map_err(HostChaoticError::Host)?;
                }
                current_root = step(&current_root, runtime)?;
                if system.state_kind() == HostChaoticStateKind::Scalar {
                    values.push(current_root.clone());
                } else {
                    values.push(
                        runtime
                            .copy(&current_root)
                            .map_err(HostChaoticError::Host)?,
                    );
                }
            }
            runtime.list(values).map_err(HostChaoticError::Host)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Clone, Debug, PartialEq)]
    enum Value {
        Number(f64),
        Array(Vec<f64>),
        List(Vec<Value>),
        Tuple(Vec<Value>),
    }

    #[derive(Default)]
    struct Runtime {
        events: Vec<&'static str>,
    }

    impl Runtime {
        fn number(value: &Value) -> f64 {
            match value {
                Value::Number(value) => *value,
                _ => panic!("expected scalar"),
            }
        }

        fn binary_number(
            &mut self,
            event: &'static str,
            left: &Value,
            right: &Value,
            operation: impl FnOnce(f64, f64) -> f64,
        ) -> Result<Value, &'static str> {
            self.events.push(event);
            Ok(Value::Number(operation(
                Self::number(left),
                Self::number(right),
            )))
        }
    }

    fn resolved_test_index(length: usize, index: i128) -> Result<usize, &'static str> {
        let resolved = if index < 0 {
            let magnitude = index.checked_neg().ok_or("index overflow")?;
            let magnitude = usize::try_from(magnitude).map_err(|_| "index overflow")?;
            length.checked_sub(magnitude).ok_or("index out of range")?
        } else {
            usize::try_from(index).map_err(|_| "index overflow")?
        };
        if resolved >= length {
            return Err("index out of range");
        }
        Ok(resolved)
    }

    impl HostChaoticRuntime for Runtime {
        type Value = Value;
        type Error = &'static str;

        fn float(&mut self, value: f64) -> Result<Self::Value, Self::Error> {
            self.events.push("float");
            Ok(Value::Number(value))
        }

        fn integer(&mut self, value: i64) -> Result<Self::Value, Self::Error> {
            self.events.push("integer");
            Ok(Value::Number(value as f64))
        }

        fn index(&mut self, value: &Self::Value) -> Result<i128, Self::Error> {
            self.events.push("index");
            Ok(Self::number(value) as i128)
        }

        fn add(
            &mut self,
            left: &Self::Value,
            right: &Self::Value,
        ) -> Result<Self::Value, Self::Error> {
            match (left, right) {
                (Value::Number(left), Value::Number(right)) => self.binary_number(
                    "add",
                    &Value::Number(*left),
                    &Value::Number(*right),
                    |a, b| a + b,
                ),
                (Value::Array(left), Value::Array(right)) if left.len() == right.len() => {
                    self.events.push("add-array");
                    Ok(Value::Array(
                        left.iter()
                            .zip(right)
                            .map(|(left, right)| left + right)
                            .collect(),
                    ))
                }
                _ => Err("invalid addition"),
            }
        }

        fn subtract(
            &mut self,
            left: &Self::Value,
            right: &Self::Value,
        ) -> Result<Self::Value, Self::Error> {
            self.binary_number("subtract", left, right, |a, b| a - b)
        }

        fn multiply(
            &mut self,
            left: &Self::Value,
            right: &Self::Value,
        ) -> Result<Self::Value, Self::Error> {
            match (left, right) {
                (Value::Number(left), Value::Number(right)) => self.binary_number(
                    "multiply",
                    &Value::Number(*left),
                    &Value::Number(*right),
                    |a, b| a * b,
                ),
                (Value::Number(scale), Value::Array(values))
                | (Value::Array(values), Value::Number(scale)) => {
                    self.events.push("multiply-array");
                    Ok(Value::Array(
                        values.iter().map(|value| scale * value).collect(),
                    ))
                }
                _ => Err("invalid multiplication"),
            }
        }

        fn divide(
            &mut self,
            left: &Self::Value,
            right: &Self::Value,
        ) -> Result<Self::Value, Self::Error> {
            self.binary_number("divide", left, right, |a, b| a / b)
        }

        fn remainder(
            &mut self,
            left: &Self::Value,
            right: &Self::Value,
        ) -> Result<Self::Value, Self::Error> {
            self.binary_number("remainder", left, right, |a, b| a % b)
        }

        fn power(
            &mut self,
            left: &Self::Value,
            right: &Self::Value,
        ) -> Result<Self::Value, Self::Error> {
            self.binary_number("power", left, right, f64::powf)
        }

        fn negate(&mut self, value: &Self::Value) -> Result<Self::Value, Self::Error> {
            self.events.push("negate");
            Ok(Value::Number(-Self::number(value)))
        }

        fn absolute(&mut self, value: &Self::Value) -> Result<Self::Value, Self::Error> {
            self.events.push("absolute");
            Ok(Value::Number(Self::number(value).abs()))
        }

        fn less_than(
            &mut self,
            left: &Self::Value,
            right: &Self::Value,
        ) -> Result<bool, Self::Error> {
            self.events.push("less-than");
            Ok(Self::number(left) < Self::number(right))
        }

        fn less_equal(
            &mut self,
            left: &Self::Value,
            right: &Self::Value,
        ) -> Result<bool, Self::Error> {
            self.events.push("less-equal");
            Ok(Self::number(left) <= Self::number(right))
        }

        fn greater_than(
            &mut self,
            left: &Self::Value,
            right: &Self::Value,
        ) -> Result<bool, Self::Error> {
            self.events.push("greater-than");
            Ok(Self::number(left) > Self::number(right))
        }

        fn length(&mut self, value: &Self::Value) -> Result<usize, Self::Error> {
            self.events.push("length");
            match value {
                Value::Array(values) => Ok(values.len()),
                Value::List(values) | Value::Tuple(values) => Ok(values.len()),
                Value::Number(_) => Err("number has no length"),
            }
        }

        fn item(&mut self, value: &Self::Value, index: i128) -> Result<Self::Value, Self::Error> {
            self.events.push("item");
            let values = match value {
                Value::Array(values) => {
                    let resolved = resolved_test_index(values.len(), index)?;
                    return Ok(Value::Number(values[resolved]));
                }
                Value::List(values) | Value::Tuple(values) => values,
                Value::Number(_) => return Err("number is not a sequence"),
            };
            let resolved = resolved_test_index(values.len(), index)?;
            Ok(values[resolved].clone())
        }

        fn cosine(&mut self, value: &Self::Value) -> Result<Self::Value, Self::Error> {
            self.events.push("cosine");
            Ok(Value::Number(Self::number(value).cos()))
        }

        fn sine(&mut self, value: &Self::Value) -> Result<Self::Value, Self::Error> {
            self.events.push("sine");
            Ok(Value::Number(Self::number(value).sin()))
        }

        fn exponential(&mut self, value: &Self::Value) -> Result<Self::Value, Self::Error> {
            self.events.push("exponential");
            Ok(Value::Number(Self::number(value).exp()))
        }

        fn square_root(&mut self, value: &Self::Value) -> Result<Self::Value, Self::Error> {
            self.events.push("square-root");
            Ok(Value::Number(Self::number(value).sqrt()))
        }

        fn hyperbolic_tangent(&mut self, value: &Self::Value) -> Result<Self::Value, Self::Error> {
            self.events.push("hyperbolic-tangent");
            Ok(Value::Number(Self::number(value).tanh()))
        }

        fn numpy_array(&mut self, values: Vec<Self::Value>) -> Result<Self::Value, Self::Error> {
            self.events.push("numpy-array");
            Ok(Value::Array(
                values
                    .into_iter()
                    .map(|value| Self::number(&value))
                    .collect(),
            ))
        }

        fn tuple(&mut self, values: Vec<Self::Value>) -> Result<Self::Value, Self::Error> {
            self.events.push("tuple");
            Ok(Value::Tuple(values))
        }

        fn list(&mut self, values: Vec<Self::Value>) -> Result<Self::Value, Self::Error> {
            self.events.push("list");
            Ok(Value::List(values))
        }

        fn copy(&mut self, value: &Self::Value) -> Result<Self::Value, Self::Error> {
            self.events.push("copy");
            Ok(value.clone())
        }

        fn checkpoint(&mut self) -> Result<(), Self::Error> {
            self.events.push("checkpoint");
            Ok(())
        }
    }

    impl HostScalarArithmetic for Runtime {
        type Value = Value;
        type Error = &'static str;

        fn multiply(&mut self, left: &Value, right: &Value) -> Result<Value, Self::Error> {
            self.binary_number("multiply", left, right, |a, b| a * b)
        }

        fn subtract(&mut self, left: &Value, right: &Value) -> Result<Value, Self::Error> {
            self.binary_number("subtract", left, right, |a, b| a - b)
        }

        fn remainder(&mut self, left: &Value, right: &Value) -> Result<Value, Self::Error> {
            self.binary_number("remainder", left, right, |a, b| a % b)
        }
    }

    impl HostTentArithmetic for Runtime {
        fn parameter(&mut self, owner: &Value) -> Result<Value, Self::Error> {
            self.events.push("parameter");
            Ok(owner.clone())
        }

        fn minimum_function(&mut self) -> Result<Value, Self::Error> {
            self.events.push("minimum-function");
            Ok(Value::Number(0.0))
        }

        fn minimum(
            &mut self,
            _function: &Value,
            left: &Value,
            right: &Value,
        ) -> Result<Value, Self::Error> {
            self.events.push("minimum");
            Ok(if Self::number(right) < Self::number(left) {
                right.clone()
            } else {
                left.clone()
            })
        }
    }

    impl HostMathArithmetic for Runtime {
        fn add(&mut self, left: &Value, right: &Value) -> Result<Value, Self::Error> {
            self.binary_number("add", left, right, |a, b| a + b)
        }

        fn negate(&mut self, value: &Value) -> Result<Value, Self::Error> {
            self.events.push("negate");
            Ok(Value::Number(-Self::number(value)))
        }

        fn divide(&mut self, left: &Value, right: &Value) -> Result<Value, Self::Error> {
            self.binary_number("divide", left, right, |a, b| a / b)
        }

        fn global(&mut self, name: &str) -> Result<Value, Self::Error> {
            assert_eq!(name, "math");
            self.events.push("global-math");
            Ok(Value::Number(0.0))
        }

        fn attribute(&mut self, owner: &Value, name: &str) -> Result<Value, Self::Error> {
            match name {
                "a" => {
                    self.events.push("attribute-a");
                    Ok(owner.clone())
                }
                "alpha" => {
                    self.events.push("attribute-alpha");
                    Ok(owner.clone())
                }
                "beta" => {
                    self.events.push("attribute-beta");
                    Ok(owner.clone())
                }
                "r" => {
                    self.events.push("attribute-r");
                    Ok(owner.clone())
                }
                "omega" => {
                    self.events.push("attribute-omega");
                    Ok(owner.clone())
                }
                "k" => {
                    self.events.push("attribute-k");
                    Ok(owner.clone())
                }
                "n" => {
                    self.events.push("attribute-n");
                    Ok(owner.clone())
                }
                "mu" => {
                    self.events.push("attribute-mu");
                    Ok(owner.clone())
                }
                "a1" => {
                    self.events.push("attribute-a1");
                    Ok(owner.clone())
                }
                "a2" => {
                    self.events.push("attribute-a2");
                    Ok(owner.clone())
                }
                "a3" => {
                    self.events.push("attribute-a3");
                    Ok(owner.clone())
                }
                "floor" => {
                    self.events.push("attribute-floor");
                    Ok(Value::Number(1.0))
                }
                "sin" => {
                    self.events.push("attribute-sin");
                    Ok(Value::Number(2.0))
                }
                "exp" => {
                    self.events.push("attribute-exp");
                    Ok(Value::Number(3.0))
                }
                "cos" => {
                    self.events.push("attribute-cos");
                    Ok(Value::Number(4.0))
                }
                "acos" => {
                    self.events.push("attribute-acos");
                    Ok(Value::Number(5.0))
                }
                "pi" => {
                    self.events.push("attribute-pi");
                    Ok(Value::Number(std::f64::consts::PI))
                }
                _ => Err("unexpected attribute"),
            }
        }

        fn call(&mut self, function: &Value, value: &Value) -> Result<Value, Self::Error> {
            self.events.push("call");
            match Self::number(function) {
                1.0 => Ok(Value::Number(Self::number(value).floor())),
                2.0 => Ok(Value::Number(Self::number(value).sin())),
                3.0 => Ok(Value::Number(Self::number(value).exp())),
                4.0 => Ok(Value::Number(Self::number(value).cos())),
                5.0 => Ok(Value::Number(Self::number(value).acos())),
                _ => Err("unexpected function"),
            }
        }
    }

    #[test]
    fn logistic_host_preserves_operation_order() {
        let mut runtime = Runtime::default();
        let value = step_host_logistic(
            &mut runtime,
            Value::Number(3.9),
            &Value::Number(0.25),
            &Value::Number(1.0),
        )
        .unwrap();
        assert_eq!(value, Value::Number(3.9 * 0.25 * (1.0 - 0.25)));
        assert_eq!(runtime.events, ["multiply", "subtract", "multiply"]);
    }

    #[test]
    fn dynamic_python_systems_preserve_published_float_bits() {
        let mut runtime = Runtime::default();

        let n_body_params = [
            Value::Number(2.0),
            Value::Number(1.0),
            Value::Number(0.01),
            Value::Number(0.001),
        ];
        let n_body_state = [
            Value::Number(0.1),
            Value::Number(0.2),
            Value::Number(0.3),
            Value::Number(0.4),
            Value::Number(1.1),
            Value::Number(-0.2),
            Value::Number(-0.1),
            Value::Number(0.5),
        ];
        let n_body_root = Value::Tuple(n_body_state.to_vec());
        let n_body = step_host_chaotic_system(
            HostChaoticSystem::NBodySystem,
            HostChaoticInputs {
                params: &n_body_params,
                state_root: Some(&n_body_root),
                state: &n_body_state,
            },
            &mut runtime,
        )
        .unwrap();
        let Value::Tuple(n_body_values) = n_body else {
            panic!("expected tuple");
        };
        assert_eq!(
            n_body_values
                .into_iter()
                .map(|value| Runtime::number(&value).to_bits())
                .collect::<Vec<_>>(),
            vec![
                0x3fb9ad42c3c9eecc,
                0x3fc9a6b50b0f27bc,
                0x3fd3404feec802af,
                0x3fd9945ae82ae035,
                0x3ff19930be0ded29,
                0xbfc989374bc6a7f0,
                0xbfb9ce0c87ecd788,
                0x3fe0029f58b75cb2,
            ]
        );

        let lorenz_params = [Value::Number(4.0), Value::Number(8.0), Value::Number(0.01)];
        let lorenz_state = [
            Value::Number(0.1),
            Value::Number(0.2),
            Value::Number(0.3),
            Value::Number(0.4),
        ];
        let lorenz_root = Value::Tuple(lorenz_state.to_vec());
        let lorenz = step_host_chaotic_system(
            HostChaoticSystem::Lorenz96Model,
            HostChaoticInputs {
                params: &lorenz_params,
                state_root: Some(&lorenz_root),
                state: &lorenz_state,
            },
            &mut runtime,
        )
        .unwrap();
        let Value::Tuple(lorenz_values) = lorenz else {
            panic!("expected tuple");
        };
        assert_eq!(
            lorenz_values
                .into_iter()
                .map(|value| Runtime::number(&value).to_bits())
                .collect::<Vec<_>>(),
            vec![
                0x3fc6dc5d63886595,
                0x3fd1c91d14e3bcd4,
                0x3fd82a9930be0ded,
                0x3fde71de69ad42c4,
            ]
        );
    }

    fn numeric_bits(value: Value) -> Vec<u64> {
        let values = match value {
            Value::Tuple(values) | Value::List(values) => values,
            Value::Array(values) => values.into_iter().map(Value::Number).collect(),
            Value::Number(_) => panic!("expected a container"),
        };
        values
            .into_iter()
            .map(|value| Runtime::number(&value).to_bits())
            .collect()
    }

    #[test]
    fn same_named_python_compatibility_systems_preserve_published_float_bits() {
        let mut runtime = Runtime::default();

        let bogdanov_root = Value::Array(vec![0.213, -0.457]);
        let bogdanov_state = [Value::Number(0.213), Value::Number(-0.457)];
        let bogdanov = step_host_chaotic_system(
            HostChaoticSystem::BogdanovMap,
            HostChaoticInputs {
                params: &[
                    Value::Number(0.173),
                    Value::Number(-1.217),
                    Value::Number(0.031),
                ],
                state_root: Some(&bogdanov_root),
                state: &bogdanov_state,
            },
            &mut runtime,
        )
        .unwrap();
        assert_eq!(
            numeric_bits(bogdanov),
            [0xbfbf401656bfbb7e, 0xbfd571d05633014e]
        );

        let brusselator_root = Value::Array(vec![0.917, 1.243]);
        let brusselator_state = [Value::Number(0.917), Value::Number(1.243)];
        let brusselator = step_host_chaotic_system(
            HostChaoticSystem::Brusselator,
            HostChaoticInputs {
                params: &[
                    Value::Number(1.31),
                    Value::Number(2.73),
                    Value::Number(0.007),
                ],
                state_root: Some(&brusselator_root),
                state: &brusselator_state,
            },
            &mut runtime,
        )
        .unwrap();
        assert_eq!(
            numeric_bits(brusselator),
            [0x3fed1afb668238b2, 0x3ff40d2317a52667]
        );

        let circuit_root = Value::Array(vec![-0.813, 0.271, 1.139]);
        let circuit_state = [
            Value::Number(-0.813),
            Value::Number(0.271),
            Value::Number(1.139),
        ];
        let circuit = step_host_chaotic_system(
            HostChaoticSystem::CircuitChaotic,
            HostChaoticInputs {
                params: &[
                    Value::Number(9.17),
                    Value::Number(13.41),
                    Value::Number(0.071),
                    Value::Number(-1.13),
                    Value::Number(-0.47),
                    Value::Number(0.003),
                ],
                state_root: Some(&circuit_root),
                state: &circuit_state,
            },
            &mut runtime,
        )
        .unwrap();
        assert_eq!(
            numeric_bits(circuit),
            [0xbfea960f878ae2ed, 0x3fd15ac471b47843, 0x3ff20bb1c0236887]
        );

        let coupled_state = [
            Value::Number(0.313),
            Value::Number(-0.417),
            Value::Number(1.121),
            Value::Number(-0.213),
            Value::Number(0.713),
            Value::Number(0.119),
        ];
        let coupled = step_host_chaotic_system(
            HostChaoticSystem::CoupledLorenzAttractor,
            HostChaoticInputs {
                params: &[
                    Value::Number(8.31),
                    Value::Number(24.7),
                    Value::Number(2.41),
                    Value::Number(-0.37),
                    Value::Number(0.0017),
                ],
                state_root: None,
                state: &coupled_state,
            },
            &mut runtime,
        )
        .unwrap();
        assert_eq!(
            numeric_bits(coupled),
            [
                0x3fd35f3a82ddc065,
                0xbfd9d6f411bf82fd,
                0x3ff1dbe532bc6e44,
                0xbfc9a1c47a31b924,
                0x3fe67e0d21180112,
                0x3fbe45e997ec6ce6,
            ]
        );

        let pendulum_state = [
            Value::Number(0.317),
            Value::Number(-0.419),
            Value::Number(-0.523),
            Value::Number(0.731),
        ];
        let pendulum = step_host_chaotic_system(
            HostChaoticSystem::DoublePendulumSystem,
            HostChaoticInputs {
                params: &[
                    Value::Number(1.31),
                    Value::Number(0.83),
                    Value::Number(1.17),
                    Value::Number(0.92),
                    Value::Number(9.793),
                    Value::Number(0.0031),
                ],
                state_root: None,
                state: &pendulum_state,
            },
            &mut runtime,
        )
        .unwrap();
        assert_eq!(
            numeric_bits(pendulum),
            [
                0x3fd4347262f3eb1f,
                0xbfdbbd13192863d9,
                0xbfe0a9da23cd64a2,
                0x3fe853d5438b9320,
            ]
        );
    }

    #[test]
    fn dyadic_host_preserves_operation_order() {
        let mut runtime = Runtime::default();
        let value = step_host_dyadic(
            &mut runtime,
            &Value::Number(0.75),
            &Value::Number(2.0),
            &Value::Number(1.0),
        )
        .unwrap();
        assert_eq!(value, Value::Number(0.5));
        assert_eq!(runtime.events, ["multiply", "remainder"]);
    }

    #[test]
    fn tent_host_preserves_lookup_and_operation_order() {
        let mut runtime = Runtime::default();
        let value = step_host_tent(
            &mut runtime,
            &Value::Number(2.0),
            &Value::Number(0.75),
            &Value::Number(1.0),
        )
        .unwrap();
        assert_eq!(value, Value::Number(0.5));
        assert_eq!(
            runtime.events,
            [
                "parameter",
                "minimum-function",
                "subtract",
                "minimum",
                "multiply"
            ]
        );
    }

    #[test]
    fn gauss_host_preserves_lookup_and_operation_order() {
        let mut runtime = Runtime::default();
        let value =
            step_host_gauss(&mut runtime, &Value::Number(0.4), &Value::Number(1.0)).unwrap();
        assert_eq!(value, Value::Number(0.5));
        assert_eq!(
            runtime.events,
            [
                "divide",
                "global-math",
                "attribute-floor",
                "call",
                "subtract"
            ]
        );
    }

    #[test]
    fn sine_host_preserves_lookup_and_operation_order() {
        let mut runtime = Runtime::default();
        let value =
            step_host_sine(&mut runtime, &Value::Number(1.5), &Value::Number(0.25)).unwrap();
        assert_eq!(
            value,
            Value::Number(1.5 * (std::f64::consts::PI * 0.25).sin())
        );
        assert_eq!(
            runtime.events,
            [
                "attribute-a",
                "global-math",
                "attribute-sin",
                "global-math",
                "attribute-pi",
                "multiply",
                "call",
                "multiply"
            ]
        );
    }

    #[test]
    fn gauss_iterated_host_preserves_lookup_and_operation_order() {
        let mut runtime = Runtime::default();
        let value =
            step_host_gauss_iterated(&mut runtime, &Value::Number(1.5), &Value::Number(0.25))
                .unwrap();
        assert_eq!(value, Value::Number((-1.5_f64 * 0.25 * 0.25).exp() + 1.5));
        assert_eq!(
            runtime.events,
            [
                "global-math",
                "attribute-exp",
                "attribute-alpha",
                "negate",
                "multiply",
                "multiply",
                "call",
                "attribute-beta",
                "add"
            ]
        );
    }

    #[test]
    fn exponential_host_preserves_lookup_and_operation_order() {
        let mut runtime = Runtime::default();
        let value = step_host_exponential(
            &mut runtime,
            &Value::Number(1.5),
            &Value::Number(0.25),
            &Value::Number(1.0),
        )
        .unwrap();
        assert_eq!(value, Value::Number(0.25 * (1.5_f64 * (1.0 - 0.25)).exp()));
        assert_eq!(
            runtime.events,
            [
                "global-math",
                "attribute-exp",
                "attribute-r",
                "subtract",
                "multiply",
                "call",
                "multiply"
            ]
        );
    }

    #[test]
    fn sinusoidal_host_preserves_lookup_and_operation_order() {
        let mut runtime = Runtime::default();
        let value =
            step_host_sinusoidal(&mut runtime, &Value::Number(1.5), &Value::Number(0.25)).unwrap();
        assert_eq!(
            value,
            Value::Number(1.5 * 0.25 * 0.25 * (std::f64::consts::PI * 0.25).sin())
        );
        assert_eq!(
            runtime.events,
            [
                "attribute-a",
                "multiply",
                "multiply",
                "global-math",
                "attribute-sin",
                "global-math",
                "attribute-pi",
                "multiply",
                "call",
                "multiply"
            ]
        );
    }

    #[test]
    fn circle_host_preserves_lookup_and_operation_order() {
        let mut runtime = Runtime::default();
        let value = step_host_circle(
            &mut runtime,
            &Value::Number(1.5),
            &Value::Number(0.25),
            &Value::Number(2.0),
        )
        .unwrap();
        let pi = std::f64::consts::PI;
        assert_eq!(
            value,
            Value::Number(0.25 + 1.5 - 1.5 / (2.0 * pi) * (2.0 * pi * 0.25).sin())
        );
        assert_eq!(
            runtime.events,
            [
                "attribute-omega",
                "add",
                "attribute-k",
                "global-math",
                "attribute-pi",
                "multiply",
                "divide",
                "global-math",
                "attribute-sin",
                "global-math",
                "attribute-pi",
                "multiply",
                "multiply",
                "call",
                "multiply",
                "subtract"
            ]
        );
    }

    #[test]
    fn chebyshev_host_preserves_lookup_and_operation_order() {
        let mut runtime = Runtime::default();
        let value =
            step_host_chebyshev(&mut runtime, &Value::Number(1.5), &Value::Number(0.25)).unwrap();
        assert_eq!(value, Value::Number((1.5_f64 * 0.25_f64.acos()).cos()));
        assert_eq!(
            runtime.events,
            [
                "global-math",
                "attribute-cos",
                "attribute-n",
                "global-math",
                "attribute-acos",
                "call",
                "multiply",
                "call"
            ]
        );
    }

    #[test]
    fn singer_host_preserves_lookup_and_operation_order() {
        let mut runtime = Runtime::default();
        let value =
            step_host_singer(&mut runtime, &Value::Number(1.5), &Value::Number(0.25)).unwrap();
        assert_eq!(
            value,
            Value::Number(1.5 * (1.5 * 0.25 - 1.5 * 0.25 * 0.25 - 1.5 * 0.25 * 0.25 * 0.25))
        );
        assert_eq!(
            runtime.events,
            [
                "attribute-mu",
                "attribute-a1",
                "multiply",
                "attribute-a2",
                "multiply",
                "multiply",
                "subtract",
                "attribute-a3",
                "multiply",
                "multiply",
                "multiply",
                "subtract",
                "multiply"
            ]
        );
    }

    #[test]
    fn scalar_sequence_stops_immediately_when_append_fails() {
        let mut indices = 0..4;
        let mut values = Vec::new();
        let mut retained = None;
        let result = iterate_host_scalar_sequence(
            0,
            || Ok::<_, &'static str>(indices.next()),
            |value| Ok(value + 1),
            |value| {
                values.push(*value);
                if *value == 2 { Err("stop") } else { Ok(()) }
            },
            |item| retained = Some(item),
        );
        assert_eq!(result, Err("stop"));
        assert_eq!(values, [1, 2]);
        assert_eq!(retained, Some(1));
        assert_eq!(indices.next(), Some(2));
    }

    #[test]
    fn scalar_iteration_stops_immediately_on_callback_failure() {
        let mut indices = 0..4;
        let mut calls = 0;
        let mut retained = None;
        let result = iterate_host_scalar(
            0,
            || Ok::<_, &'static str>(indices.next()),
            |value| {
                calls += 1;
                if calls == 2 {
                    Err("stop")
                } else {
                    Ok(value + 1)
                }
            },
            |item| retained = Some(item),
        );
        assert_eq!(result, Err("stop"));
        assert_eq!(calls, 2);
        assert_eq!(retained, Some(1));
        assert_eq!(indices.next(), Some(2));
    }

    fn array(values: [f64; 3]) -> Value {
        Value::Array(values.to_vec())
    }

    #[test]
    fn bouali_preserves_formula_order_and_vector_result() {
        let params = [Value::Number(0.3), Value::Number(1.0), Value::Number(0.005)];
        let state = array([0.7, 1.3, 2.1]);
        let components = match &state {
            Value::Array(values) => values
                .iter()
                .copied()
                .map(Value::Number)
                .collect::<Vec<_>>(),
            _ => unreachable!(),
        };
        let mut runtime = Runtime::default();

        let result = step_host_chaotic_system(
            HostChaoticSystem::BoualiAttractor,
            HostChaoticInputs {
                params: &params,
                state_root: Some(&state),
                state: &components,
            },
            &mut runtime,
        )
        .unwrap();

        assert_eq!(
            result,
            array([
                0.7 + 0.005 * (0.7 * (4.0 - 1.3) + 0.3 * 2.1),
                1.3 + 0.005 * (-1.3 * (1.0 - 0.7_f64.powf(2.0))),
                2.1 + 0.005 * (-0.7 * (1.5 - 1.0 * 2.1) - 0.05 * 2.1),
            ])
        );
        assert_eq!(
            runtime.events,
            [
                "float",
                "subtract",
                "multiply",
                "multiply",
                "add",
                "negate",
                "float",
                "integer",
                "power",
                "subtract",
                "multiply",
                "float",
                "negate",
                "multiply",
                "subtract",
                "multiply",
                "float",
                "multiply",
                "subtract",
                "numpy-array",
                "multiply-array",
                "add-array",
            ]
        );
    }

    #[test]
    fn invalid_arity_and_short_state_are_rejected_before_host_math() {
        let params = [Value::Number(0.3), Value::Number(1.0)];
        let state = array([0.7, 1.3, 2.1]);
        let components = [Value::Number(0.7), Value::Number(1.3), Value::Number(2.1)];
        let mut runtime = Runtime::default();

        let error = step_host_chaotic_system(
            HostChaoticSystem::BoualiAttractor,
            HostChaoticInputs {
                params: &params,
                state_root: Some(&state),
                state: &components,
            },
            &mut runtime,
        )
        .unwrap_err();
        assert!(matches!(error, HostChaoticError::Invalid(_)));
        assert!(runtime.events.is_empty());
    }
}
