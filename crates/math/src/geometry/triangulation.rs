//! 扇形三角剖分协议 / Fan triangulation protocols
//!
//! The domain layer owns the fan selection and ordering work. The host only
//! supplies sequence length and indexed object access so Python list subclasses,
//! custom sequences and their errors remain observable at the protocol boundary.
//!
//! 领域层拥有扇形选择与排序逻辑。宿主只提供序列长度和索引对象访问，使 Python
//! 列表子类、自定义序列及其异常继续在协议边界上保持可观察。

/// Host operations required by fan triangulation.
///
/// 扇形三角剖分所需的宿主操作。
pub trait BareFanTriangulationProtocol {
    /// Identity-preserving host object. / 保留身份的宿主对象。
    type Object: Clone;
    /// Host error. / 宿主错误。
    type Error;

    /// Read the current sequence length. / 读取当前序列长度。
    fn len(&self, points: &Self::Object) -> Result<usize, Self::Error>;

    /// Read one sequence item by zero-based index. / 按从零开始的索引读取序列项。
    fn get(&self, points: &Self::Object, index: usize) -> Result<Self::Object, Self::Error>;
}

/// Build fan triangles in the baseline observable order.
///
/// 按基线可观察顺序构建扇形三角形。
///
/// The first length read is only the short-input guard. The fan center is read
/// next, and a second length read determines the iteration upper bound. Every
/// iteration reads the second and third vertices in ascending index order.
///
/// 第一次长度读取只用于短输入保护；随后读取扇心，第二次长度读取决定循环上界；
/// 每次迭代按升序索引读取第二、第三个顶点。
pub fn bare_fan_triangulate_with<P: BareFanTriangulationProtocol>(
    backend: &P,
    points: &P::Object,
) -> Result<Vec<[P::Object; 3]>, P::Error> {
    let initial_len = backend.len(points)?;
    if initial_len < 3 {
        return Ok(Vec::new());
    }

    let center = backend.get(points, 0)?;
    let final_len = backend.len(points)?;
    let mut triangles = Vec::new();
    for index in 1..final_len.saturating_sub(1) {
        let second = backend.get(points, index)?;
        let third = backend.get(points, index + 1)?;
        triangles.push([center.clone(), second, third]);
    }
    Ok(triangles)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::collections::VecDeque;

    #[derive(Clone, Debug, Eq, PartialEq)]
    struct Value(usize);

    struct ProtocolBackend {
        lengths: RefCell<VecDeque<usize>>,
        calls: RefCell<Vec<String>>,
        fail_len_call: Option<usize>,
        fail_get_index: Option<usize>,
    }

    impl ProtocolBackend {
        fn new(lengths: impl IntoIterator<Item = usize>) -> Self {
            Self {
                lengths: RefCell::new(lengths.into_iter().collect()),
                calls: RefCell::new(Vec::new()),
                fail_len_call: None,
                fail_get_index: None,
            }
        }
    }

    impl BareFanTriangulationProtocol for ProtocolBackend {
        type Object = Value;
        type Error = &'static str;

        fn len(&self, _points: &Self::Object) -> Result<usize, Self::Error> {
            let call = {
                let mut calls = self.calls.borrow_mut();
                calls.push("len".to_string());
                calls.iter().filter(|value| value.as_str() == "len").count()
            };
            if self.fail_len_call == Some(call) {
                return Err("length failed");
            }
            self.lengths
                .borrow_mut()
                .pop_front()
                .ok_or("missing test length")
        }

        fn get(&self, _points: &Self::Object, index: usize) -> Result<Self::Object, Self::Error> {
            self.calls.borrow_mut().push(format!("get:{index}"));
            if self.fail_get_index == Some(index) {
                return Err("index failed");
            }
            Ok(Value(index))
        }
    }

    #[test]
    fn fan_triangulation_preserves_baseline_protocol_order() {
        let backend = ProtocolBackend::new([4, 4]);
        let triangles = bare_fan_triangulate_with(&backend, &Value(99)).unwrap();

        assert_eq!(
            triangles,
            vec![
                [Value(0), Value(1), Value(2)],
                [Value(0), Value(2), Value(3)],
            ]
        );
        assert_eq!(
            *backend.calls.borrow(),
            ["len", "get:0", "len", "get:1", "get:2", "get:2", "get:3"]
        );
    }

    #[test]
    fn short_input_reads_length_once_and_no_items() {
        let backend = ProtocolBackend::new([2]);
        assert_eq!(
            bare_fan_triangulate_with(&backend, &Value(99)).unwrap(),
            Vec::<[Value; 3]>::new()
        );
        assert_eq!(*backend.calls.borrow(), ["len"]);
    }

    #[test]
    fn second_length_read_controls_the_iteration_bound() {
        let backend = ProtocolBackend::new([4, 2]);
        assert_eq!(
            bare_fan_triangulate_with(&backend, &Value(99)).unwrap(),
            Vec::<[Value; 3]>::new()
        );
        assert_eq!(*backend.calls.borrow(), ["len", "get:0", "len"]);
    }

    #[test]
    fn host_failures_short_circuit_at_the_same_protocol_step() {
        let mut length_failure = ProtocolBackend::new([4, 4]);
        length_failure.fail_len_call = Some(2);
        assert_eq!(
            bare_fan_triangulate_with(&length_failure, &Value(99)),
            Err("length failed")
        );
        assert_eq!(*length_failure.calls.borrow(), ["len", "get:0", "len"]);

        let mut item_failure = ProtocolBackend::new([4, 4]);
        item_failure.fail_get_index = Some(2);
        assert_eq!(
            bare_fan_triangulate_with(&item_failure, &Value(99)),
            Err("index failed")
        );
        assert_eq!(
            *item_failure.calls.borrow(),
            ["len", "get:0", "len", "get:1", "get:2"]
        );
    }
}
