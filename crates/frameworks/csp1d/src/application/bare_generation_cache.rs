//! Python 兼容的 CSP1D 生成缓存与索引 / Python-compatible CSP1D generation caches and indexes
//!
//! 本模块承接旧 Python 生成服务的不可变值语义，负责顺序、覆盖、比较和累计计算。
//! This module preserves the immutable-value semantics of the former Python
//! generation services, including ordering, replacement, comparison and
//! accumulation.

use std::cmp::Ordering;

use num_bigint::BigInt;
use num_rational::BigRational;
use num_traits::{ToPrimitive, Zero};

/// 材料宽度范围键 / Material width range key
#[derive(Debug, Clone, PartialEq)]
pub struct BareGenerationMaterialWidthRangeKey {
    /// 范围最小宽度 / Range minimum width
    pub min_width: f64,
    /// 范围最大宽度 / Range maximum width
    pub max_width: f64,
    /// 数值比较精度 / Numerical comparison precision
    pub precision: f64,
}

impl Default for BareGenerationMaterialWidthRangeKey {
    fn default() -> Self {
        Self {
            min_width: 0.0,
            max_width: 0.0,
            precision: 1e-8,
        }
    }
}

impl BareGenerationMaterialWidthRangeKey {
    /// 判断宽度是否位于容差范围内 / Whether a width lies inside the tolerance range
    pub fn contains(&self, width: f64) -> bool {
        self.min_width - self.precision <= width && width <= self.max_width + self.precision
    }

    /// 计算范围跨度 / Calculate the range span
    pub fn range_span(&self) -> f64 {
        self.max_width - self.min_width
    }

    /// 判断范围是否有效 / Whether the range is valid
    pub fn is_valid(&self) -> bool {
        self.min_width >= 0.0 && self.min_width <= self.max_width
    }

    /// 判断两个范围是否重叠 / Whether two ranges overlap
    pub fn overlaps(&self, other: &Self) -> bool {
        self.min_width <= other.max_width + self.precision
            && other.min_width <= self.max_width + self.precision
    }

    /// 从单一宽度和容差构建范围 / Build a range from one width and tolerance
    pub fn from_width(width: f64, tolerance: f64) -> Self {
        let shifted_min = width - tolerance;
        Self {
            // Python 的 max(0.0, NaN) 返回首个参数。 / Python max(0.0, NaN) returns its first argument.
            min_width: if shifted_min > 0.0 { shifted_min } else { 0.0 },
            max_width: width + tolerance,
            precision: 1e-8,
        }
    }
}

/// 宽度索引条目 / Width-index entry
#[derive(Debug, Clone, PartialEq)]
pub struct BareGenerationWidthEntry {
    /// 条目宽度 / Entry width
    pub width: f64,
    /// 同宽键，保持插入顺序 / Keys at the width, preserving insertion order
    pub keys: Vec<String>,
}

/// 宽度索引 / Width index
#[derive(Debug, Clone, PartialEq)]
pub struct BareGenerationWidthIndex {
    /// 有序宽度条目 / Ordered width entries
    pub entries: Vec<BareGenerationWidthEntry>,
    /// 数值比较精度 / Numerical comparison precision
    pub precision: f64,
}

impl Default for BareGenerationWidthIndex {
    fn default() -> Self {
        Self {
            entries: Vec::new(),
            precision: 1e-8,
        }
    }
}

impl BareGenerationWidthIndex {
    /// 查询首个同宽条目的键 / Query keys from the first width-matching entry
    pub fn get_keys_at(&self, width: f64) -> Vec<String> {
        self.entries
            .iter()
            .find(|entry| (entry.width - width).abs() <= self.precision)
            .map(|entry| entry.keys.clone())
            .unwrap_or_default()
    }

    /// 按输入条目顺序展开范围内的键 / Flatten keys in range in input entry order
    pub fn get_keys_in_range(&self, min_width: f64, max_width: f64) -> Vec<String> {
        self.entries
            .iter()
            .filter(|entry| {
                min_width - self.precision <= entry.width
                    && entry.width <= max_width + self.precision
            })
            .flat_map(|entry| entry.keys.iter().cloned())
            .collect()
    }

    /// 添加键；同宽重复键返回 `None` / Add a key; return `None` for a same-width duplicate
    pub fn add(&self, width: f64, key: &str) -> Option<Self> {
        let mut updated = self.clone();
        if let Some(index) = updated
            .entries
            .iter()
            .position(|entry| (entry.width - width).abs() <= self.precision)
        {
            if updated.entries[index].keys.iter().any(|item| item == key) {
                return None;
            }
            updated.entries[index].keys.push(key.to_owned());
            return Some(updated);
        }
        updated.entries.push(BareGenerationWidthEntry {
            width,
            keys: vec![key.to_owned()],
        });
        Some(updated)
    }

    /// 判断任一宽度是否包含键 / Whether any width contains the key
    pub fn contains_key(&self, key: &str) -> bool {
        self.entries
            .iter()
            .any(|entry| entry.keys.iter().any(|item| item == key))
    }

    /// 键总数 / Total key count
    pub fn total_keys(&self) -> usize {
        self.entries.iter().map(|entry| entry.keys.len()).sum()
    }

    /// 不同宽度条目数 / Number of distinct width entries
    pub fn width_count(&self) -> usize {
        self.entries.len()
    }

    /// 保持输入顺序返回宽度 / Return widths in stored input order
    pub fn sorted_widths(&self) -> Vec<f64> {
        self.entries.iter().map(|entry| entry.width).collect()
    }
}

/// 产品生成数量缓存 / Product generation-quantity cache
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BareGenerationQuantityCache {
    /// 产品数量对，保持插入顺序 / Product-quantity pairs, preserving insertion order
    pub quantities: Vec<(String, BigInt)>,
}

impl BareGenerationQuantityCache {
    /// 查询产品数量，不存在时返回零 / Query a quantity, returning zero when absent
    pub fn get(&self, product_key: &str) -> BigInt {
        self.quantities
            .iter()
            .find(|(key, _)| key == product_key)
            .map(|(_, quantity)| quantity.clone())
            .unwrap_or_else(BigInt::zero)
    }

    /// 覆盖产品数量并将条目移至末尾 / Replace a quantity and move its pair to the end
    pub fn put(&self, product_key: &str, quantity: BigInt) -> Self {
        let mut quantities: Vec<_> = self
            .quantities
            .iter()
            .filter(|(key, _)| key != product_key)
            .cloned()
            .collect();
        quantities.push((product_key.to_owned(), quantity));
        Self { quantities }
    }

    /// 累加产品数量 / Accumulate a product quantity
    pub fn add(&self, product_key: &str, delta: &BigInt) -> Self {
        self.put(product_key, self.get(product_key) + delta)
    }

    /// 判断是否包含产品 / Whether the cache contains a product
    pub fn contains(&self, product_key: &str) -> bool {
        self.quantities.iter().any(|(key, _)| key == product_key)
    }

    /// 所有产品数量之和 / Sum of all product quantities
    pub fn total_quantity(&self) -> BigInt {
        self.quantities
            .iter()
            .map(|(_, quantity)| quantity)
            .fold(BigInt::zero(), |total, quantity| total + quantity)
    }

    /// 产品键，保持插入顺序 / Product keys in insertion order
    pub fn product_keys(&self) -> Vec<String> {
        self.quantities.iter().map(|(key, _)| key.clone()).collect()
    }

    /// 缓存是否为空 / Whether the cache is empty
    pub fn is_empty(&self) -> bool {
        self.quantities.is_empty()
    }
}

/// 材料宽度与索引缓存 / Material width and index cache
#[derive(Debug, Clone, Default, PartialEq)]
pub struct BareGenerationMaterialWidthIndexCache {
    /// 材料宽度对 / Material-width pairs
    pub width_map: Vec<(String, f64)>,
    /// 材料索引对 / Material-index pairs
    pub index_map: Vec<(String, BigInt)>,
}

impl BareGenerationMaterialWidthIndexCache {
    /// 查询材料宽度 / Query a material width
    pub fn get_width(&self, material: &str) -> Option<f64> {
        self.width_map
            .iter()
            .find(|(name, _)| name == material)
            .map(|(_, width)| *width)
    }

    /// 查询材料索引 / Query a material index
    pub fn get_index(&self, material: &str) -> Option<BigInt> {
        self.index_map
            .iter()
            .find(|(name, _)| name == material)
            .map(|(_, index)| index.clone())
    }

    /// 覆盖材料宽度和索引 / Replace material width and index
    pub fn put(&self, material: &str, width: f64, index: BigInt) -> Self {
        let mut width_map: Vec<_> = self
            .width_map
            .iter()
            .filter(|(name, _)| name != material)
            .cloned()
            .collect();
        width_map.push((material.to_owned(), width));
        let mut index_map: Vec<_> = self
            .index_map
            .iter()
            .filter(|(name, _)| name != material)
            .cloned()
            .collect();
        index_map.push((material.to_owned(), index));
        Self {
            width_map,
            index_map,
        }
    }

    /// 判断缓存是否包含材料 / Whether the cache contains the material
    pub fn contains(&self, material: &str) -> bool {
        self.width_map.iter().any(|(name, _)| name == material)
    }

    /// 条目数量 / Number of entries
    pub fn size(&self) -> usize {
        self.width_map.len()
    }

    /// 按宽度稳定升序返回材料 / Return materials stably sorted by width
    pub fn sorted_by_width(&self) -> Vec<(String, f64)> {
        let mut entries = self.width_map.clone();
        entries.sort_by(|left, right| left.1.partial_cmp(&right.1).unwrap_or(Ordering::Equal));
        entries
    }
}

/// 切割方案贡献 / Cutting-plan contribution
#[derive(Debug, Clone, PartialEq)]
pub struct BareGenerationContribution {
    /// 按产品键排序的贡献 / Contributions sorted by product key
    pub product_contributions: Vec<(String, BigInt)>,
    /// 总切割数 / Total cut count
    pub total_cuts: BigInt,
    /// 余料长度 / Waste length
    pub waste_length: f64,
}

impl BareGenerationContribution {
    /// 从产品贡献创建值对象 / Build a value object from product contributions
    pub fn create(mut contributions: Vec<(String, BigInt)>, waste_length: f64) -> Self {
        contributions.sort_by(|left, right| left.0.cmp(&right.0));
        let total_cuts = contributions
            .iter()
            .map(|(_, quantity)| quantity)
            .fold(BigInt::zero(), |total, quantity| total + quantity);
        Self {
            product_contributions: contributions,
            total_cuts,
            waste_length,
        }
    }

    /// 查询指定产品的贡献 / Query the contribution for one product
    pub fn contribution_of(&self, product_key: &str) -> BigInt {
        self.product_contributions
            .iter()
            .find(|(key, _)| key == product_key)
            .map(|(_, quantity)| quantity.clone())
            .unwrap_or_else(BigInt::zero)
    }

    /// 是否存在超过固定精度的余料 / Whether waste exceeds the fixed precision
    pub fn has_waste(&self) -> bool {
        self.waste_length > 1e-8
    }

    /// 贡献是否为空 / Whether the contribution is empty
    pub fn is_empty(&self) -> bool {
        self.total_cuts == BigInt::zero()
    }
}

/// 切片模板的产品数量快照 / Slice-template product-quantity snapshot
pub type BareGenerationTemplate = Vec<(String, BigInt)>;

/// 材料切片模板缓存条目 / Material slice-template cache entry
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BareGenerationMaterialSliceTemplateEntry {
    /// 材料身份 / Material identity
    pub material: String,
    /// 有序切片模板 / Ordered slice templates
    pub templates: Vec<BareGenerationTemplate>,
}

/// 材料切片模板缓存 / Material slice-template cache
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BareGenerationMaterialSliceTemplateCache {
    /// 有序缓存条目 / Ordered cache entries
    pub entries: Vec<BareGenerationMaterialSliceTemplateEntry>,
}

impl BareGenerationMaterialSliceTemplateCache {
    /// 查询首个匹配材料的索引 / Query the first matching material index
    pub fn get_index(&self, material: &str) -> Option<usize> {
        self.entries
            .iter()
            .position(|entry| entry.material == material)
    }

    /// 查询首个匹配材料的模板 / Query templates for the first matching material
    pub fn get(&self, material: &str) -> Option<&[BareGenerationTemplate]> {
        self.get_index(material)
            .map(|index| self.entries[index].templates.as_slice())
    }

    /// 返回覆盖操作保留的旧位置及新条目哨兵 / Return retained positions and the new-entry sentinel
    pub fn put_order(&self, material: &str) -> Vec<Option<usize>> {
        let mut order = self
            .entries
            .iter()
            .enumerate()
            .filter_map(|(index, entry)| (entry.material != material).then_some(Some(index)))
            .collect::<Vec<_>>();
        order.push(None);
        order
    }

    /// 覆盖材料并将该条目移至末尾 / Replace a material and move its entry to the end
    pub fn put(&self, material: &str, templates: Vec<BareGenerationTemplate>) -> Self {
        let mut entries = self
            .entries
            .iter()
            .filter(|entry| entry.material != material)
            .cloned()
            .collect::<Vec<_>>();
        entries.push(BareGenerationMaterialSliceTemplateEntry {
            material: material.to_owned(),
            templates,
        });
        Self { entries }
    }

    /// 判断缓存是否包含材料 / Whether the cache contains a material
    pub fn contains(&self, material: &str) -> bool {
        self.get_index(material).is_some()
    }

    /// 条目数量 / Number of entries
    pub fn size(&self) -> usize {
        self.entries.len()
    }

    /// 缓存是否为空 / Whether the cache is empty
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// 返回全部模板的条目位置 / Return entry positions for all templates
    pub fn template_entry_indices(&self) -> Vec<usize> {
        (0..self.entries.len()).collect()
    }
}

/// 规范键切片模板缓存条目 / Canonical-key slice-template cache entry
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BareGenerationCanonicalTemplateEntry {
    /// 规范产品数量模式 / Canonical product-quantity pattern
    pub pattern: BareGenerationTemplate,
    /// 切片模板 / Slice template
    pub template: BareGenerationTemplate,
}

/// 规范键切片模板缓存 / Canonical-key slice-template cache
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BareGenerationSliceTemplateCache {
    /// 有序模板条目 / Ordered template entries
    pub entries: Vec<BareGenerationCanonicalTemplateEntry>,
}

impl BareGenerationSliceTemplateCache {
    /// 查询首个结构相等规范键的索引 / Query the first structurally equal canonical-key index
    pub fn get_index(&self, pattern: &BareGenerationTemplate) -> Option<usize> {
        self.entries
            .iter()
            .position(|entry| &entry.pattern == pattern)
    }

    /// 查询首个结构相等规范键的模板 / Query the template for the first structurally equal key
    pub fn get(&self, pattern: &BareGenerationTemplate) -> Option<&BareGenerationTemplate> {
        self.get_index(pattern)
            .map(|index| &self.entries[index].template)
    }

    /// 返回追加操作的旧位置及新条目哨兵 / Return old positions and the append sentinel
    pub fn put_order(&self) -> Vec<Option<usize>> {
        (0..self.entries.len())
            .map(Some)
            .chain(std::iter::once(None))
            .collect()
    }

    /// 无条件追加模板 / Append a template without replacing equal keys
    pub fn put(&self, pattern: BareGenerationTemplate, template: BareGenerationTemplate) -> Self {
        let mut entries = self.entries.clone();
        entries.push(BareGenerationCanonicalTemplateEntry { pattern, template });
        Self { entries }
    }

    /// 判断是否包含结构相等规范键 / Whether a structurally equal canonical key exists
    pub fn contains(&self, pattern: &BareGenerationTemplate) -> bool {
        self.get_index(pattern).is_some()
    }

    /// 返回全部模板位置 / Return all template positions
    pub fn template_indices(&self) -> Vec<usize> {
        (0..self.entries.len()).collect()
    }

    /// 模板数量 / Number of templates
    pub fn size(&self) -> usize {
        self.entries.len()
    }

    /// 缓存是否为空 / Whether the cache is empty
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

/// 跨材料模板复用管理器 / Cross-material template-reuse manager
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BareGenerationTemplateReuse {
    /// 源材料到目标材料的有序映射 / Ordered source-to-target material map
    pub reuse_map: Vec<(String, Vec<String>)>,
    /// 已注册材料模板 / Registered material templates
    pub registered_templates: Vec<(String, BareGenerationTemplate)>,
}

impl BareGenerationTemplateReuse {
    /// 返回重复注册追加操作的旧位置及新条目哨兵 / Return old positions and the registration sentinel
    pub fn register_order(&self) -> Vec<Option<usize>> {
        (0..self.registered_templates.len())
            .map(Some)
            .chain(std::iter::once(None))
            .collect()
    }

    /// 无条件追加注册模板 / Append a registered template without deduplication
    pub fn register(&self, material: &str, template: BareGenerationTemplate) -> Self {
        let mut registered_templates = self.registered_templates.clone();
        registered_templates.push((material.to_owned(), template));
        Self {
            reuse_map: self.reuse_map.clone(),
            registered_templates,
        }
    }

    /// 添加去重复用链接并将源材料移至末尾 / Add a deduplicated link and move its source to the end
    pub fn add_reuse_link(&self, source_material: &str, target_material: &str) -> Self {
        let mut targets = self
            .reuse_map
            .iter()
            .find(|(source, _)| source == source_material)
            .map(|(_, targets)| targets.clone())
            .unwrap_or_default();
        if !targets.iter().any(|target| target == target_material) {
            targets.push(target_material.to_owned());
        }
        let mut reuse_map = self
            .reuse_map
            .iter()
            .filter(|(source, _)| source != source_material)
            .cloned()
            .collect::<Vec<_>>();
        reuse_map.push((source_material.to_owned(), targets));
        Self {
            reuse_map,
            registered_templates: self.registered_templates.clone(),
        }
    }

    /// 查询首个源材料的目标列表 / Query targets from the first matching source
    pub fn get_targets(&self, source_material: &str) -> Vec<String> {
        self.reuse_map
            .iter()
            .find(|(source, _)| source == source_material)
            .map(|(_, targets)| targets.clone())
            .unwrap_or_default()
    }

    /// 返回指定材料已注册模板的位置 / Return positions of templates registered for a material
    pub fn template_indices_for(&self, material: &str) -> Vec<usize> {
        self.registered_templates
            .iter()
            .enumerate()
            .filter_map(|(index, (source, _))| (source == material).then_some(index))
            .collect()
    }

    /// 判断源材料能否复用到目标材料 / Whether a source can reuse a target
    pub fn can_reuse(&self, source_material: &str, target_material: &str) -> bool {
        self.get_targets(source_material)
            .iter()
            .any(|target| target == target_material)
    }

    /// 已注册模板总数 / Total registered templates
    pub fn total_registered(&self) -> usize {
        self.registered_templates.len()
    }

    /// 复用链接总数 / Total reuse links
    pub fn reuse_link_count(&self) -> usize {
        self.reuse_map
            .iter()
            .map(|(_, targets)| targets.len())
            .sum()
    }
}

/// 并发材料切片模板缓存 / Concurrent material slice-template cache
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BareConcurrentGenerationMaterialSliceTemplateCache {
    /// 底层材料缓存 / Underlying material cache
    pub cache: BareGenerationMaterialSliceTemplateCache,
    /// 命中次数 / Hit count
    pub hit_count: BigInt,
    /// 未命中次数 / Miss count
    pub miss_count: BigInt,
}

impl BareConcurrentGenerationMaterialSliceTemplateCache {
    /// 记录一次命中 / Record one hit
    pub fn record_hit(&self) -> Self {
        let mut updated = self.clone();
        updated.hit_count += 1;
        updated
    }

    /// 记录一次未命中 / Record one miss
    pub fn record_miss(&self) -> Self {
        let mut updated = self.clone();
        updated.miss_count += 1;
        updated
    }

    /// 命中与未命中总数 / Total hit and miss count
    pub fn total_lookups(&self) -> BigInt {
        &self.hit_count + &self.miss_count
    }

    /// Python 兼容的整数真除法命中率 / Python-compatible integer-true-division hit rate
    pub fn hit_rate(&self) -> f64 {
        let total = self.total_lookups();
        if total <= BigInt::zero() {
            return 0.0;
        }
        BigRational::new(self.hit_count.clone(), total)
            .to_f64()
            .unwrap_or(0.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn material_width_range_preserves_inclusive_and_nan_semantics() {
        let key = BareGenerationMaterialWidthRangeKey {
            min_width: 10.0,
            max_width: 50.0,
            precision: 0.5,
        };
        assert!(key.contains(9.5));
        assert!(key.contains(50.5));
        assert!(!key.contains(9.49));
        assert!(!key.contains(f64::NAN));
        assert_eq!(key.range_span(), 40.0);
        assert!(key.is_valid());

        let adjacent = BareGenerationMaterialWidthRangeKey {
            min_width: 50.5,
            max_width: 90.0,
            precision: 1.0,
        };
        assert!(key.overlaps(&adjacent));

        let clamped = BareGenerationMaterialWidthRangeKey::from_width(3.0, 5.0);
        assert_eq!(clamped.min_width, 0.0);
        assert_eq!(clamped.max_width, 8.0);
        let nan = BareGenerationMaterialWidthRangeKey::from_width(f64::NAN, 0.0);
        assert_eq!(nan.min_width, 0.0);
        assert!(nan.max_width.is_nan());
    }

    #[test]
    fn width_index_preserves_equivalent_width_order_and_duplicate_identity() {
        let index = BareGenerationWidthIndex {
            entries: vec![
                BareGenerationWidthEntry {
                    width: 100.0,
                    keys: vec!["first".into()],
                },
                BareGenerationWidthEntry {
                    width: 100.0 + 1e-9,
                    keys: vec!["second".into()],
                },
            ],
            precision: 1e-8,
        };
        assert_eq!(index.get_keys_at(100.0), vec!["first"]);
        assert!(index.add(100.0, "first").is_none());

        let updated = index.add(100.0, "third").expect("new key");
        assert_eq!(updated.entries[0].keys, vec!["first", "third"]);
        assert_eq!(updated.entries[1].keys, vec!["second"]);
        assert_eq!(
            index.get_keys_in_range(99.0, 101.0),
            vec!["first", "second"]
        );
        assert_eq!(index.sorted_widths(), vec![100.0, 100.0 + 1e-9]);
    }

    #[test]
    fn quantity_cache_replaces_to_the_end_with_arbitrary_precision() {
        let wide = BigInt::from(1) << 1_000usize;
        let cache = BareGenerationQuantityCache {
            quantities: vec![("A".into(), wide.clone()), ("B".into(), BigInt::from(2))],
        };
        let updated = cache.add("A", &wide);
        assert_eq!(updated.product_keys(), vec!["B", "A"]);
        assert_eq!(updated.get("A"), &wide * 2);
        assert_eq!(updated.total_quantity(), (&wide * 2) + 2);
        assert_eq!(cache.get("missing"), BigInt::zero());
        assert!(!updated.is_empty());
        assert!(BareGenerationQuantityCache::default().is_empty());
    }

    #[test]
    fn material_width_index_replaces_each_map_and_sorts_stably() {
        let cache = BareGenerationMaterialWidthIndexCache {
            width_map: vec![
                ("same-a".into(), 1.0),
                ("same-b".into(), 1.0),
                ("wide".into(), 2.0),
            ],
            index_map: vec![
                ("same-a".into(), 1.into()),
                ("same-b".into(), 2.into()),
                ("wide".into(), 3.into()),
            ],
        };
        let updated = cache.put("same-a", 0.5, 9.into());
        assert_eq!(
            updated.width_map,
            vec![
                ("same-b".into(), 1.0),
                ("wide".into(), 2.0),
                ("same-a".into(), 0.5),
            ]
        );
        assert_eq!(updated.get_index("same-a"), Some(9.into()));
        assert_eq!(
            updated.sorted_by_width(),
            vec![
                ("same-a".into(), 0.5),
                ("same-b".into(), 1.0),
                ("wide".into(), 2.0),
            ]
        );
    }

    #[test]
    fn contribution_sorts_keys_and_uses_arbitrary_precision_totals() {
        let wide = BigInt::from(1) << 200usize;
        let contribution = BareGenerationContribution::create(
            vec![
                ("中".into(), BigInt::from(2)),
                ("A".into(), wide.clone()),
                ("é".into(), BigInt::from(1)),
            ],
            1e-8,
        );
        assert_eq!(
            contribution.product_contributions,
            vec![
                ("A".into(), wide.clone()),
                ("é".into(), 1.into()),
                ("中".into(), 2.into()),
            ]
        );
        assert_eq!(contribution.total_cuts, &wide + 3);
        assert!(!contribution.has_waste());
        assert!(!contribution.is_empty());
    }

    #[test]
    fn material_template_cache_replaces_to_end_and_keeps_first_lookup() {
        let cache = BareGenerationMaterialSliceTemplateCache {
            entries: vec![
                BareGenerationMaterialSliceTemplateEntry {
                    material: "A".into(),
                    templates: vec![vec![("P".into(), 1.into())]],
                },
                BareGenerationMaterialSliceTemplateEntry {
                    material: "B".into(),
                    templates: vec![],
                },
                BareGenerationMaterialSliceTemplateEntry {
                    material: "A".into(),
                    templates: vec![],
                },
            ],
        };

        assert_eq!(cache.get_index("A"), Some(0));
        assert_eq!(cache.put_order("A"), vec![Some(1), None]);
        let updated = cache.put("A", vec![vec![("Q".into(), 2.into())]]);
        assert_eq!(updated.size(), 2);
        assert_eq!(updated.entries[1].material, "A");
        assert_eq!(
            updated.get("A"),
            Some(vec![vec![("Q".into(), 2.into())]].as_slice())
        );
        assert!(!cache.is_empty());
        assert!(BareGenerationMaterialSliceTemplateCache::default().is_empty());
    }

    #[test]
    fn slice_template_cache_appends_equal_keys_and_matches_first_structurally() {
        let pattern = vec![("A".into(), 1.into()), ("B".into(), 2.into())];
        let cache = BareGenerationSliceTemplateCache::default()
            .put(pattern.clone(), vec![("first".into(), 1.into())]);
        let equivalent = pattern.clone();
        assert_eq!(cache.get_index(&equivalent), Some(0));
        assert_eq!(
            cache.get(&equivalent),
            Some(&vec![("first".into(), 1.into())])
        );

        let updated = cache.put(equivalent, vec![("second".into(), 2.into())]);
        assert_eq!(updated.size(), 2);
        assert_eq!(
            updated.get(&pattern),
            Some(&vec![("first".into(), 1.into())])
        );
        assert_eq!(updated.put_order(), vec![Some(0), Some(1), None]);
        assert_eq!(updated.template_indices(), vec![0, 1]);
    }

    #[test]
    fn template_reuse_deduplicates_targets_and_moves_source_to_end() {
        let reuse = BareGenerationTemplateReuse::default()
            .register("A", vec![("P".into(), 1.into())])
            .register("A", vec![("P".into(), 1.into())])
            .add_reuse_link("A", "B")
            .add_reuse_link("C", "D")
            .add_reuse_link("A", "B")
            .add_reuse_link("A", "C");

        assert_eq!(reuse.total_registered(), 2);
        assert_eq!(reuse.register_order(), vec![Some(0), Some(1), None]);
        assert_eq!(reuse.template_indices_for("A"), vec![0, 1]);
        assert_eq!(reuse.get_targets("A"), vec!["B", "C"]);
        assert_eq!(reuse.reuse_map[0].0, "C");
        assert_eq!(reuse.reuse_map[1].0, "A");
        assert!(reuse.can_reuse("A", "C"));
        assert!(!reuse.can_reuse("B", "A"));
        assert_eq!(reuse.reuse_link_count(), 3);
    }

    #[test]
    fn concurrent_template_cache_preserves_python_big_integer_hit_rates() {
        let wide = BigInt::from(1) << 2_000usize;
        let cache = BareConcurrentGenerationMaterialSliceTemplateCache {
            cache: BareGenerationMaterialSliceTemplateCache::default(),
            hit_count: wide.clone(),
            miss_count: wide.clone(),
        };
        assert_eq!(cache.total_lookups(), &wide * 2);
        assert_eq!(cache.hit_rate(), 0.5);
        assert_eq!(
            BareConcurrentGenerationMaterialSliceTemplateCache {
                hit_count: 3.into(),
                miss_count: 1.into(),
                ..Default::default()
            }
            .hit_rate(),
            0.75
        );
        assert_eq!(
            BareConcurrentGenerationMaterialSliceTemplateCache {
                hit_count: 10.into(),
                miss_count: (-10).into(),
                ..Default::default()
            }
            .hit_rate(),
            0.0
        );
        assert_eq!(cache.record_hit().hit_count, &wide + 1);
        assert_eq!(cache.record_miss().miss_count, &wide + 1);
    }
}
