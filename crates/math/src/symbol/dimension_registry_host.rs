//! 符号维度注册表的宿主编排 / Host orchestration for the symbol-dimension registry.
//!
//! Rust decides initial-mapping traversal and mapping-equality branches. The host
//! supplies only mapping iteration, key protocol, snapshots, and equality.

use crate::symbol::SymbolDimensionRegistry;

/// 注册表相等比较的宿主结果 / Host outcome for registry equality.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SymbolDimensionRegistryEquality<Comparison = bool> {
    /// 另一方不是映射，应返回 Python `NotImplemented` / Other isn't a mapping.
    NotImplemented,
    /// 宿主完成比较后的结果 / Result after the host comparison.
    Equal(Comparison),
}

/// 初始映射登记协议 / Initial-mapping registration protocol.
pub trait SymbolDimensionRegistryInitializationRuntime<Mapping, Symbol, Dimension> {
    /// 宿主错误 / Host error.
    type Error;

    /// 以既有 `mapping.items()` 语义开始遍历 / Begin traversal with `mapping.items()`.
    fn begin_mapping(&mut self, mapping: &Mapping) -> Result<(), Self::Error>;
    /// 读取并解包下一项 / Read and unpack the next item.
    fn next_pair(&mut self) -> Result<Option<(Symbol, Dimension)>, Self::Error>;
    /// 通过宿主 `hash` 协议取得键哈希 / Read a hash through the host protocol.
    fn hash_symbol(&mut self, symbol: &Symbol) -> Result<u64, Self::Error>;
    /// 通过宿主身份和 `==` 协议判断等价键 / Compare keys through host protocols.
    fn symbols_equivalent(&mut self, stored: &Symbol, query: &Symbol) -> Result<bool, Self::Error>;
}

/// 按输入顺序把可选映射登记到 Rust 注册表。
/// Register an optional mapping into the Rust registry in input order.
pub fn initialize_symbol_dimension_registry<Mapping, Symbol, Dimension, Runtime>(
    registry: &SymbolDimensionRegistry<Symbol, Dimension>,
    mapping: Option<&Mapping>,
    runtime: &mut Runtime,
) -> Result<(), Runtime::Error>
where
    Symbol: Clone,
    Runtime: SymbolDimensionRegistryInitializationRuntime<Mapping, Symbol, Dimension>,
{
    let Some(mapping) = mapping else {
        return Ok(());
    };

    runtime.begin_mapping(mapping)?;
    while let Some((symbol, dimension)) = runtime.next_pair()? {
        let hash = runtime.hash_symbol(&symbol)?;
        registry.register(hash, symbol, dimension, |stored, query| {
            runtime.symbols_equivalent(stored, query)
        })?;
    }
    Ok(())
}

/// 注册表映射视图的相等比较协议 / Registry mapping-view equality protocol.
pub trait SymbolDimensionRegistryEqualityRuntime<Registry, Other> {
    /// 宿主错误 / Host error.
    type Error;
    /// 宿主字典快照 / Host dictionary snapshot.
    type Mapping;

    /// 以既有 `isinstance(other, Mapping)` 语义判断输入。
    /// Determine whether the other value is a mapping with the established check.
    fn is_mapping(&mut self, other: &Other) -> Result<bool, Self::Error>;
    /// 把左侧注册表转换为既有字典快照。
    /// Convert the left registry state to the established dictionary snapshot.
    fn registry_mapping(&mut self, registry: &Registry) -> Result<Self::Mapping, Self::Error>;
    /// 把右侧映射转换为既有字典快照。
    /// Convert the right mapping to the established dictionary snapshot.
    fn mapping_snapshot(&mut self, other: &Other) -> Result<Self::Mapping, Self::Error>;
    /// 通过宿主字典相等协议比较两个快照。
    /// Compare snapshots through the host dictionary-equality protocol.
    fn mappings_equal(
        &mut self,
        left: &Self::Mapping,
        right: &Self::Mapping,
    ) -> Result<bool, Self::Error>;
}

/// 保持基线求值顺序比较注册表映射视图。
/// Compare registry mapping views in the baseline evaluation order.
pub fn compare_symbol_dimension_registry_mapping<Registry, Other, Runtime>(
    registry: &Registry,
    other: &Other,
    runtime: &mut Runtime,
) -> Result<SymbolDimensionRegistryEquality, Runtime::Error>
where
    Runtime: SymbolDimensionRegistryEqualityRuntime<Registry, Other>,
{
    if !runtime.is_mapping(other)? {
        return Ok(SymbolDimensionRegistryEquality::NotImplemented);
    }

    let left = runtime.registry_mapping(registry)?;
    let right = runtime.mapping_snapshot(other)?;
    runtime
        .mappings_equal(&left, &right)
        .map(SymbolDimensionRegistryEquality::Equal)
}

/// 公开注册表的相等比较协议 / Public-registry equality protocol.
pub trait SymbolDimensionRegistryPublicEqualityRuntime<Registry, Other> {
    /// 宿主错误 / Host error.
    type Error;
    /// 左侧注册表视图 / Left registry view.
    type RegistryView;
    /// 同类右侧注册表视图 / Right registry view after the class check.
    type OtherRegistryView;
    /// 内层视图比较结果 / Inner-view comparison result.
    type Comparison;

    /// 以既有 `__class__` 身份语义判断类型。
    /// Determine the class with the established `__class__` identity semantics.
    fn has_same_class(&mut self, left: &Registry, other: &Other) -> Result<bool, Self::Error>;
    /// 读取左侧注册视图 / Read the left registry view.
    fn registry_view(&mut self, registry: &Registry) -> Result<Self::RegistryView, Self::Error>;
    /// 读取同类右侧注册视图 / Read the same-class right registry view.
    fn other_registry_view(
        &mut self,
        other: &Other,
    ) -> Result<Self::OtherRegistryView, Self::Error>;
    /// 通过宿主相等协议比较内层视图。
    /// Compare the inner views through the host equality protocol.
    fn registry_views_equal(
        &mut self,
        left: &Self::RegistryView,
        right: &Self::OtherRegistryView,
    ) -> Result<Self::Comparison, Self::Error>;
}

/// 先核对精确类身份，再按基线顺序比较注册表视图。
/// Check exact class identity first, then compare registry views in baseline order.
pub fn compare_symbol_dimension_registries<Registry, Other, Runtime>(
    registry: &Registry,
    other: &Other,
    runtime: &mut Runtime,
) -> Result<SymbolDimensionRegistryEquality<Runtime::Comparison>, Runtime::Error>
where
    Runtime: SymbolDimensionRegistryPublicEqualityRuntime<Registry, Other>,
{
    if !runtime.has_same_class(registry, other)? {
        return Ok(SymbolDimensionRegistryEquality::NotImplemented);
    }

    let left = runtime.registry_view(registry)?;
    let right = runtime.other_registry_view(other)?;
    runtime
        .registry_views_equal(&left, &right)
        .map(SymbolDimensionRegistryEquality::Equal)
}

#[cfg(test)]
mod tests {
    use std::collections::VecDeque;

    use super::{
        SymbolDimensionRegistryEquality, SymbolDimensionRegistryPublicEqualityRuntime,
        compare_symbol_dimension_registries, compare_symbol_dimension_registry_mapping,
        initialize_symbol_dimension_registry,
    };
    use crate::symbol::SymbolDimensionRegistry;

    #[derive(Clone, Debug, PartialEq, Eq)]
    struct Key {
        identity: usize,
        value: &'static str,
    }

    #[derive(Default)]
    struct InitializationRuntime {
        pairs: VecDeque<(Key, &'static str)>,
        events: Vec<&'static str>,
        yielded: usize,
        fail_after: Option<usize>,
    }

    impl super::SymbolDimensionRegistryInitializationRuntime<Vec<Key>, Key, &'static str>
        for InitializationRuntime
    {
        type Error = &'static str;

        fn begin_mapping(&mut self, _: &Vec<Key>) -> Result<(), Self::Error> {
            self.events.push("items");
            Ok(())
        }

        fn next_pair(&mut self) -> Result<Option<(Key, &'static str)>, Self::Error> {
            if self.fail_after == Some(self.yielded) {
                return Err("iteration failed");
            }
            self.events.push("next");
            let pair = self.pairs.pop_front();
            self.yielded += usize::from(pair.is_some());
            Ok(pair)
        }

        fn hash_symbol(&mut self, symbol: &Key) -> Result<u64, Self::Error> {
            self.events.push("hash");
            Ok(symbol.identity as u64)
        }

        fn symbols_equivalent(&mut self, stored: &Key, query: &Key) -> Result<bool, Self::Error> {
            self.events.push("equal");
            Ok(stored.value == query.value)
        }
    }

    #[test]
    fn absent_mapping_skips_every_host_protocol() {
        let registry = SymbolDimensionRegistry::new();
        let mut runtime = InitializationRuntime::default();

        initialize_symbol_dimension_registry::<Vec<Key>, _, _, _>(&registry, None, &mut runtime)
            .unwrap();

        assert!(runtime.events.is_empty());
        assert!(registry.is_empty());
    }

    #[test]
    fn initial_mapping_preserves_item_and_protocol_order() {
        let registry = SymbolDimensionRegistry::new();
        let mut runtime = InitializationRuntime {
            pairs: VecDeque::from([
                (
                    Key {
                        identity: 1,
                        value: "first",
                    },
                    "one",
                ),
                (
                    Key {
                        identity: 2,
                        value: "second",
                    },
                    "two",
                ),
            ]),
            ..InitializationRuntime::default()
        };

        initialize_symbol_dimension_registry::<Vec<Key>, _, _, _>(
            &registry,
            Some(&Vec::new()),
            &mut runtime,
        )
        .unwrap();

        assert_eq!(
            runtime.events,
            ["items", "next", "hash", "next", "hash", "next"]
        );
        assert_eq!(registry.len(), 2);
        assert_eq!(
            registry
                .symbols()
                .into_iter()
                .map(|key| key.value)
                .collect::<Vec<_>>(),
            ["first", "second"]
        );
    }

    #[test]
    fn iteration_failure_stops_after_committed_prefix() {
        let registry = SymbolDimensionRegistry::new();
        let mut runtime = InitializationRuntime {
            pairs: VecDeque::from([(
                Key {
                    identity: 1,
                    value: "first",
                },
                "one",
            )]),
            fail_after: Some(1),
            ..InitializationRuntime::default()
        };
        let mapping = Vec::new();

        let error = initialize_symbol_dimension_registry::<Vec<Key>, _, _, _>(
            &registry,
            Some(&mapping),
            &mut runtime,
        )
        .unwrap_err();

        assert_eq!(error, "iteration failed");
        assert_eq!(registry.len(), 1);
    }

    #[derive(Default)]
    struct EqualityRuntime {
        is_mapping: bool,
        events: Vec<&'static str>,
        equal: bool,
    }

    impl super::SymbolDimensionRegistryEqualityRuntime<Vec<Key>, &'static str> for EqualityRuntime {
        type Error = &'static str;
        type Mapping = Vec<(Key, &'static str)>;

        fn is_mapping(&mut self, _: &&'static str) -> Result<bool, Self::Error> {
            self.events.push("isinstance");
            Ok(self.is_mapping)
        }

        fn registry_mapping(&mut self, registry: &Vec<Key>) -> Result<Self::Mapping, Self::Error> {
            self.events.push("left");
            Ok(registry.iter().cloned().map(|key| (key, "value")).collect())
        }

        fn mapping_snapshot(&mut self, other: &&'static str) -> Result<Self::Mapping, Self::Error> {
            self.events.push("right");
            Ok(vec![(
                Key {
                    identity: other.len(),
                    value: other,
                },
                "value",
            )])
        }

        fn mappings_equal(
            &mut self,
            left: &Self::Mapping,
            right: &Self::Mapping,
        ) -> Result<bool, Self::Error> {
            self.events.push("equal");
            Ok(self.equal && left.len() == right.len())
        }
    }

    #[test]
    fn non_mapping_short_circuits_snapshots_and_equality() {
        let registry = vec![Key {
            identity: 1,
            value: "first",
        }];
        let mut runtime = EqualityRuntime::default();

        let outcome =
            compare_symbol_dimension_registry_mapping::<_, _, _>(&registry, &"other", &mut runtime)
                .unwrap();

        assert_eq!(outcome, SymbolDimensionRegistryEquality::NotImplemented);
        assert_eq!(runtime.events, ["isinstance"]);
    }

    #[test]
    fn mapping_equality_preserves_left_right_then_compare_order() {
        let registry = vec![Key {
            identity: 7,
            value: "first",
        }];
        let mut runtime = EqualityRuntime {
            is_mapping: true,
            equal: true,
            ..EqualityRuntime::default()
        };

        let outcome =
            compare_symbol_dimension_registry_mapping::<_, _, _>(&registry, &"first", &mut runtime)
                .unwrap();

        assert_eq!(outcome, SymbolDimensionRegistryEquality::Equal(true));
        assert_eq!(runtime.events, ["isinstance", "left", "right", "equal"]);
    }

    #[derive(Clone, Debug, PartialEq, Eq)]
    struct PublicRegistry {
        class: &'static str,
        view: &'static str,
    }

    #[derive(Default)]
    struct PublicEqualityRuntime {
        same_class: bool,
        events: Vec<&'static str>,
        comparison: &'static str,
    }

    impl SymbolDimensionRegistryPublicEqualityRuntime<PublicRegistry, PublicRegistry>
        for PublicEqualityRuntime
    {
        type Error = &'static str;
        type RegistryView = &'static str;
        type OtherRegistryView = &'static str;
        type Comparison = &'static str;

        fn has_same_class(
            &mut self,
            left: &PublicRegistry,
            other: &PublicRegistry,
        ) -> Result<bool, Self::Error> {
            self.events.push("other_class");
            self.events.push("left_class");
            Ok(self.same_class && other.class == left.class)
        }

        fn registry_view(
            &mut self,
            registry: &PublicRegistry,
        ) -> Result<Self::RegistryView, Self::Error> {
            self.events.push("left_view");
            Ok(registry.view)
        }

        fn other_registry_view(
            &mut self,
            other: &PublicRegistry,
        ) -> Result<Self::OtherRegistryView, Self::Error> {
            self.events.push("other_view");
            Ok(other.view)
        }

        fn registry_views_equal(
            &mut self,
            _: &Self::RegistryView,
            _: &Self::OtherRegistryView,
        ) -> Result<Self::Comparison, Self::Error> {
            self.events.push("equal");
            Ok(self.comparison)
        }
    }

    #[test]
    fn public_registry_class_mismatch_skips_view_access_and_comparison() {
        let left = PublicRegistry {
            class: "Registry",
            view: "left",
        };
        let other = PublicRegistry {
            class: "Other",
            view: "right",
        };
        let mut runtime = PublicEqualityRuntime::default();

        let outcome = compare_symbol_dimension_registries(&left, &other, &mut runtime).unwrap();

        assert_eq!(outcome, SymbolDimensionRegistryEquality::NotImplemented);
        assert_eq!(runtime.events, ["other_class", "left_class"]);
    }

    #[test]
    fn public_registry_same_class_preserves_view_and_comparison_order() {
        let left = PublicRegistry {
            class: "Registry",
            view: "left",
        };
        let other = PublicRegistry {
            class: "Registry",
            view: "right",
        };
        let mut runtime = PublicEqualityRuntime {
            same_class: true,
            comparison: "bool",
            ..PublicEqualityRuntime::default()
        };

        let outcome = compare_symbol_dimension_registries(&left, &other, &mut runtime).unwrap();

        assert_eq!(outcome, SymbolDimensionRegistryEquality::Equal("bool"));
        assert_eq!(
            runtime.events,
            [
                "other_class",
                "left_class",
                "left_view",
                "other_view",
                "equal",
            ]
        );
    }
}
