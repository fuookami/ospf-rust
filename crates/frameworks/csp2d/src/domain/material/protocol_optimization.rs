//! 保留宿主对象协议的材料优化流程 / Material optimization with host object protocols.

use std::cell::RefCell;
use std::rc::Rc;

use ospf_rust_framework::python_sort::{PythonSortable, python_list_sort};

/// 宿主二元数值操作 / Host binary numeric operations.
#[derive(Clone, Copy)]
pub enum Binary {
    /// 原地加法 / In-place addition.
    InPlaceAdd,
    /// 减法 / Subtraction.
    Subtract,
    /// 乘法 / Multiplication.
    Multiply,
    /// 真除法 / True division.
    Divide,
}

/// 宿主比较操作 / Host comparison operations.
#[derive(Clone, Copy)]
pub enum Compare {
    /// 小于 / Less than.
    Less,
    /// 小于等于 / Less than or equal.
    LessEqual,
    /// 大于 / Greater than.
    Greater,
    /// 大于等于 / Greater than or equal.
    GreaterEqual,
}

/// 材料优化使用的对象、数值与回调协议 / Object, numeric and callback protocols for material optimization.
pub trait MaterialProtocol {
    /// 保留身份的对象 / Identity-preserving object.
    type Object: Clone;
    /// 宿主迭代器 / Host iterator.
    type Iter: Iterator<Item = Result<Self::Object, Self::Error>>;
    /// 宿主错误 / Host error.
    type Error;

    /// 测试真值 / Evaluate truth.
    fn truth(&self, value: &Self::Object) -> Result<bool, Self::Error>;
    /// 测试空值身份 / Test null identity.
    fn is_none(&self, value: &Self::Object) -> bool;
    /// 创建空值 / Create null.
    fn none(&self) -> Self::Object;
    /// 创建浮点常量 / Create a float constant.
    fn float(&self, value: f64) -> Result<Self::Object, Self::Error>;
    /// 创建整数常量 / Create an integer constant.
    fn integer(&self, value: i32) -> Result<Self::Object, Self::Error>;
    /// 创建迭代器 / Create an iterator.
    fn iter(&self, object: &Self::Object) -> Result<Self::Iter, Self::Error>;
    /// 读取属性 / Read an attribute.
    fn attr(&self, object: &Self::Object, name: &str) -> Result<Self::Object, Self::Error>;
    /// 从全局命名空间查找对象 / Look up an object in the global namespace.
    fn global(&self, namespace: &Self::Object, name: &str) -> Result<Self::Object, Self::Error>;
    /// 调用对象 / Call an object.
    fn call(
        &self,
        callable: &Self::Object,
        args: &[Self::Object],
        kwargs: &[(&str, Self::Object)],
    ) -> Result<Self::Object, Self::Error>;
    /// 创建字典 / Create a mapping.
    fn mapping(&self) -> Result<Self::Object, Self::Error>;
    /// 按宿主散列与相等协议设置字典项 / Set an entry using host hashing and equality.
    fn set_item(
        &self,
        mapping: &Self::Object,
        key: &Self::Object,
        value: &Self::Object,
    ) -> Result<(), Self::Error>;
    /// 从对象创建元组 / Create a tuple from objects.
    fn tuple(&self, values: &[Self::Object]) -> Result<Self::Object, Self::Error>;
    /// 按宿主数值协议计算 / Evaluate with host numeric protocols.
    fn binary(
        &self,
        op: Binary,
        left: &Self::Object,
        right: &Self::Object,
    ) -> Result<Self::Object, Self::Error>;
    /// 比较并测试真值 / Compare and evaluate truth.
    fn compare(
        &self,
        op: Compare,
        left: &Self::Object,
        right: &Self::Object,
    ) -> Result<bool, Self::Error>;
    /// 检查近整数函数是否仍是原始实现 / Check whether the near-integer helper is unchanged.
    fn is_default_near_integer(&self, value: &Self::Object) -> Result<bool, Self::Error>;
    /// 映射生成器主体异常 / Map a generator-body error.
    fn generator_body_error(&self, error: Self::Error) -> Self::Error {
        error
    }
}

fn call_method<B: MaterialProtocol>(
    backend: &B,
    object: &B::Object,
    name: &str,
    args: &[B::Object],
) -> Result<B::Object, B::Error> {
    let callable = backend.attr(object, name)?;
    backend.call(&callable, args, &[])
}

fn call_global<B: MaterialProtocol>(
    backend: &B,
    namespace: &B::Object,
    name: &str,
    args: &[B::Object],
) -> Result<B::Object, B::Error> {
    let callable = backend.global(namespace, name)?;
    backend.call(&callable, args, &[])
}

fn shape_map<B: MaterialProtocol>(backend: &B, shapes: &B::Object) -> Result<B::Object, B::Error> {
    let map = backend.mapping()?;
    for shape in backend.iter(shapes)? {
        let shape = shape?;
        let key = backend.attr(&shape, "shape_key")?;
        backend.set_item(&map, &key, &shape)?;
    }
    Ok(map)
}

struct SortItem<'a, B: MaterialProtocol> {
    backend: &'a B,
    selection: B::Object,
    key: B::Object,
    error: Rc<RefCell<Option<B::Error>>>,
}

impl<B: MaterialProtocol> Clone for SortItem<'_, B> {
    fn clone(&self) -> Self {
        Self {
            backend: self.backend,
            selection: self.selection.clone(),
            key: self.key.clone(),
            error: self.error.clone(),
        }
    }
}

impl<B: MaterialProtocol> PythonSortable for SortItem<'_, B> {
    fn python_less(&self, right: &Self) -> bool {
        let mut error = self.error.borrow_mut();
        if error.is_some() {
            return false;
        }
        match self.backend.compare(Compare::Less, &self.key, &right.key) {
            Ok(result) => result,
            Err(comparison_error) => {
                *error = Some(comparison_error);
                false
            }
        }
    }
}

fn rank<B: MaterialProtocol>(
    backend: &B,
    selections: Vec<B::Object>,
) -> Result<B::Object, B::Error> {
    let error = Rc::new(RefCell::new(None));
    let mut keyed = Vec::with_capacity(selections.len());
    for selection in selections {
        let key = backend.attr(&selection, "total_cost")?;
        keyed.push(SortItem {
            backend,
            selection,
            key,
            error: error.clone(),
        });
    }
    python_list_sort(&mut keyed);
    if let Some(error) = error.borrow_mut().take() {
        return Err(error);
    }
    let selections = keyed
        .into_iter()
        .map(|item| item.selection)
        .collect::<Vec<_>>();
    backend.tuple(&selections)
}

/// 按输入顺序累计需求面积 / Sum demand area in input order.
pub fn total_demand_area<B: MaterialProtocol>(
    backend: &B,
    demands: &B::Object,
    shapes: &B::Object,
) -> Result<B::Object, B::Error> {
    let mut total = backend.float(0.0)?;
    for demand in backend.iter(demands)? {
        let demand = demand?;
        let get = backend.attr(shapes, "get")?;
        let key = backend.attr(&demand, "shape_key")?;
        let shape = backend.call(&get, &[key], &[])?;
        if !backend.is_none(&shape) {
            let area = backend.attr(&shape, "area")?;
            let quantity = backend.attr(&demand, "quantity")?;
            let contribution = backend.binary(Binary::Multiply, &area, &quantity)?;
            total = backend.binary(Binary::InPlaceAdd, &total, &contribution)?;
        }
    }
    Ok(total)
}

/// 保留形状适配回调和惰性短路 / Preserve shape-fit callbacks and lazy short circuiting.
pub fn can_fit_any<B: MaterialProtocol>(
    backend: &B,
    material: &B::Object,
    shapes: &B::Object,
) -> Result<bool, B::Error> {
    let values = call_method(backend, shapes, "values", &[])?;
    for shape in backend.iter(&values)? {
        let shape = shape.map_err(|error| backend.generator_body_error(error))?;
        let fits = (|| {
            let method = backend.attr(&shape, "fits_in")?;
            let width = backend.attr(material, "width")?;
            let height = backend.attr(material, "height")?;
            backend.call(&method, &[width, height], &[])
        })()
        .map_err(|error| backend.generator_body_error(error))?;
        if backend.truth(&fits)? {
            return Ok(true);
        }
    }
    Ok(false)
}

fn near_integer<B: MaterialProtocol>(
    backend: &B,
    ratio: &B::Object,
    namespace: &B::Object,
) -> Result<bool, B::Error> {
    let function = backend.global(namespace, "is_near_integer")?;
    if !backend.is_default_near_integer(&function)? {
        let result = backend.call(&function, std::slice::from_ref(ratio), &[])?;
        return backend.truth(&result);
    }
    let namespace = backend.attr(&function, "__globals__")?;
    let nearest = call_global(backend, &namespace, "round", std::slice::from_ref(ratio))?;
    let abs = backend.global(&namespace, "abs")?;
    let difference = backend.binary(Binary::Subtract, ratio, &nearest)?;
    let difference = backend.call(&abs, &[difference], &[])?;
    let max = backend.global(&namespace, "max")?;
    let magnitude = call_global(backend, &namespace, "abs", std::slice::from_ref(ratio))?;
    let scale = backend.call(&max, &[backend.float(1.0)?, magnitude], &[])?;
    let tolerance = backend.binary(Binary::Multiply, &backend.float(1e-9)?, &scale)?;
    backend.compare(Compare::LessEqual, &difference, &tolerance)
}

/// 通过可覆写的形状判断评估一张材料 / Evaluate a material through overridable fit checks.
pub fn evaluate_material<B: MaterialProtocol>(
    backend: &B,
    optimizer: &B::Object,
    material: &B::Object,
    total_area: &B::Object,
    shapes: &B::Object,
    namespace: &B::Object,
) -> Result<B::Object, B::Error> {
    let fits = call_method(
        backend,
        optimizer,
        "_can_fit_any",
        &[material.clone(), shapes.clone()],
    )?;
    if !backend.truth(&fits)? {
        return Ok(backend.none());
    }

    let area = backend.attr(material, "area")?;
    let ratio = backend.binary(Binary::Divide, total_area, &area)?;
    let max = backend.global(namespace, "max")?;
    let count = if near_integer(backend, &ratio, namespace)? {
        call_global(backend, namespace, "round", std::slice::from_ref(&ratio))?
    } else {
        let math = backend.global(namespace, "math")?;
        call_method(backend, &math, "ceil", std::slice::from_ref(&ratio))?
    };
    let count = backend.call(&max, &[backend.integer(1)?, count], &[])?;
    let area = backend.attr(material, "area")?;
    let material_area = backend.binary(Binary::Multiply, &area, &count)?;
    let used_fraction =
        if backend.compare(Compare::Greater, &material_area, &backend.integer(0)?)? {
            backend.binary(Binary::Divide, total_area, &material_area)?
        } else {
            backend.float(0.0)?
        };
    let waste = backend.binary(Binary::Subtract, &backend.float(1.0)?, &used_fraction)?;
    let cost = backend.attr(material, "cost")?;
    let cost = backend.binary(Binary::Multiply, &cost, &count)?;
    let constructor = backend.global(namespace, "MaterialSelection")?;
    let name = backend.attr(material, "name")?;
    let waste = call_global(backend, namespace, "max", &[backend.float(0.0)?, waste])?;
    backend.call(
        &constructor,
        &[],
        &[
            ("material_name", name),
            ("plan_count", count),
            ("total_waste_ratio", waste),
            ("total_cost", cost),
        ],
    )
}

/// 经可覆写的面积与评估方法选择或排名材料 / Select or rank materials through overridable methods.
pub fn optimize<B: MaterialProtocol>(
    backend: &B,
    optimizer: &B::Object,
    demands: &B::Object,
    shapes: &B::Object,
    materials: &B::Object,
    ranking: bool,
) -> Result<B::Object, B::Error> {
    if !backend.truth(demands)? || !backend.truth(shapes)? || !backend.truth(materials)? {
        return if ranking {
            backend.tuple(&[])
        } else {
            Ok(backend.none())
        };
    }
    let shapes = shape_map(backend, shapes)?;
    let total_area = call_method(
        backend,
        optimizer,
        "_calc_total_demand_area",
        &[demands.clone(), shapes.clone()],
    )?;
    if backend.compare(Compare::LessEqual, &total_area, &backend.float(0.0)?)? {
        return if ranking {
            backend.tuple(&[])
        } else {
            Ok(backend.none())
        };
    }

    let mut best = backend.none();
    let mut best_cost = backend.float(f64::INFINITY)?;
    let mut selections = Vec::new();
    for material in backend.iter(materials)? {
        let material = material?;
        let area = backend.attr(&material, "area")?;
        if backend.compare(Compare::LessEqual, &area, &backend.float(0.0)?)? {
            continue;
        }
        let selection = call_method(
            backend,
            optimizer,
            "_evaluate_material",
            &[
                material,
                total_area.clone(),
                demands.clone(),
                shapes.clone(),
            ],
        )?;
        if backend.is_none(&selection) {
            continue;
        }
        let waste = backend.attr(&selection, "total_waste_ratio")?;
        if ranking {
            if backend.compare(Compare::Less, &waste, &backend.float(1.0)?)? {
                selections.push(selection);
            }
            continue;
        }
        if backend.compare(Compare::GreaterEqual, &waste, &backend.float(1.0)?)? {
            continue;
        }
        let cost = backend.attr(&selection, "total_cost")?;
        let waste = backend.attr(&selection, "total_waste_ratio")?;
        let denominator = backend.binary(Binary::Subtract, &backend.float(1.0)?, &waste)?;
        let cost = backend.binary(Binary::Divide, &cost, &denominator)?;
        if backend.compare(Compare::Less, &cost, &best_cost)? {
            best_cost = cost;
            best = selection;
        }
    }
    if ranking {
        rank(backend, selections)
    } else {
        Ok(best)
    }
}
