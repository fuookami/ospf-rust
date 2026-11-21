//! 保留宿主对象协议的左下切割生成 / Bottom-left cutting generation with host object protocols.

use crate::domain::material::protocol_optimization::{Binary, Compare, MaterialProtocol};

/// 生成器表达式中的惰性业务运算 / Lazy business operation in a generator expression.
#[derive(Clone, Copy)]
pub enum LazyOperation {
    /// 判断剩余需求是否为正 / Check whether a remaining quantity is positive.
    Positive,
    /// 从放置记录构造切割项 / Construct a cutting item from a placement.
    CuttingItem,
    /// 计算放置面积 / Calculate a placement's area.
    Area,
}

/// 左下生成器使用的宿主容器与数值协议 / Host container and numeric protocols used by the generator.
pub trait CuttingGeneratorProtocol: MaterialProtocol {
    /// 按身份比较对象 / Compare object identity.
    fn same(&self, left: &Self::Object, right: &Self::Object) -> bool;
    /// 创建布尔常量 / Create a boolean constant.
    fn boolean(&self, value: bool) -> Result<Self::Object, Self::Error>;
    /// 创建列表 / Create a list.
    fn list(&self) -> Result<Self::Object, Self::Error>;
    /// 在列表末尾添加对象 / Append an object to a list.
    fn append(&self, list: &Self::Object, value: &Self::Object) -> Result<(), Self::Error>;
    /// 按宿主序列协议展开固定数量的对象 / Unpack a fixed number of values using host protocols.
    fn unpack(&self, value: &Self::Object, count: usize) -> Result<Vec<Self::Object>, Self::Error>;
    /// 根据索引读取对象 / Read an object by index.
    fn index(&self, value: &Self::Object, index: usize) -> Result<Self::Object, Self::Error>;
    /// 以宿主协议相加 / Add with host protocols.
    fn add(&self, left: &Self::Object, right: &Self::Object) -> Result<Self::Object, Self::Error>;
    /// 保留比较结果对象 / Preserve a comparison result object.
    fn compare_object(
        &self,
        op: Compare,
        left: &Self::Object,
        right: &Self::Object,
    ) -> Result<Self::Object, Self::Error>;
    /// 创建惰性生成器 / Create a lazy generator.
    fn lazy(
        &self,
        iterable: &Self::Object,
        operation: LazyOperation,
        namespace: &Self::Object,
    ) -> Result<Self::Object, Self::Error>;
    /// 按宿主列表排序协议对候选按面积降序排序 / Sort candidates by area with host list semantics.
    fn sort_candidates(&self, candidates: &Self::Object) -> Result<(), Self::Error>;
    /// 按宿主格式协议构造方案键 / Format the plan key through host protocols.
    fn plan_key(
        &self,
        name: &Self::Object,
        index: &Self::Object,
    ) -> Result<Self::Object, Self::Error>;
}

fn method<B: CuttingGeneratorProtocol>(
    backend: &B,
    object: &B::Object,
    name: &str,
    args: &[B::Object],
) -> Result<B::Object, B::Error> {
    let callable = backend.attr(object, name)?;
    backend.call(&callable, args, &[])
}

fn global_call<B: CuttingGeneratorProtocol>(
    backend: &B,
    namespace: &B::Object,
    name: &str,
    args: &[B::Object],
) -> Result<B::Object, B::Error> {
    let callable = backend.global(namespace, name)?;
    backend.call(&callable, args, &[])
}

/// 执行生成器表达式的一项 / Evaluate one item of a generator expression.
pub fn lazy_item<B: CuttingGeneratorProtocol>(
    backend: &B,
    operation: LazyOperation,
    value: &B::Object,
    namespace: &B::Object,
) -> Result<B::Object, B::Error> {
    match operation {
        LazyOperation::Positive => {
            backend.compare_object(Compare::Greater, value, &backend.integer(0)?)
        }
        LazyOperation::CuttingItem => {
            let constructor = backend.global(namespace, "CuttingItem")?;
            let shape_key = backend.attr(value, "shape_key")?;
            let x = backend.attr(value, "x")?;
            let y = backend.attr(value, "y")?;
            let rotated = backend.attr(value, "rotated")?;
            backend.call(
                &constructor,
                &[],
                &[
                    ("shape_key", shape_key),
                    ("x", x),
                    ("y", y),
                    ("rotated", rotated),
                ],
            )
        }
        LazyOperation::Area => {
            let width = backend.attr(value, "w")?;
            let height = backend.attr(value, "h")?;
            backend.binary(Binary::Multiply, &width, &height)
        }
    }
}

/// 计算候选排序键 / Compute the candidate sorting key.
pub fn candidate_key<B: CuttingGeneratorProtocol>(
    backend: &B,
    candidate: &B::Object,
) -> Result<B::Object, B::Error> {
    let width = backend.index(candidate, 1)?;
    let height = backend.index(candidate, 2)?;
    backend.binary(Binary::Multiply, &width, &height)
}

/// 按宿主哈希和数值协议累计需求 / Aggregate demand through host hashing and numeric protocols.
pub fn build_remaining<B: CuttingGeneratorProtocol>(
    backend: &B,
    demands: &B::Object,
) -> Result<B::Object, B::Error> {
    let result = backend.mapping()?;
    for demand in backend.iter(demands)? {
        let demand = demand?;
        let get = backend.attr(&result, "get")?;
        let key = backend.attr(&demand, "shape_key")?;
        let previous = backend.call(&get, &[key, backend.integer(0)?], &[])?;
        let quantity = backend.attr(&demand, "quantity")?;
        let total = backend.add(&previous, &quantity)?;
        let key = backend.attr(&demand, "shape_key")?;
        backend.set_item(&result, &key, &total)?;
    }
    Ok(result)
}

/// 按原对象的旋转回调构造并排序候选 / Construct and sort candidates using original rotation callbacks.
pub fn sorted_candidates<B: CuttingGeneratorProtocol>(
    backend: &B,
    shapes: &B::Object,
    remaining: &B::Object,
) -> Result<B::Object, B::Error> {
    let candidates = backend.list()?;
    let entries = method(backend, remaining, "items", &[])?;
    for entry in backend.iter(&entries)? {
        let fields = backend.unpack(&entry?, 2)?;
        let key = &fields[0];
        let quantity = &fields[1];
        if backend.compare(Compare::LessEqual, quantity, &backend.integer(0)?)? {
            continue;
        }
        let shape = method(backend, shapes, "get", std::slice::from_ref(key))?;
        if backend.is_none(&shape) {
            continue;
        }
        let rotations = method(backend, &shape, "rotations", &[])?;
        for rotation in backend.iter(&rotations)? {
            let rotation = rotation?;
            let width = backend.attr(&rotation, "width")?;
            let height = backend.attr(&rotation, "height")?;
            let rotated = backend.boolean(!backend.same(&rotation, &shape))?;
            let candidate = backend.tuple(&[key.clone(), width, height, rotated])?;
            backend.append(&candidates, &candidate)?;
        }
    }
    backend.sort_candidates(&candidates)?;
    Ok(candidates)
}

/// 按宿主数值和迭代协议判断重叠 / Check overlap using host numeric and iteration protocols.
pub fn overlaps<B: CuttingGeneratorProtocol>(
    backend: &B,
    x: &B::Object,
    y: &B::Object,
    width: &B::Object,
    height: &B::Object,
    occupied: &B::Object,
) -> Result<bool, B::Error> {
    let right = backend.add(x, width)?;
    let top = backend.add(y, height)?;
    for region in backend.iter(occupied)? {
        let region = backend.unpack(&region?, 4)?;
        if backend.compare(Compare::Less, x, &region[2])?
            && backend.compare(Compare::Greater, &right, &region[0])?
            && backend.compare(Compare::Less, y, &region[3])?
            && backend.compare(Compare::Greater, &top, &region[1])?
        {
            return Ok(true);
        }
    }
    Ok(false)
}

fn within<B: CuttingGeneratorProtocol>(
    backend: &B,
    coordinate: &B::Object,
    item_dimension: &B::Object,
    bin_dimension: &B::Object,
) -> Result<bool, B::Error> {
    let edge = backend.add(coordinate, item_dimension)?;
    let limit = backend.add(bin_dimension, &backend.float(1e-9)?)?;
    backend.compare(Compare::LessEqual, &edge, &limit)
}

/// 经可覆写的重叠判断扫描左下位置 / Scan bottom-left positions through an overridable overlap check.
pub fn find_position<B: CuttingGeneratorProtocol>(
    backend: &B,
    generator: &B::Object,
    dimensions: [&B::Object; 4],
    occupied: &B::Object,
    namespace: &B::Object,
) -> Result<B::Object, B::Error> {
    let [bin_width, bin_height, item_width, item_height] = dimensions;
    if backend.compare(Compare::Greater, item_width, bin_width)?
        || backend.compare(Compare::Greater, item_height, bin_height)?
    {
        return Ok(backend.none());
    }
    let maximum = global_call(
        backend,
        namespace,
        "max",
        &[item_width.clone(), item_height.clone()],
    )?;
    let step = backend.binary(Binary::Divide, &maximum, &backend.float(2.0)?)?;
    let step = global_call(backend, namespace, "max", &[step, backend.float(1.0)?])?;
    for scan_step in [&step, &backend.float(1.0)?] {
        let mut y = backend.float(0.0)?;
        while within(backend, &y, item_height, bin_height)? {
            let mut x = backend.float(0.0)?;
            while within(backend, &x, item_width, bin_width)? {
                let overlap = method(
                    backend,
                    generator,
                    "_overlaps",
                    &[
                        x.clone(),
                        y.clone(),
                        item_width.clone(),
                        item_height.clone(),
                        occupied.clone(),
                    ],
                )?;
                if !backend.truth(&overlap)? {
                    return backend.tuple(&[x, y]);
                }
                x = backend.binary(Binary::InPlaceAdd, &x, scan_step)?;
            }
            y = backend.binary(Binary::InPlaceAdd, &y, scan_step)?;
        }
    }
    Ok(backend.none())
}

/// 使用候选和可覆写位置查找填充单张板材 / Fill one sheet using candidates and an overridable position search.
pub fn pack_one_sheet<B: CuttingGeneratorProtocol>(
    backend: &B,
    generator: &B::Object,
    material: &B::Object,
    shapes: &B::Object,
    remaining: &B::Object,
    namespace: &B::Object,
) -> Result<B::Object, B::Error> {
    let placements = backend.list()?;
    let occupied = backend.list()?;
    let candidates = method(
        backend,
        generator,
        "_sorted_candidates",
        &[shapes.clone(), remaining.clone()],
    )?;
    for candidate in backend.iter(&candidates)? {
        let candidate = backend.unpack(&candidate?, 4)?;
        let [key, width, height, rotated] = &candidate[..] else {
            unreachable!("unpack returned an incorrect number of fields")
        };
        let quantity = method(
            backend,
            remaining,
            "get",
            &[key.clone(), backend.integer(0)?],
        )?;
        if backend.compare(Compare::LessEqual, &quantity, &backend.integer(0)?)? {
            continue;
        }
        loop {
            let quantity = method(
                backend,
                remaining,
                "get",
                &[key.clone(), backend.integer(0)?],
            )?;
            if !backend.compare(Compare::Greater, &quantity, &backend.integer(0)?)? {
                break;
            }
            let find = backend.attr(generator, "_find_bl_position")?;
            let bin_width = backend.attr(material, "width")?;
            let bin_height = backend.attr(material, "height")?;
            let position = backend.call(
                &find,
                &[
                    bin_width,
                    bin_height,
                    width.clone(),
                    height.clone(),
                    occupied.clone(),
                ],
                &[],
            )?;
            if backend.is_none(&position) {
                break;
            }
            let coordinates = backend.unpack(&position, 2)?;
            let x = &coordinates[0];
            let y = &coordinates[1];
            let constructor = backend.global(namespace, "_Placement")?;
            let placement = backend.call(
                &constructor,
                &[],
                &[
                    ("shape_key", key.clone()),
                    ("x", x.clone()),
                    ("y", y.clone()),
                    ("w", width.clone()),
                    ("h", height.clone()),
                    ("rotated", rotated.clone()),
                ],
            )?;
            backend.append(&placements, &placement)?;
            let right = backend.add(x, width)?;
            let top = backend.add(y, height)?;
            let region = backend.tuple(&[x.clone(), y.clone(), right, top])?;
            backend.append(&occupied, &region)?;
            let quantity = method(
                backend,
                remaining,
                "get",
                &[key.clone(), backend.integer(0)?],
            )?;
            let quantity = backend.binary(Binary::Subtract, &quantity, &backend.integer(1)?)?;
            backend.set_item(remaining, key, &quantity)?;
        }
    }
    global_call(backend, namespace, "tuple", &[placements])
}

/// 保留原对象、回调和惰性表达式生成切割方案 / Generate cutting plans preserving host objects and callbacks.
pub fn generate<B: CuttingGeneratorProtocol>(
    backend: &B,
    generator: &B::Object,
    material: &B::Object,
    shapes: &B::Object,
    demands: &B::Object,
    namespace: &B::Object,
) -> Result<B::Object, B::Error> {
    if !backend.truth(shapes)? || !backend.truth(demands)? {
        return global_call(backend, namespace, "tuple", &[]);
    }
    let shape_map = backend.mapping()?;
    for shape in backend.iter(shapes)? {
        let shape = shape?;
        let key = backend.attr(&shape, "shape_key")?;
        backend.set_item(&shape_map, &key, &shape)?;
    }
    let remaining = method(
        backend,
        generator,
        "_build_remaining",
        std::slice::from_ref(demands),
    )?;
    let plans = backend.list()?;
    let mut index = backend.integer(0)?;
    loop {
        let any = backend.global(namespace, "any")?;
        let values = method(backend, &remaining, "values", &[])?;
        let values = backend.lazy(&values, LazyOperation::Positive, namespace)?;
        let positive = backend.call(&any, &[values], &[])?;
        if !backend.truth(&positive)? {
            break;
        }
        let placements = method(
            backend,
            generator,
            "_pack_one_sheet",
            &[material.clone(), shape_map.clone(), remaining.clone()],
        )?;
        if !backend.truth(&placements)? {
            break;
        }
        let tuple = backend.global(namespace, "tuple")?;
        let values = backend.lazy(&placements, LazyOperation::CuttingItem, namespace)?;
        let items = backend.call(&tuple, &[values], &[])?;
        let sum = backend.global(namespace, "sum")?;
        let values = backend.lazy(&placements, LazyOperation::Area, namespace)?;
        let used_area = backend.call(&sum, &[values], &[])?;
        let area = backend.attr(material, "area")?;
        let area = if backend.compare(Compare::Greater, &area, &backend.integer(0)?)? {
            let area = backend.attr(material, "area")?;
            backend.binary(Binary::Divide, &used_area, &area)?
        } else {
            backend.float(0.0)?
        };
        let waste = backend.binary(Binary::Subtract, &backend.float(1.0)?, &area)?;
        let constructor = backend.global(namespace, "CuttingPlan")?;
        let name = backend.attr(material, "name")?;
        let plan_key = backend.plan_key(&name, &index)?;
        let material_key = backend.attr(material, "name")?;
        let max = backend.global(namespace, "max")?;
        let min = backend.global(namespace, "min")?;
        let bounded = backend.call(&min, &[backend.float(1.0)?, waste], &[])?;
        let bounded = backend.call(&max, &[backend.float(0.0)?, bounded], &[])?;
        let plan = backend.call(
            &constructor,
            &[],
            &[
                ("plan_key", plan_key),
                ("material_key", material_key),
                ("items", items),
                ("waste_ratio", bounded),
            ],
        )?;
        backend.append(&plans, &plan)?;
        index = backend.binary(Binary::InPlaceAdd, &index, &backend.integer(1)?)?;
    }
    global_call(backend, namespace, "tuple", &[plans])
}
