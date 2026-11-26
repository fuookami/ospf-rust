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
    /// 操作数数量协议的输入。 / Input for the operand-count protocol.
    NumOperandsInput,
    /// 表示协议读取的输入。 / Inputs read by the representation protocol.
    ReprInputs,
    /// 已连接输入索引。 / Joined input indices.
    ReprJoinedInputs,
    /// 表示协议读取的输出索引。 / Output indices read by the representation protocol.
    ReprOutputIndices,
    /// 已连接输出索引。 / Joined output indices.
    ReprJoinedOutput,
}

/// 张量索引局部值数量。 / Number of tensor-index local slots.
pub const TENSOR_INDEX_LOCAL_COUNT: usize = TensorIndexLocal::ReprJoinedOutput as usize + 1;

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
    /// 调用宿主长度协议。 / Invoke the host length protocol.
    fn length(&self, value: &Self::Value) -> Result<Self::Value, Self::Error>;
    /// 读取表达式的全部输入索引属性。 / Read its all-input-indices property.
    fn all_indices(&self, expression: &Self::Value) -> Result<Self::Value, Self::Error>;
    /// 读取表达式输出标签的 indices。 / Read the output label's indices.
    fn output_indices(&self, expression: &Self::Value) -> Result<Self::Value, Self::Error>;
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
    /// 将每个标签的 indices 用空串连接。 / Join each label's indices with an empty separator.
    fn joined_label_indices(&self, labels: Self::Iterator) -> Result<Self::Iterator, Self::Error>;
    /// 使用宿主字符串的 join 协议。 / Use the host string join protocol.
    fn join(&self, separator: &str, values: Self::Iterator) -> Result<Self::Value, Self::Error>;
    /// 按历史 f-string 语义格式化表达式。 / Format the expression with historical f-string semantics.
    fn format_tensor_expression(
        &self,
        inputs: &Self::Value,
        output: &Self::Value,
    ) -> Result<Self::Value, Self::Error>;
    /// 使用宿主包含协议。 / Use the host containment protocol.
    fn contains(&self, set: &Self::Value, value: &Self::Value) -> Result<bool, Self::Error>;
    /// 调用宿主集合的 add。 / Call the host set's add method.
    fn add(&self, set: &Self::Value, value: &Self::Value) -> Result<(), Self::Error>;
    /// 向宿主列表追加值。 / Append a value to a host list.
    fn append(&self, list: &Self::Value, value: &Self::Value) -> Result<(), Self::Error>;
    /// 调用宿主元组构造器。 / Call the host tuple constructor.
    fn tuple(&self, value: &Self::Value) -> Result<Self::Value, Self::Error>;
}

/// 通过宿主长度协议读取操作数数量。 / Read the operand count through the host length protocol.
pub fn host_num_operands<H: TensorIndexHost>(
    host: &H,
    expression: &H::Value,
) -> Result<H::Value, H::Error> {
    let inputs = host.inputs(expression)?;
    host.retain(TensorIndexLocal::NumOperandsInput, &inputs)?;
    host.length(&inputs)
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

/// 按历史 Python 表达式格式化张量。 / Format a tensor using the historical Python expression.
pub fn host_tensor_repr<H: TensorIndexHost>(
    host: &H,
    expression: &H::Value,
) -> Result<H::Value, H::Error> {
    let inputs = host.inputs(expression)?;
    host.retain(TensorIndexLocal::ReprInputs, &inputs)?;
    let labels = host.iter(&inputs)?;
    let joined_labels = host.joined_label_indices(labels)?;
    let joined_inputs = host.join(",", joined_labels)?;
    host.retain(TensorIndexLocal::ReprJoinedInputs, &joined_inputs)?;

    let output = host.output_indices(expression)?;
    host.retain(TensorIndexLocal::ReprOutputIndices, &output)?;
    let output_indices = host.iter(&output)?;
    let joined_output = host.join("", output_indices)?;
    host.retain(TensorIndexLocal::ReprJoinedOutput, &joined_output)?;

    host.format_tensor_expression(&joined_inputs, &joined_output)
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
