//! 符号维度注册表的宿主键协议实现。
//! Host-key protocol implementation for the symbol-dimension registry.
//!
//! Rust 保存插入时的键哈希，并决定哈希碰撞扫描、等值键覆盖和插入顺序。
//! 宿主只提供键哈希、身份判断和等价性协议。
//! Rust stores the key hash captured at insertion time and owns hash-collision
//! scanning, equivalent-key replacement, and insertion order. The host supplies
//! only key hashing, identity, and equivalence protocols.

use std::sync::{Mutex, MutexGuard};

/// 符号维度注册项。
/// Symbol-dimension registry entry.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SymbolDimensionRegistryEntry<Symbol, Dimension> {
    hash: u64,
    symbol: Symbol,
    dimension: Dimension,
}

impl<Symbol, Dimension> SymbolDimensionRegistryEntry<Symbol, Dimension> {
    /// 返回注册时保存的键哈希。
    /// Return the key hash captured when the entry was registered.
    pub fn hash(&self) -> u64 {
        self.hash
    }

    /// 返回原注册键。
    /// Return the original registered symbol.
    pub fn symbol(&self) -> &Symbol {
        &self.symbol
    }

    /// 返回当前维度。
    /// Return the current dimension.
    pub fn dimension(&self) -> &Dimension {
        &self.dimension
    }
}

/// 保持符号对象、插入顺序并允许宿主比较重入的维度注册表。
/// Dimension registry preserving symbol identity and insertion order while
/// allowing reentrant host comparisons.
#[derive(Debug)]
pub struct SymbolDimensionRegistry<Symbol, Dimension> {
    entries: Mutex<Vec<SymbolDimensionRegistryEntry<Symbol, Dimension>>>,
}

impl<Symbol, Dimension> Default for SymbolDimensionRegistry<Symbol, Dimension> {
    fn default() -> Self {
        Self::new()
    }
}

impl<Symbol, Dimension> SymbolDimensionRegistry<Symbol, Dimension> {
    /// 创建空注册表。
    /// Create an empty registry.
    pub fn new() -> Self {
        Self {
            entries: Mutex::new(Vec::new()),
        }
    }

    /// 注册或覆盖维度并返回被替换的旧值。
    /// Register or replace a dimension and return the replaced old value.
    ///
    /// 查找只扫描哈希相同的项；宿主等价性回调按注册顺序执行。每次回调前临时
    /// 释放内部锁，因此回调可以合法重入注册表。等价键已存在时保留原符号对象
    /// 及其位置，只替换维度。
    /// Lookup scans only entries with the same hash and invokes the host
    /// equivalence callback in registration order. The internal lock is released
    /// before every callback, so the callback may legally re-enter the registry.
    /// When an equivalent key exists, its original symbol object and position are
    /// retained and only the dimension is replaced.
    pub fn register<Error>(
        &self,
        hash: u64,
        symbol: Symbol,
        dimension: Dimension,
        mut is_equivalent: impl FnMut(&Symbol, &Symbol) -> Result<bool, Error>,
    ) -> Result<Option<Dimension>, Error>
    where
        Symbol: Clone,
    {
        let mut index = 0;
        loop {
            let candidate = {
                let entries = self.entries();
                match entries.get(index) {
                    Some(entry) if entry.hash == hash => Some(entry.symbol.clone()),
                    Some(_) => None,
                    None => break,
                }
            };
            index += 1;

            if let Some(candidate) = candidate {
                if is_equivalent(&candidate, &symbol)? {
                    let mut entries = self.entries();
                    return Ok(Some(std::mem::replace(
                        &mut entries[index - 1].dimension,
                        dimension,
                    )));
                }
            }
        }

        self.entries().push(SymbolDimensionRegistryEntry {
            hash,
            symbol,
            dimension,
        });
        Ok(None)
    }

    /// 查找等价键对应的维度副本。
    /// Look up a copied dimension for an equivalent key.
    pub fn get<Query: ?Sized, Error>(
        &self,
        hash: u64,
        query: &Query,
        is_equivalent: impl FnMut(&Symbol, &Query) -> Result<bool, Error>,
    ) -> Result<Option<Dimension>, Error>
    where
        Symbol: Clone,
        Dimension: Clone,
    {
        let Some(index) = self.find_index(hash, query, is_equivalent)? else {
            return Ok(None);
        };
        Ok(Some(self.entries()[index].dimension.clone()))
    }

    /// 判断是否存在等价键。
    /// Check whether an equivalent key exists.
    pub fn contains<Query: ?Sized, Error>(
        &self,
        hash: u64,
        query: &Query,
        is_equivalent: impl FnMut(&Symbol, &Query) -> Result<bool, Error>,
    ) -> Result<bool, Error>
    where
        Symbol: Clone,
    {
        Ok(self.find_index(hash, query, is_equivalent)?.is_some())
    }

    /// 返回等价键所在项的序号。
    /// Return the position of the entry with an equivalent key.
    pub fn index_of<Query: ?Sized, Error>(
        &self,
        hash: u64,
        query: &Query,
        is_equivalent: impl FnMut(&Symbol, &Query) -> Result<bool, Error>,
    ) -> Result<Option<usize>, Error>
    where
        Symbol: Clone,
    {
        self.find_index(hash, query, is_equivalent)
    }

    /// 按插入顺序返回符号快照。
    /// Return a symbol snapshot in insertion order.
    pub fn symbols(&self) -> Vec<Symbol>
    where
        Symbol: Clone,
    {
        self.entries()
            .iter()
            .map(|entry| entry.symbol.clone())
            .collect()
    }

    /// 按插入顺序返回注册项快照。
    /// Return an entry snapshot in insertion order.
    pub fn entries_snapshot(&self) -> Vec<SymbolDimensionRegistryEntry<Symbol, Dimension>>
    where
        Symbol: Clone,
        Dimension: Clone,
    {
        self.entries().clone()
    }

    /// 按注册项序号复制维度。
    /// Copy the dimension at an entry position.
    pub fn dimension_at(&self, index: usize) -> Option<Dimension>
    where
        Dimension: Clone,
    {
        self.entries()
            .get(index)
            .map(|entry| entry.dimension.clone())
    }

    /// 返回注册数量。
    /// Return the registration count.
    pub fn len(&self) -> usize {
        self.entries().len()
    }

    /// 判断注册表是否为空。
    /// Check whether the registry is empty.
    pub fn is_empty(&self) -> bool {
        self.entries().is_empty()
    }

    fn find_index<Query: ?Sized, Error>(
        &self,
        hash: u64,
        query: &Query,
        mut is_equivalent: impl FnMut(&Symbol, &Query) -> Result<bool, Error>,
    ) -> Result<Option<usize>, Error>
    where
        Symbol: Clone,
    {
        let mut index = 0;
        loop {
            let candidate = {
                let entries = self.entries();
                match entries.get(index) {
                    Some(entry) if entry.hash == hash => Some(entry.symbol.clone()),
                    Some(_) => None,
                    None => return Ok(None),
                }
            };

            if let Some(candidate) = candidate {
                if is_equivalent(&candidate, query)? {
                    return Ok(Some(index));
                }
            }
            index += 1;
        }
    }

    fn entries(&self) -> MutexGuard<'_, Vec<SymbolDimensionRegistryEntry<Symbol, Dimension>>> {
        self.entries
            .lock()
            .unwrap_or_else(|error| error.into_inner())
    }
}

#[cfg(test)]
mod tests {
    use super::SymbolDimensionRegistry;

    #[derive(Clone, Debug, PartialEq, Eq)]
    struct Key {
        identity: usize,
        value: &'static str,
    }

    fn equivalent(left: &Key, right: &Key) -> Result<bool, ()> {
        Ok(left.value == right.value)
    }

    #[test]
    fn hash_mismatch_skips_equivalence_protocol() {
        let registry = SymbolDimensionRegistry::new();
        let mut comparisons = 0;
        registry
            .register(
                1,
                Key {
                    identity: 1,
                    value: "x",
                },
                "meters",
                |left, right| {
                    comparisons += 1;
                    equivalent(left, right)
                },
            )
            .unwrap();

        let query = Key {
            identity: 2,
            value: "x",
        };
        let result = registry.get(2, &query, |_, _| {
            comparisons += 1;
            Ok::<_, ()>(true)
        });
        assert_eq!(result, Ok(None));
        assert_eq!(comparisons, 0);
    }

    #[test]
    fn overwrite_preserves_original_key_and_position() {
        let registry = SymbolDimensionRegistry::new();
        let original = Key {
            identity: 1,
            value: "x",
        };
        registry
            .register(7, original.clone(), "meters", equivalent)
            .unwrap();
        let replacement_key = Key {
            identity: 2,
            value: "x",
        };
        let replaced = registry
            .register(7, replacement_key, "seconds", equivalent)
            .unwrap();

        assert_eq!(replaced, Some("meters"));
        assert_eq!(registry.len(), 1);
        assert_eq!(registry.symbols(), [original]);
        let query = Key {
            identity: 99,
            value: "x",
        };
        assert_eq!(registry.get(7, &query, equivalent), Ok(Some("seconds")));
    }

    #[test]
    fn collision_scans_equivalent_hashes_in_insertion_order() {
        let registry = SymbolDimensionRegistry::new();
        for value in ["first", "second", "third"] {
            registry
                .register(
                    9,
                    Key {
                        identity: value.len(),
                        value,
                    },
                    value,
                    |_, _| Ok::<_, ()>(false),
                )
                .unwrap();
        }
        let mut visited = Vec::new();
        let query = Key {
            identity: 99,
            value: "second",
        };
        let found = registry.get(9, &query, |stored, query| {
            visited.push(stored.value);
            Ok::<_, ()>(stored.value == query.value)
        });

        assert_eq!(found, Ok(Some("second")));
        assert_eq!(visited, ["first", "second"]);
    }

    #[test]
    fn registration_hash_is_captured_and_collisions_skip_other_hashes() {
        let registry = SymbolDimensionRegistry::new();
        let first = Key {
            identity: 1,
            value: "first",
        };
        let middle = Key {
            identity: 2,
            value: "middle",
        };
        let last = Key {
            identity: 3,
            value: "last",
        };
        registry
            .register(5, first.clone(), "first", equivalent)
            .unwrap();
        registry.register(9, middle, "middle", equivalent).unwrap();
        registry
            .register(5, last.clone(), "last", equivalent)
            .unwrap();

        let replacement = Key {
            identity: 4,
            value: "last",
        };
        let previous = registry
            .register(5, replacement, "replacement", equivalent)
            .unwrap();

        assert_eq!(previous, Some("last"));
        assert_eq!(
            registry.symbols(),
            [
                first,
                Key {
                    identity: 2,
                    value: "middle",
                },
                last
            ]
        );
        let query = Key {
            identity: 99,
            value: "last",
        };
        assert_eq!(registry.get(5, &query, equivalent), Ok(Some("replacement")));
    }

    #[test]
    fn failed_equivalence_keeps_registry_unchanged() {
        let registry = SymbolDimensionRegistry::new();
        registry
            .register(
                3,
                Key {
                    identity: 1,
                    value: "x",
                },
                "meters",
                equivalent,
            )
            .unwrap();
        let result = registry.register(
            3,
            Key {
                identity: 2,
                value: "x",
            },
            "seconds",
            |_, _| Err("comparison failed"),
        );

        assert_eq!(result, Err("comparison failed"));
        let query = Key {
            identity: 99,
            value: "x",
        };
        assert_eq!(registry.get(3, &query, equivalent), Ok(Some("meters")));
    }

    #[test]
    fn reentrant_comparison_can_register_without_deadlock() {
        let registry = SymbolDimensionRegistry::new();
        registry
            .register(
                5,
                Key {
                    identity: 1,
                    value: "first",
                },
                "first",
                equivalent,
            )
            .unwrap();

        let query = Key {
            identity: 99,
            value: "second",
        };
        let found = registry.get(5, &query, |stored, query| {
            if stored.value == "first" {
                registry
                    .register(
                        5,
                        Key {
                            identity: 2,
                            value: "second",
                        },
                        "second",
                        equivalent,
                    )
                    .unwrap();
            }
            Ok::<_, ()>(stored.value == query.value)
        });

        assert_eq!(found, Ok(Some("second")));
        assert_eq!(
            registry
                .symbols()
                .into_iter()
                .map(|symbol| symbol.value)
                .collect::<Vec<_>>(),
            ["first", "second"]
        );
    }

    #[test]
    fn symbols_and_len_do_not_run_protocols() {
        let registry = SymbolDimensionRegistry::new();
        registry
            .register(
                1,
                Key {
                    identity: 1,
                    value: "z",
                },
                "z",
                equivalent,
            )
            .unwrap();
        registry
            .register(
                2,
                Key {
                    identity: 2,
                    value: "a",
                },
                "a",
                equivalent,
            )
            .unwrap();

        assert_eq!(registry.len(), 2);
        assert_eq!(
            registry
                .symbols()
                .into_iter()
                .map(|symbol| symbol.value)
                .collect::<Vec<_>>(),
            ["z", "a"]
        );
    }
}
