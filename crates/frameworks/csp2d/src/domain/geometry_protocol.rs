//! 保留宿主数值与对象协议的几何模型 / Geometry models preserving host numeric and object protocols.

/// 几何模型使用的二元运算 / Binary operations used by geometry models.
#[derive(Clone, Copy)]
pub enum Binary {
    /// 加法 / Addition.
    Add,
    /// 乘法 / Multiplication.
    Multiply,
    /// 真除法 / True division.
    Divide,
}

/// 几何模型使用的比较 / Comparisons used by geometry models.
#[derive(Clone, Copy)]
pub enum Compare {
    /// 相等 / Equality.
    Equal,
    /// 小于等于 / Less than or equal.
    LessEqual,
}

/// 几何指标 / Geometry metric.
#[derive(Clone, Copy)]
pub enum Metric {
    /// 形状或板材面积 / Shape or sheet area.
    Area,
    /// 卷材面积 / Strip area.
    StripArea,
    /// 形状周长 / Shape perimeter.
    Perimeter,
    /// 形状最小边 / Shape minimum dimension.
    MinimumDimension,
    /// 形状最大边 / Shape maximum dimension.
    MaximumDimension,
    /// 板材宽高比 / Sheet aspect ratio.
    AspectRatio,
}

/// 并不强制转换数值类型的宿主协议 / Host protocol without coercing numeric types.
pub trait GeometryProtocol {
    /// 保留身份的宿主对象 / Identity-preserving host object.
    type Object: Clone;
    /// 宿主错误 / Host error.
    type Error;

    /// 读取属性 / Read an attribute.
    fn attr(&self, object: &Self::Object, name: &str) -> Result<Self::Object, Self::Error>;
    /// 读取全局名称 / Resolve a global name.
    fn global(&self, namespace: &Self::Object, name: &str) -> Result<Self::Object, Self::Error>;
    /// 调用宿主对象 / Call a host object.
    fn call(
        &self,
        callable: &Self::Object,
        args: &[Self::Object],
        kwargs: &[(&str, Self::Object)],
    ) -> Result<Self::Object, Self::Error>;
    /// 创建浮点数 / Create a floating-point value.
    fn float(&self, value: f64) -> Result<Self::Object, Self::Error>;
    /// 创建字符串 / Create a string.
    fn string(&self, value: &str) -> Result<Self::Object, Self::Error>;
    /// 创建布尔值 / Create a boolean.
    fn boolean(&self, value: bool) -> Result<Self::Object, Self::Error>;
    /// 创建空值 / Create a null value.
    fn none(&self) -> Self::Object;
    /// 按身份判断空值 / Test null identity.
    fn is_none(&self, value: &Self::Object) -> bool;
    /// 按身份判断真值常量 / Test true singleton identity.
    fn is_true(&self, value: &Self::Object) -> bool;
    /// 测试真值 / Evaluate truth.
    fn truth(&self, value: &Self::Object) -> Result<bool, Self::Error>;
    /// 按宿主数值协议计算 / Evaluate using host numeric protocols.
    fn binary(
        &self,
        op: Binary,
        left: &Self::Object,
        right: &Self::Object,
    ) -> Result<Self::Object, Self::Error>;
    /// 按宿主解释器原有顺序释放周长操作数 / Release perimeter operands in the host interpreter's original order.
    fn release_perimeter_operands(&self, width: Self::Object, height: Self::Object) {
        drop(height);
        drop(width);
    }
    /// 按原局部释放顺序执行倍乘 / Evaluate a double with the original local release order.
    fn double(&self, value: Self::Object) -> Result<Self::Object, Self::Error> {
        self.binary(Binary::Multiply, &self.float(2.0)?, &value)
    }
    /// 保留比较对象，直到原有代码测试真值 / Preserve the comparison object until its truth is tested.
    fn compare(
        &self,
        op: Compare,
        left: &Self::Object,
        right: &Self::Object,
    ) -> Result<Self::Object, Self::Error>;
    /// 创建元组 / Create a tuple.
    fn tuple(&self, values: &[Self::Object]) -> Result<Self::Object, Self::Error>;
    /// 按宿主迭代协议创建迭代器 / Create an iterator using the host protocol.
    fn iter(&self, object: &Self::Object) -> Result<Self::Object, Self::Error>;
    /// 为适配判断创建惰性结果迭代器 / Create a lazy iterator of fit results.
    fn fit_results(
        &self,
        iterator: &Self::Object,
        width: &Self::Object,
        height: &Self::Object,
        namespace: &Self::Object,
    ) -> Result<Self::Object, Self::Error>;
}

fn call_global<B: GeometryProtocol>(
    backend: &B,
    namespace: &B::Object,
    name: &str,
    args: &[B::Object],
) -> Result<B::Object, B::Error> {
    let function = backend.global(namespace, name)?;
    backend.call(&function, args, &[])
}

/// 根据原有字段顺序计算几何指标 / Calculate a geometry metric in the original field order.
pub fn metric<B: GeometryProtocol>(
    backend: &B,
    object: &B::Object,
    namespace: &B::Object,
    metric: Metric,
) -> Result<B::Object, B::Error> {
    match metric {
        Metric::Area | Metric::StripArea => {
            let width = backend.attr(object, "width")?;
            let height = backend.attr(
                object,
                if matches!(metric, Metric::Area) {
                    "height"
                } else {
                    "length"
                },
            )?;
            backend.binary(Binary::Multiply, &width, &height)
        }
        Metric::Perimeter => {
            let width = backend.attr(object, "width")?;
            let height = backend.attr(object, "height")?;
            let sum = backend.binary(Binary::Add, &width, &height)?;
            backend.release_perimeter_operands(width, height);
            backend.double(sum)
        }
        Metric::MinimumDimension | Metric::MaximumDimension => {
            let name = if matches!(metric, Metric::MinimumDimension) {
                "min"
            } else {
                "max"
            };
            let function = backend.global(namespace, name)?;
            let width = backend.attr(object, "width")?;
            let height = backend.attr(object, "height")?;
            backend.call(&function, &[width, height], &[])
        }
        Metric::AspectRatio => {
            let height = backend.attr(object, "height")?;
            let equal = backend.compare(Compare::Equal, &height, &backend.float(0.0)?)?;
            drop(height);
            let is_zero = backend.truth(&equal)?;
            drop(equal);
            if is_zero {
                return call_global(backend, namespace, "float", &[backend.string("inf")?]);
            }
            let width = backend.attr(object, "width")?;
            let height = backend.attr(object, "height")?;
            backend.binary(Binary::Divide, &width, &height)
        }
    }
}

/// 返回原方向和可选旋转方向 / Return the original and optional rotated shape.
pub fn shape_rotations<B: GeometryProtocol>(
    backend: &B,
    shape: &B::Object,
    namespace: &B::Object,
) -> Result<B::Object, B::Error> {
    let rotatable = backend.attr(shape, "rotatable")?;
    let rotatable_truth = backend.truth(&rotatable)?;
    drop(rotatable);
    if !rotatable_truth {
        return backend.tuple(std::slice::from_ref(shape));
    }
    let constructor = backend.global(namespace, "Shape")?;
    let key = backend.attr(shape, "shape_key")?;
    let name = backend.attr(shape, "name")?;
    let width = backend.attr(shape, "height")?;
    let height = backend.attr(shape, "width")?;
    let rotatable = backend.attr(shape, "rotatable")?;
    let rotated = backend.call(
        &constructor,
        &[],
        &[
            ("shape_key", key),
            ("name", name),
            ("width", width),
            ("height", height),
            ("rotatable", rotatable),
        ],
    )?;
    let width = backend.attr(shape, "width")?;
    let height = backend.attr(shape, "height")?;
    let equal = backend.compare(Compare::Equal, &width, &height)?;
    drop(width);
    drop(height);
    let is_square = backend.truth(&equal)?;
    drop(equal);
    if is_square {
        backend.tuple(std::slice::from_ref(shape))
    } else {
        backend.tuple(&[shape.clone(), rotated])
    }
}

fn nonpositive<B: GeometryProtocol>(backend: &B, value: &B::Object) -> Result<bool, B::Error> {
    let result = backend.compare(Compare::LessEqual, value, &backend.float(0.0)?)?;
    backend.truth(&result)
}

fn fit_pair<B: GeometryProtocol>(
    backend: &B,
    object: &B::Object,
    width: &B::Object,
    height: &B::Object,
    width_name: &str,
    height_name: &str,
) -> Result<B::Object, B::Error> {
    let object_width = backend.attr(object, width_name)?;
    let first = backend.compare(Compare::LessEqual, width, &object_width)?;
    drop(object_width);
    if !backend.truth(&first)? {
        return Ok(first);
    }
    drop(first);
    let object_height = backend.attr(object, height_name)?;
    backend.compare(Compare::LessEqual, height, &object_height)
}

/// 计算一个旋转方向的惰性适配结果 / Compute one lazy rotation-fit result.
pub fn shape_fit_item<B: GeometryProtocol>(
    backend: &B,
    rotation: &B::Object,
    width: &B::Object,
    height: &B::Object,
) -> Result<B::Object, B::Error> {
    let rotated_width = backend.attr(rotation, "width")?;
    let first = backend.compare(Compare::LessEqual, &rotated_width, width)?;
    drop(rotated_width);
    if !backend.truth(&first)? {
        return Ok(first);
    }
    drop(first);
    let rotated_height = backend.attr(rotation, "height")?;
    backend.compare(Compare::LessEqual, &rotated_height, height)
}

#[cfg(test)]
mod release_order_tests {
    use std::cell::RefCell;
    use std::rc::Rc;

    use super::{Binary, Compare, GeometryProtocol, Metric, metric};

    #[derive(Clone, Debug)]
    enum Number {
        Width(Rc<RefCell<Vec<&'static str>>>),
        Height(Rc<RefCell<Vec<&'static str>>>),
        Sum,
        Scalar,
    }

    impl Drop for Number {
        fn drop(&mut self) {
            match self {
                Self::Width(events) => events.borrow_mut().push("release width"),
                Self::Height(events) => events.borrow_mut().push("release height"),
                Self::Sum | Self::Scalar => {}
            }
        }
    }

    struct RecordingBackend {
        events: Rc<RefCell<Vec<&'static str>>>,
    }

    impl GeometryProtocol for RecordingBackend {
        type Object = Number;
        type Error = ();

        fn attr(&self, _object: &Self::Object, name: &str) -> Result<Self::Object, Self::Error> {
            self.events.borrow_mut().push(match name {
                "width" => "read width",
                "height" => "read height",
                _ => "unexpected attribute",
            });
            match name {
                "width" => Ok(Number::Width(self.events.clone())),
                "height" => Ok(Number::Height(self.events.clone())),
                _ => unreachable!("unexpected attribute in perimeter test"),
            }
        }

        fn global(
            &self,
            _namespace: &Self::Object,
            _name: &str,
        ) -> Result<Self::Object, Self::Error> {
            unreachable!("perimeter test does not resolve a global")
        }

        fn call(
            &self,
            _callable: &Self::Object,
            _args: &[Self::Object],
            _kwargs: &[(&str, Self::Object)],
        ) -> Result<Self::Object, Self::Error> {
            unreachable!("perimeter test does not call an object")
        }

        fn float(&self, _value: f64) -> Result<Self::Object, Self::Error> {
            Ok(Number::Scalar)
        }

        fn string(&self, _value: &str) -> Result<Self::Object, Self::Error> {
            unreachable!("perimeter test does not create a string")
        }

        fn boolean(&self, _value: bool) -> Result<Self::Object, Self::Error> {
            unreachable!("perimeter test does not create a boolean")
        }

        fn none(&self) -> Self::Object {
            unreachable!("perimeter test does not create null")
        }

        fn is_none(&self, _value: &Self::Object) -> bool {
            false
        }

        fn is_true(&self, _value: &Self::Object) -> bool {
            false
        }

        fn truth(&self, _value: &Self::Object) -> Result<bool, Self::Error> {
            unreachable!("perimeter test does not test truth")
        }

        fn binary(
            &self,
            op: Binary,
            left: &Self::Object,
            right: &Self::Object,
        ) -> Result<Self::Object, Self::Error> {
            assert!(matches!(op, Binary::Add));
            assert!(matches!(left, Number::Width(_)));
            assert!(matches!(right, Number::Height(_)));
            self.events.borrow_mut().push("add");
            Ok(Number::Sum)
        }

        fn double(&self, value: Self::Object) -> Result<Self::Object, Self::Error> {
            assert!(matches!(value, Number::Sum));
            self.events.borrow_mut().push("double");
            Ok(Number::Scalar)
        }

        fn compare(
            &self,
            _op: Compare,
            _left: &Self::Object,
            _right: &Self::Object,
        ) -> Result<Self::Object, Self::Error> {
            unreachable!("perimeter test does not compare values")
        }

        fn tuple(&self, _values: &[Self::Object]) -> Result<Self::Object, Self::Error> {
            unreachable!("perimeter test does not create a tuple")
        }

        fn iter(&self, _object: &Self::Object) -> Result<Self::Object, Self::Error> {
            unreachable!("perimeter test does not create an iterator")
        }

        fn fit_results(
            &self,
            _iterator: &Self::Object,
            _width: &Self::Object,
            _height: &Self::Object,
            _namespace: &Self::Object,
        ) -> Result<Self::Object, Self::Error> {
            unreachable!("perimeter test does not create fit results")
        }
    }

    #[test]
    fn geometry_operands_release_in_reverse_local_order_before_doubling() {
        let events = Rc::new(RefCell::new(Vec::new()));
        let backend = RecordingBackend {
            events: events.clone(),
        };

        let result = metric(
            &backend,
            &Number::Scalar,
            &Number::Scalar,
            Metric::Perimeter,
        )
        .expect("perimeter metric should succeed");

        assert!(matches!(result, Number::Scalar));
        assert_eq!(
            &*events.borrow(),
            &[
                "read width",
                "read height",
                "add",
                "release height",
                "release width",
                "double",
            ]
        );
    }
}

/// 检查形状适配并保留可覆写的旋转方法 / Check shape fit while preserving rotation overrides.
pub fn shape_fits_in<B: GeometryProtocol>(
    backend: &B,
    shape: &B::Object,
    width: &B::Object,
    height: &B::Object,
    namespace: &B::Object,
) -> Result<B::Object, B::Error> {
    if nonpositive(backend, width)? || nonpositive(backend, height)? {
        return backend.boolean(false);
    }
    let any = backend.global(namespace, "any")?;
    let method = backend.attr(shape, "rotations")?;
    let rotations = backend.call(&method, &[], &[])?;
    drop(method);
    let iterator = backend.iter(&rotations)?;
    drop(rotations);
    let results = backend.fit_results(&iterator, width, height, namespace)?;
    drop(iterator);
    backend.call(&any, &[results], &[])
}

/// 检查板材适配，保留比较值及原有求值顺序 / Check sheet fit preserving comparison values and evaluation order.
pub fn sheet_can_fit<B: GeometryProtocol>(
    backend: &B,
    sheet: &B::Object,
    width: &B::Object,
    height: &B::Object,
) -> Result<B::Object, B::Error> {
    if nonpositive(backend, width)? || nonpositive(backend, height)? {
        return backend.boolean(false);
    }
    let grain = backend.attr(sheet, "grain_direction")?;
    if backend.is_true(&grain) {
        return fit_pair(backend, sheet, width, height, "width", "height");
    }
    drop(grain);
    drop(backend.attr(sheet, "grain_direction")?);
    let normal = fit_pair(backend, sheet, width, height, "width", "height")?;
    let rotated = fit_pair(backend, sheet, width, height, "height", "width")?;
    if backend.truth(&normal)? {
        Ok(normal)
    } else {
        Ok(rotated)
    }
}

/// 检查卷材适配 / Check strip fit.
pub fn strip_can_fit<B: GeometryProtocol>(
    backend: &B,
    strip: &B::Object,
    width: &B::Object,
    length: &B::Object,
) -> Result<B::Object, B::Error> {
    if nonpositive(backend, width)? || nonpositive(backend, length)? {
        return backend.boolean(false);
    }
    fit_pair(backend, strip, width, length, "width", "length")
}

/// 旋转板材，保留字段对象身份 / Rotate a sheet while preserving field identities.
pub fn sheet_rotate<B: GeometryProtocol>(
    backend: &B,
    sheet: &B::Object,
    namespace: &B::Object,
) -> Result<B::Object, B::Error> {
    let mut grain = backend.none();
    let existing = backend.attr(sheet, "grain_direction")?;
    let has_grain = !backend.is_none(&existing);
    drop(existing);
    if has_grain {
        let existing = backend.attr(sheet, "grain_direction")?;
        let existing_truth = backend.truth(&existing)?;
        drop(existing);
        grain = backend.boolean(!existing_truth)?;
    }
    let constructor = backend.global(namespace, "Sheet")?;
    let name = backend.attr(sheet, "name")?;
    let width = backend.attr(sheet, "height")?;
    let height = backend.attr(sheet, "width")?;
    let cost = backend.attr(sheet, "cost")?;
    backend.call(
        &constructor,
        &[],
        &[
            ("name", name),
            ("width", width),
            ("height", height),
            ("cost", cost),
            ("grain_direction", grain),
        ],
    )
}
