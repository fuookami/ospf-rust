//! 索引映射的宿主协议。 / Host protocols for index mapping.

use num_bigint::BigInt;

/// 对精确整数索引执行偏移。 / Add an offset to exact integer indices.
pub fn offset_exact_index(index: BigInt, offset: BigInt) -> BigInt {
    index + offset
}

/// 保留宿主索引、偏移和运算协议的映射边界。 /
/// Mapping boundary preserving host indices, offsets, and arithmetic protocols.
pub trait HostIndexOffset {
    /// 源索引。 / Source index.
    type Index;
    /// 偏移值。 / Offset value.
    type Offset;
    /// 映射后的索引。 / Mapped index.
    type Mapped;
    /// 单索引输出。 / Single-index output.
    type Output;
    /// 多索引输出。 / Multi-index output.
    type Outputs;
    /// 宿主协议错误。 / Host protocol error.
    type Error;

    /// 读取当前偏移。 / Read the current offset.
    fn offset(&mut self) -> Result<Self::Offset, Self::Error>;
    /// 按宿主运算协议添加偏移。 / Add the offset through the host arithmetic protocol.
    fn add_offset(
        &mut self,
        index: &Self::Index,
        offset: &Self::Offset,
    ) -> Result<Self::Mapped, Self::Error>;
    /// 发布单个映射结果。 / Publish one mapped result.
    fn publish_index(&mut self, mapped: Self::Mapped) -> Result<Self::Output, Self::Error>;
    /// 发布多索引映射结果。 / Publish multiple mapped results.
    fn publish_indices(&mut self, mapped: Vec<Self::Mapped>) -> Result<Self::Outputs, Self::Error>;
    /// 构造结果容量错误。 / Construct a result-capacity error.
    fn capacity_error(&mut self) -> Self::Error;
}

/// 映射单个宿主索引。 / Map one host index.
pub fn map_host_offset_index<H: HostIndexOffset>(
    host: &mut H,
    index: &H::Index,
) -> Result<H::Output, H::Error> {
    let offset = host.offset()?;
    let mapped = host.add_offset(index, &offset)?;
    host.publish_index(mapped)
}

/// 按输入迭代顺序映射宿主索引。 / Map host indices in input iteration order.
pub fn map_host_offset_indices<H, I>(host: &mut H, indices: I) -> Result<H::Outputs, H::Error>
where
    H: HostIndexOffset,
    I: IntoIterator<Item = Result<H::Index, H::Error>>,
{
    let mut mapped = Vec::new();
    for index in indices {
        let index = index?;
        mapped.try_reserve(1).map_err(|_| host.capacity_error())?;
        let offset = host.offset()?;
        mapped.push(host.add_offset(&index, &offset)?);
    }
    host.publish_indices(mapped)
}

/// 按位置配对索引和偏移的宿主协议。 /
/// Host protocol for positionally pairing indices and offsets.
///
/// 读取顺序对应 Python ``zip(indices, offsets, strict=False)``：
/// 先读取索引，再读取偏移；任一侧耗尽即停止。
/// The read order matches Python ``zip(indices, offsets, strict=False)``:
/// read an index, then its offset, and stop when either side is exhausted.
pub trait HostAxisOffset {
    /// 源索引。 / Source index.
    type Index;
    /// 当前轴的偏移。 / Offset for the current axis.
    type Offset;
    /// 映射后的索引。 / Mapped index.
    type Mapped;
    /// 映射结果元组。 / Mapped result tuple.
    type Output;
    /// 宿主协议错误。 / Host protocol error.
    type Error;

    /// 读取下一个源索引。 / Read the next source index.
    fn next_index(&mut self) -> Result<Option<Self::Index>, Self::Error>;
    /// 读取下一个偏移。 / Read the next offset.
    fn next_offset(&mut self) -> Result<Option<Self::Offset>, Self::Error>;
    /// 按宿主运算协议添加当前轴的偏移。 /
    /// Add the current axis offset through the host arithmetic protocol.
    fn add_axis_offset(
        &mut self,
        index: &Self::Index,
        offset: &Self::Offset,
    ) -> Result<Self::Mapped, Self::Error>;
    /// 发布完整映射结果。 / Publish the complete mapping result.
    fn publish_axis_offsets(
        &mut self,
        mapped: Vec<Self::Mapped>,
    ) -> Result<Self::Output, Self::Error>;
    /// 构造结果容量错误。 / Construct a result-capacity error.
    fn capacity_error(&mut self) -> Self::Error;
}

/// 按位置配对并映射索引和偏移。 / Map positionally paired indices and offsets.
pub fn map_host_axis_offsets<H: HostAxisOffset>(host: &mut H) -> Result<H::Output, H::Error> {
    let mut mapped = Vec::new();
    loop {
        let Some(index) = host.next_index()? else {
            break;
        };
        let Some(offset) = host.next_offset()? else {
            break;
        };
        mapped.try_reserve(1).map_err(|_| host.capacity_error())?;
        mapped.push(host.add_axis_offset(&index, &offset)?);
    }
    host.publish_axis_offsets(mapped)
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Host {
        offsets: std::vec::IntoIter<i32>,
        current_offset: i32,
        events: Vec<String>,
        fail_on: Option<i32>,
    }

    impl HostIndexOffset for Host {
        type Index = i32;
        type Offset = i32;
        type Mapped = i32;
        type Output = i32;
        type Outputs = Vec<i32>;
        type Error = String;

        fn offset(&mut self) -> Result<i32, Self::Error> {
            self.events.push("offset".to_string());
            self.current_offset = self.offsets.next().unwrap_or(self.current_offset);
            Ok(self.current_offset)
        }

        fn add_offset(&mut self, index: &i32, offset: &i32) -> Result<i32, Self::Error> {
            self.events.push(format!("add:{index}:{offset}"));
            if self.fail_on == Some(*index) {
                Err("add failed".to_string())
            } else {
                Ok(*index + *offset)
            }
        }

        fn publish_index(&mut self, mapped: i32) -> Result<i32, Self::Error> {
            self.events.push("publish-index".to_string());
            Ok(mapped)
        }

        fn publish_indices(&mut self, mapped: Vec<i32>) -> Result<Vec<i32>, Self::Error> {
            self.events.push("publish-indices".to_string());
            Ok(mapped)
        }

        fn capacity_error(&mut self) -> Self::Error {
            "capacity".to_string()
        }
    }

    fn host(offsets: Vec<i32>) -> Host {
        Host {
            current_offset: 0,
            offsets: offsets.into_iter(),
            events: Vec::new(),
            fail_on: None,
        }
    }

    #[test]
    fn exact_integer_offset_supports_arbitrary_width() {
        let index: BigInt = BigInt::from(1) << 4096;
        let offset: BigInt = BigInt::from(-1) * (BigInt::from(1) << 2048);
        assert_eq!(
            offset_exact_index(index.clone(), offset.clone()),
            index + offset
        );
    }

    #[test]
    fn single_and_multiple_mapping_preserve_order() {
        let mut single = host(vec![10]);
        assert_eq!(map_host_offset_index(&mut single, &2), Ok(12));
        assert_eq!(single.events, ["offset", "add:2:10", "publish-index"]);

        let mut multiple = host(vec![10, 20, 30]);
        let indices = [Ok(1), Ok(2), Ok(3)];
        assert_eq!(
            map_host_offset_indices(&mut multiple, indices),
            Ok(vec![11, 22, 33])
        );
        assert_eq!(
            multiple.events,
            [
                "offset",
                "add:1:10",
                "offset",
                "add:2:20",
                "offset",
                "add:3:30",
                "publish-indices"
            ]
        );
    }

    #[test]
    fn mapping_stops_at_input_or_arithmetic_failure_without_publishing() {
        let mut input_failure = host(vec![10, 20]);
        let indices = [Ok(1), Err("input failed".to_string()), Ok(3)];
        assert_eq!(
            map_host_offset_indices(&mut input_failure, indices),
            Err("input failed".to_string())
        );
        assert_eq!(input_failure.events, ["offset", "add:1:10"]);

        let mut arithmetic_failure = host(vec![10, 20, 30]);
        arithmetic_failure.fail_on = Some(2);
        assert_eq!(
            map_host_offset_indices(&mut arithmetic_failure, [Ok(1), Ok(2), Ok(3)]),
            Err("add failed".to_string())
        );
        assert_eq!(
            arithmetic_failure.events,
            ["offset", "add:1:10", "offset", "add:2:20"]
        );
    }

    struct AxisHost {
        indices: std::vec::IntoIter<i32>,
        offsets: std::vec::IntoIter<i32>,
        events: Vec<String>,
    }

    impl HostAxisOffset for AxisHost {
        type Index = i32;
        type Offset = i32;
        type Mapped = i32;
        type Output = Vec<i32>;
        type Error = String;

        fn next_index(&mut self) -> Result<Option<Self::Index>, Self::Error> {
            self.events.push("index".to_string());
            Ok(self.indices.next())
        }

        fn next_offset(&mut self) -> Result<Option<Self::Offset>, Self::Error> {
            self.events.push("offset".to_string());
            Ok(self.offsets.next())
        }

        fn add_axis_offset(
            &mut self,
            index: &Self::Index,
            offset: &Self::Offset,
        ) -> Result<Self::Mapped, Self::Error> {
            self.events.push(format!("add:{index}:{offset}"));
            Ok(*index + *offset)
        }

        fn publish_axis_offsets(
            &mut self,
            mapped: Vec<Self::Mapped>,
        ) -> Result<Self::Output, Self::Error> {
            self.events.push("publish".to_string());
            Ok(mapped)
        }

        fn capacity_error(&mut self) -> Self::Error {
            "capacity".to_string()
        }
    }

    #[test]
    fn axis_mapping_reads_index_before_offset_and_truncates_like_non_strict_zip() {
        let mut long_offsets = AxisHost {
            indices: vec![1, 2].into_iter(),
            offsets: vec![10, 20, 30].into_iter(),
            events: Vec::new(),
        };
        assert_eq!(map_host_axis_offsets(&mut long_offsets), Ok(vec![11, 22]));
        assert_eq!(
            long_offsets.events,
            [
                "index", "offset", "add:1:10", "index", "offset", "add:2:20", "index", "publish"
            ]
        );

        let mut short_offsets = AxisHost {
            indices: vec![1, 2, 3].into_iter(),
            offsets: vec![10].into_iter(),
            events: Vec::new(),
        };
        assert_eq!(map_host_axis_offsets(&mut short_offsets), Ok(vec![11]));
        assert_eq!(
            short_offsets.events,
            ["index", "offset", "add:1:10", "index", "offset", "publish"]
        );
    }
}
