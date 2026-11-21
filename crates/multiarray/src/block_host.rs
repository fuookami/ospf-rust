//! 宿主稀疏块数组的控制流边界 / Host sparse-block array control-flow boundary.
//!
//! Rust 负责稀疏状态、键遍历、稠密化和映射顺序；宿主只实现键、字典、形状、
//! 数组和回调协议。
//! Rust owns sparse state, key traversal, densification, and map ordering; the
//! host supplies key, dictionary, shape, array, and callback protocols.

/// Python 兼容稀疏块数组的宿主协议。
/// Host protocol for a Python-compatible sparse-block array.
pub trait HostBlockArrayRuntime {
    type Shape;
    type Blocks;
    type Indices;
    type Key;
    type Value;
    type FlatIndex;
    type BlockIterator;
    type Dense;
    type Output;
    type Error;

    fn dimension(&mut self, shape: &Self::Shape) -> Result<usize, Self::Error>;
    fn flat_index(
        &mut self,
        shape: &Self::Shape,
        indices: &Self::Indices,
    ) -> Result<Self::FlatIndex, Self::Error>;
    fn clone_shape(&mut self, shape: &Self::Shape) -> Result<Self::Shape, Self::Error>;
    fn new_blocks(&mut self) -> Result<Self::Blocks, Self::Error>;
    fn clone_blocks(&mut self, blocks: &Self::Blocks) -> Result<Self::Blocks, Self::Error>;
    fn key(&mut self, indices: &Self::Indices) -> Result<Self::Key, Self::Error>;
    fn key_indices(&mut self, key: &Self::Key) -> Result<Self::Indices, Self::Error>;
    fn get_block(
        &mut self,
        blocks: &Self::Blocks,
        key: &Self::Key,
    ) -> Result<Option<Self::Value>, Self::Error>;
    fn set_block(
        &mut self,
        blocks: &mut Self::Blocks,
        key: Self::Key,
        value: Self::Value,
    ) -> Result<(), Self::Error>;
    fn block_count(&mut self, blocks: &Self::Blocks) -> Result<usize, Self::Error>;
    fn begin_blocks(&mut self, blocks: &Self::Blocks) -> Result<Self::BlockIterator, Self::Error>;
    fn next_block(
        &mut self,
        iterator: &mut Self::BlockIterator,
    ) -> Result<Option<(Self::Key, Self::Value)>, Self::Error>;
    fn clone_value(&mut self, value: &Self::Value) -> Result<Self::Value, Self::Error>;
    fn transform(
        &mut self,
        callback: &Self::Value,
        value: &Self::Value,
    ) -> Result<Self::Value, Self::Error>;
    fn allocate_dense(
        &mut self,
        shape: &Self::Shape,
        default: &Self::Value,
    ) -> Result<Self::Dense, Self::Error>;
    fn set_dense_cell(
        &mut self,
        dense: &mut Self::Dense,
        index: Self::FlatIndex,
        value: Self::Value,
    ) -> Result<(), Self::Error>;
    fn publish_dense(
        &mut self,
        shape: &Self::Shape,
        dense: Self::Dense,
    ) -> Result<Self::Output, Self::Error>;
}

/// Rust 持有的稀疏块数组状态。
/// Sparse-block array state held by Rust.
pub struct HostBlockArray<Shape, Value, Blocks> {
    shape: Shape,
    default: Value,
    blocks: Blocks,
}

impl<Shape, Value, Blocks> HostBlockArray<Shape, Value, Blocks> {
    /// 创建空稀疏状态；形状和默认值对象所有权转交给 Rust 状态。
    /// Create empty sparse state and transfer shape/default ownership to Rust.
    pub fn new<R>(runtime: &mut R, shape: Shape, default: Value) -> Result<Self, R::Error>
    where
        R: HostBlockArrayRuntime<Shape = Shape, Value = Value, Blocks = Blocks>,
    {
        Ok(Self {
            shape,
            default,
            blocks: runtime.new_blocks()?,
        })
    }

    /// 读取构造时保存的宿主形状对象。
    /// Read the host shape object retained at construction.
    pub fn shape(&self) -> &Shape {
        &self.shape
    }

    /// 读取构造时保存的宿主默认值对象。
    /// Read the host default-value object retained at construction.
    pub fn default(&self) -> &Value {
        &self.default
    }

    /// 读取 Rust 状态持有的宿主块存储。
    /// Read the host block storage retained by the Rust state.
    pub fn stored_blocks(&self) -> &Blocks {
        &self.blocks
    }

    pub fn ndim<R>(&self, runtime: &mut R) -> Result<usize, R::Error>
    where
        R: HostBlockArrayRuntime<Shape = Shape>,
    {
        runtime.dimension(&self.shape)
    }

    /// 读取已存储值；未命中时由 Rust 返回默认值。
    /// Read a stored value; Rust returns the default on a miss.
    pub fn get<R>(&self, runtime: &mut R, indices: &R::Indices) -> Result<Value, R::Error>
    where
        R: HostBlockArrayRuntime<Shape = Shape, Value = Value, Blocks = Blocks>,
    {
        let key = runtime.key(indices)?;
        runtime
            .get_block(&self.blocks, &key)?
            .map_or_else(|| runtime.clone_value(&self.default), Ok)
    }

    /// 写入值并保留宿主字典的插入和覆盖顺序。
    /// Write a value while preserving host-dict insertion and overwrite order.
    pub fn set<R>(
        &mut self,
        runtime: &mut R,
        indices: &R::Indices,
        value: Value,
    ) -> Result<(), R::Error>
    where
        R: HostBlockArrayRuntime<Shape = Shape, Value = Value, Blocks = Blocks>,
    {
        let key = runtime.key(indices)?;
        runtime.set_block(&mut self.blocks, key, value)
    }

    /// 发布稀疏字典副本。
    /// Publish a copy of the sparse dictionary.
    pub fn blocks<R>(&self, runtime: &mut R) -> Result<Blocks, R::Error>
    where
        R: HostBlockArrayRuntime<Shape = Shape, Value = Value, Blocks = Blocks>,
    {
        runtime.clone_blocks(&self.blocks)
    }

    pub fn block_count<R>(&self, runtime: &mut R) -> Result<usize, R::Error>
    where
        R: HostBlockArrayRuntime<Shape = Shape, Value = Value, Blocks = Blocks>,
    {
        runtime.block_count(&self.blocks)
    }

    /// 按存储顺序写入宿主稠密数组。
    /// Write stored values to a host dense array in storage order.
    pub fn to_dense<R>(&self, runtime: &mut R) -> Result<R::Output, R::Error>
    where
        R: HostBlockArrayRuntime<Shape = Shape, Value = Value, Blocks = Blocks>,
    {
        let mut dense = runtime.allocate_dense(&self.shape, &self.default)?;
        let mut iterator = runtime.begin_blocks(&self.blocks)?;
        while let Some((key, value)) = runtime.next_block(&mut iterator)? {
            let indices = runtime.key_indices(&key)?;
            let index = runtime.flat_index(&self.shape, &indices)?;
            runtime.set_dense_cell(&mut dense, index, value)?;
        }
        runtime.publish_dense(&self.shape, dense)
    }

    /// 按默认值、随后插入顺序应用回调，并发布新的稀疏状态。
    /// Apply the callback to the default and then insertion order, publishing new sparse state.
    pub fn map<R>(&self, runtime: &mut R, callback: &Value) -> Result<Self, R::Error>
    where
        R: HostBlockArrayRuntime<Shape = Shape, Value = Value, Blocks = Blocks>,
    {
        let shape = runtime.clone_shape(&self.shape)?;
        let default = runtime.transform(callback, &self.default)?;
        let mut output = Self::new(runtime, shape, default)?;
        let mut iterator = runtime.begin_blocks(&self.blocks)?;
        while let Some((key, value)) = runtime.next_block(&mut iterator)? {
            let value = runtime.transform(callback, &value)?;
            runtime.set_block(&mut output.blocks, key, value)?;
        }
        Ok(output)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::{BTreeMap, VecDeque};

    #[derive(Default)]
    struct Runtime {
        callback_order: Vec<i32>,
    }

    impl HostBlockArrayRuntime for Runtime {
        type Shape = Vec<usize>;
        type Blocks = BTreeMap<Vec<usize>, i32>;
        type Indices = Vec<usize>;
        type Key = Vec<usize>;
        type Value = i32;
        type FlatIndex = usize;
        type BlockIterator = VecDeque<(Vec<usize>, i32)>;
        type Dense = Vec<i32>;
        type Output = Vec<i32>;
        type Error = ();

        fn dimension(&mut self, shape: &Self::Shape) -> Result<usize, Self::Error> {
            Ok(shape.len())
        }

        fn flat_index(
            &mut self,
            shape: &Self::Shape,
            indices: &Self::Indices,
        ) -> Result<usize, Self::Error> {
            Ok(indices
                .iter()
                .zip(shape)
                .fold(0, |index, (axis, len)| index * len + axis))
        }

        fn clone_shape(&mut self, shape: &Self::Shape) -> Result<Self::Shape, Self::Error> {
            Ok(shape.clone())
        }

        fn new_blocks(&mut self) -> Result<Self::Blocks, Self::Error> {
            Ok(BTreeMap::new())
        }

        fn clone_blocks(&mut self, blocks: &Self::Blocks) -> Result<Self::Blocks, Self::Error> {
            Ok(blocks.clone())
        }

        fn key(&mut self, indices: &Self::Indices) -> Result<Self::Key, Self::Error> {
            Ok(indices.to_vec())
        }

        fn key_indices(&mut self, key: &Self::Key) -> Result<Self::Indices, Self::Error> {
            Ok(key.clone())
        }

        fn get_block(
            &mut self,
            blocks: &Self::Blocks,
            key: &Self::Key,
        ) -> Result<Option<Self::Value>, Self::Error> {
            Ok(blocks.get(key).copied())
        }

        fn set_block(
            &mut self,
            blocks: &mut Self::Blocks,
            key: Self::Key,
            value: Self::Value,
        ) -> Result<(), Self::Error> {
            blocks.insert(key, value);
            Ok(())
        }

        fn block_count(&mut self, blocks: &Self::Blocks) -> Result<usize, Self::Error> {
            Ok(blocks.len())
        }

        fn begin_blocks(
            &mut self,
            blocks: &Self::Blocks,
        ) -> Result<Self::BlockIterator, Self::Error> {
            Ok(blocks
                .iter()
                .map(|(key, value)| (key.clone(), *value))
                .collect())
        }

        fn next_block(
            &mut self,
            iterator: &mut Self::BlockIterator,
        ) -> Result<Option<(Self::Key, Self::Value)>, Self::Error> {
            Ok(iterator.pop_front())
        }

        fn clone_value(&mut self, value: &Self::Value) -> Result<Self::Value, Self::Error> {
            Ok(*value)
        }

        fn transform(
            &mut self,
            callback: &Self::Value,
            value: &Self::Value,
        ) -> Result<Self::Value, Self::Error> {
            self.callback_order.push(*value);
            Ok(value + callback)
        }

        fn allocate_dense(
            &mut self,
            shape: &Self::Shape,
            default: &Self::Value,
        ) -> Result<Self::Dense, Self::Error> {
            Ok(vec![*default; shape.iter().product()])
        }

        fn set_dense_cell(
            &mut self,
            dense: &mut Self::Dense,
            index: Self::FlatIndex,
            value: Self::Value,
        ) -> Result<(), Self::Error> {
            dense[index] = value;
            Ok(())
        }

        fn publish_dense(
            &mut self,
            _shape: &Self::Shape,
            dense: Self::Dense,
        ) -> Result<Self::Output, Self::Error> {
            Ok(dense)
        }
    }

    #[test]
    fn stateful_get_set_dense_and_map_keep_order() {
        let mut runtime = Runtime::default();
        let mut sparse: HostBlockArray<Vec<usize>, i32, BTreeMap<Vec<usize>, i32>> =
            HostBlockArray::new(&mut runtime, vec![2, 3], 0).expect("create sparse state");
        sparse.set(&mut runtime, &vec![1, 2], 7).expect("set value");
        sparse.set(&mut runtime, &vec![0, 1], 5).expect("set value");

        assert_eq!(sparse.get(&mut runtime, &vec![1, 2]), Ok(7));
        assert_eq!(sparse.get(&mut runtime, &vec![1, 1]), Ok(0));
        assert_eq!(sparse.block_count(&mut runtime), Ok(2));
        assert_eq!(sparse.to_dense(&mut runtime), Ok(vec![0, 5, 0, 0, 0, 7]));

        let mapped = sparse.map(&mut runtime, &10).expect("map state");
        assert_eq!(runtime.callback_order, vec![0, 5, 7]);
        assert_eq!(mapped.get(&mut runtime, &vec![0, 1]), Ok(15));
        assert_eq!(mapped.get(&mut runtime, &vec![1, 2]), Ok(17));
        assert_eq!(mapped.get(&mut runtime, &vec![1, 1]), Ok(10));
    }
}
