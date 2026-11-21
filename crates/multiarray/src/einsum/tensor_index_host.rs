//! 张量表达式索引的宿主协议。 / Host protocols for tensor-expression indices.

/// 张量索引计算的宿主局部值。 / Host locals for tensor-index computation.
#[derive(Clone, Copy)]
#[repr(usize)]
pub enum TensorIndexLocal {
    /// 累积结果。 / Accumulated result.
    Result,
    /// 当前输入标签。 / Current input label.
    Label,
    /// 自由索引集合。 / Free-index set.
    Free,
    /// 已见求和索引集合。 / Set of seen summation indices.
    Seen,
    /// 当前索引。 / Current index.
    Index,
}

/// 张量索引局部值数量。 / Number of tensor-index local slots.
pub const TENSOR_INDEX_LOCAL_COUNT: usize = TensorIndexLocal::Index as usize + 1;

/// 张量表达式索引计算所需的宿主协议。 / Host protocols for tensor-index calculations.
pub trait TensorIndexHost {
    /// 宿主对象。 / Host object.
    type Value;
    /// 宿主迭代器。 / Host iterator.
    type Iterator;
    /// 宿主错误。 / Host error.
    type Error;

    /// 保留当前局部值至调用结束或 traceback 清除。 / Retain a local for the host traceback.
    fn retain(&self, slot: TensorIndexLocal, value: &Self::Value) -> Result<(), Self::Error>;
    /// 读取表达式的输入。 / Read the expression inputs.
    fn inputs(&self, expression: &Self::Value) -> Result<Self::Value, Self::Error>;
    /// 读取表达式的全部输入索引属性。 / Read its all-input-indices property.
    fn all_indices(&self, expression: &Self::Value) -> Result<Self::Value, Self::Error>;
    /// 从表达式自由索引构造宿主集合。 / Build a host set from its free indices.
    fn free_set(&self, expression: &Self::Value) -> Result<Self::Value, Self::Error>;
    /// 创建空宿主集合。 / Create an empty host set.
    fn empty_set(&self) -> Result<Self::Value, Self::Error>;
    /// 创建宿主列表。 / Create a host list.
    fn list(&self) -> Self::Value;
    /// 创建宿主迭代器。 / Create a host iterator.
    fn iter(&self, value: &Self::Value) -> Result<Self::Iterator, Self::Error>;
    /// 推进宿主迭代器。 / Advance a host iterator.
    fn next(&self, iterator: &mut Self::Iterator) -> Result<Option<Self::Value>, Self::Error>;
    /// 使用标签的 indices 扩展列表。 / Extend a list with a label's indices.
    fn extend_indices(&self, list: &Self::Value, label: &Self::Value) -> Result<(), Self::Error>;
    /// 使用宿主包含协议。 / Use the host containment protocol.
    fn contains(&self, set: &Self::Value, value: &Self::Value) -> Result<bool, Self::Error>;
    /// 调用宿主集合的 add。 / Call the host set's add method.
    fn add(&self, set: &Self::Value, value: &Self::Value) -> Result<(), Self::Error>;
    /// 向宿主列表追加值。 / Append a value to a host list.
    fn append(&self, list: &Self::Value, value: &Self::Value) -> Result<(), Self::Error>;
    /// 调用宿主元组构造器。 / Call the host tuple constructor.
    fn tuple(&self, value: &Self::Value) -> Result<Self::Value, Self::Error>;
}

/// 按输入顺序连接所有标签索引。 / Concatenate label indices in input order.
pub fn host_all_input_indices<H: TensorIndexHost>(
    host: &H,
    expression: &H::Value,
) -> Result<H::Value, H::Error> {
    let result = host.list();
    host.retain(TensorIndexLocal::Result, &result)?;
    let inputs = host.inputs(expression)?;
    let mut iterator = host.iter(&inputs)?;
    drop(inputs);
    while let Some(label) = host.next(&mut iterator)? {
        host.retain(TensorIndexLocal::Label, &label)?;
        host.extend_indices(&result, &label)?;
    }
    drop(iterator);
    host.tuple(&result)
}

/// 按首次出现顺序筛出不在输出中的输入索引。 /
/// Select input indices absent from the output in first-occurrence order.
pub fn host_summation_indices<H: TensorIndexHost>(
    host: &H,
    expression: &H::Value,
) -> Result<H::Value, H::Error> {
    let free = host.free_set(expression)?;
    host.retain(TensorIndexLocal::Free, &free)?;
    let seen = host.empty_set()?;
    host.retain(TensorIndexLocal::Seen, &seen)?;
    let result = host.list();
    host.retain(TensorIndexLocal::Result, &result)?;
    let indices = host.all_indices(expression)?;
    let mut iterator = host.iter(&indices)?;
    drop(indices);
    while let Some(index) = host.next(&mut iterator)? {
        host.retain(TensorIndexLocal::Index, &index)?;
        if !host.contains(&free, &index)? && !host.contains(&seen, &index)? {
            host.add(&seen, &index)?;
            host.append(&result, &index)?;
        }
    }
    drop(iterator);
    host.tuple(&result)
}
