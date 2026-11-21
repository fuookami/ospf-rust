//! CSP1D 裸值渲染映射 / Bare-value CSP1D rendering maps.

/// 材料渲染快照 / Material rendering snapshot.
///
/// 数值域保持泛型，绑定层可原样传递任意精度或自定义值。
/// The numeric domain stays generic so bindings can preserve arbitrary-precision or custom values.
#[derive(Debug, Clone, PartialEq)]
pub struct BareRenderMaterial<Name, Value> {
    pub name: Name,
    pub width: Value,
    pub length: Value,
    pub cost: Value,
}

/// 产品渲染快照 / Product rendering snapshot.
///
/// `Demand` 保留原值域，避免任意精度 Python 数值在绑定层被窄化。
/// `Demand` keeps its original value domain so arbitrary-precision Python values are not narrowed at the binding boundary.
#[derive(Debug, Clone, PartialEq)]
pub struct BareRenderProduct<Name, Value> {
    pub name: Name,
    pub width: Value,
    pub length: Value,
    pub demand: Value,
}

/// 切割方案产品槽 / Cutting-plan product slot.
///
/// `Quantity` 保留原值域，并与 Python 产品对象平行传递。
/// `Quantity` keeps its original value domain and travels beside the Python product identity.
#[derive(Debug, Clone, PartialEq)]
pub struct BareRenderPlanProduct<Name, Value> {
    pub name: Name,
    pub width: Value,
    pub quantity: Value,
}

/// 切割方案渲染快照 / Cutting-plan rendering snapshot.
#[derive(Debug, Clone, PartialEq)]
pub struct BareRenderCuttingPlan<Material, Value> {
    pub material: Material,
    pub products: Vec<BareRenderPlanProduct<Material, Value>>,
    pub waste: Value,
}

/// 映射后的材料 / Mapped material.
#[derive(Debug, Clone, PartialEq)]
pub struct BareRenderMaterialMap<Name, Value, Label> {
    pub name: Name,
    pub label: Label,
    pub width: Value,
    pub length: Value,
    pub cost: Value,
}

/// 映射后的产品 / Mapped product.
#[derive(Debug, Clone, PartialEq)]
pub struct BareRenderProductMap<Name, Value, Label> {
    pub name: Name,
    pub label: Label,
    pub width: Value,
    pub length: Value,
    pub demand: Value,
}

/// 映射后的方案产品 / Mapped plan product.
#[derive(Debug, Clone, PartialEq)]
pub struct BareRenderPlanProductMap<Name, Value, Label> {
    pub name: Name,
    pub label: Label,
    pub width: Value,
    pub quantity: Value,
}

/// 映射后的切割方案 / Mapped cutting plan.
#[derive(Debug, Clone, PartialEq)]
pub struct BareRenderCuttingPlanMap<Material, Value, Label> {
    pub material: Material,
    pub material_label: Label,
    pub products: Vec<BareRenderPlanProductMap<Material, Value, Label>>,
    pub waste: Value,
}

/// 按首次匹配返回显示标签 / Return the first matching display label.
pub fn bare_render_label<'a>(labels: &'a [(String, String)], name: &'a str) -> &'a str {
    labels
        .iter()
        .find(|(candidate, _)| candidate == name)
        .map_or(name, |(_, label)| label)
}

/// 返回首个匹配标签的位置 / Return the position of the first matching label.
pub fn bare_render_label_position<E>(
    candidate_count: usize,
    mut matches: impl FnMut(usize) -> Result<bool, E>,
) -> Result<Option<usize>, E> {
    for position in 0..candidate_count {
        if matches(position)? {
            return Ok(Some(position));
        }
    }
    Ok(None)
}

/// 将材料映射为渲染实体，并转移数值域 / Map a material and move its numeric domain.
pub fn map_bare_render_material<Name, Value, Label>(
    material: BareRenderMaterial<Name, Value>,
    label: Label,
) -> BareRenderMaterialMap<Name, Value, Label> {
    BareRenderMaterialMap {
        name: material.name,
        label,
        width: material.width,
        length: material.length,
        cost: material.cost,
    }
}

/// 将产品映射为渲染实体，并转移数值域 / Map a product and move its numeric domain.
pub fn map_bare_render_product<Name, Value, Label>(
    product: BareRenderProduct<Name, Value>,
    label: Label,
) -> BareRenderProductMap<Name, Value, Label> {
    BareRenderProductMap {
        name: product.name,
        label,
        width: product.width,
        length: product.length,
        demand: product.demand,
    }
}

/// 将切割方案映射为渲染实体，并转移数值域 / Map a cutting plan and move its numeric domain.
pub fn map_bare_render_cutting_plan<Material, Value, Label>(
    plan: BareRenderCuttingPlan<Material, Value>,
    material_label: Label,
    product_labels: Vec<Label>,
) -> Option<BareRenderCuttingPlanMap<Material, Value, Label>> {
    if plan.products.len() != product_labels.len() {
        return None;
    }
    Some(BareRenderCuttingPlanMap {
        material: plan.material,
        material_label,
        products: plan
            .products
            .into_iter()
            .zip(product_labels)
            .map(|(product, label)| BareRenderPlanProductMap {
                name: product.name,
                label,
                width: product.width,
                quantity: product.quantity,
            })
            .collect(),
        waste: plan.waste,
    })
}

#[cfg(test)]
mod tests {
    use super::{
        BareRenderCuttingPlan, BareRenderMaterial, BareRenderPlanProduct, BareRenderProduct,
        bare_render_label, map_bare_render_cutting_plan, map_bare_render_material,
        map_bare_render_product,
    };

    fn labels() -> Vec<(String, String)> {
        vec![
            ("Steel".to_owned(), "First".to_owned()),
            ("Steel".to_owned(), "Second".to_owned()),
        ]
    }

    #[test]
    fn labels_use_the_first_exact_match_and_fall_back_to_the_name() {
        assert_eq!(bare_render_label(&labels(), "Steel"), "First");
        assert_eq!(bare_render_label(&labels(), "steel"), "steel");
    }

    #[test]
    fn material_and_product_keep_their_domain_slots() {
        let material = BareRenderMaterial {
            name: "Steel".to_owned(),
            width: 100.25,
            length: 600.0,
            cost: 50.0,
        };
        assert_eq!(map_bare_render_material(material, "First").label, "First");

        let product = BareRenderProduct::<_, String> {
            name: "P1".to_owned(),
            width: "20".to_owned(),
            length: "30".to_owned(),
            demand: "4".to_owned(),
        };
        let mapped = map_bare_render_product(product, "P1");
        assert_eq!(mapped.name, "P1");
        assert_eq!(mapped.label, "P1");
        assert_eq!(mapped.demand, "4");
    }

    #[test]
    fn plan_preserves_product_order_and_resolves_each_label() {
        let plan = BareRenderCuttingPlan::<String, f64> {
            material: "Steel".to_owned(),
            products: vec![
                BareRenderPlanProduct {
                    name: "P2".to_owned(),
                    width: 20.0,
                    quantity: 3.0,
                },
                BareRenderPlanProduct {
                    name: "P1".to_owned(),
                    width: 30.0,
                    quantity: 2.0,
                },
            ],
            waste: 5.0,
        };
        let mapped = map_bare_render_cutting_plan(
            plan,
            "First".to_owned(),
            vec!["P2".to_owned(), "Panel".to_owned()],
        )
        .expect("one label per product");
        assert_eq!(mapped.material_label, "First");
        assert_eq!(mapped.products[0].name, "P2");
        assert_eq!(mapped.products[0].label, "P2");
        assert_eq!(mapped.products[1].label, "Panel");
        assert_eq!(mapped.products[0].quantity, 3.0);
        assert_eq!(mapped.products[1].quantity, 2.0);
        assert_eq!(mapped.waste, 5.0);
    }

    #[test]
    fn arbitrary_precision_slots_remain_unmodified() {
        let demand = "1234567890123456789012345678901234567890".to_owned();
        let quantity = demand.clone();
        let product = BareRenderProduct::<_, String> {
            name: "P1".to_owned(),
            width: "20".to_owned(),
            length: "30".to_owned(),
            demand,
        };
        assert_eq!(
            map_bare_render_product(product, "P1").demand,
            "1234567890123456789012345678901234567890"
        );

        let plan = BareRenderCuttingPlan::<_, String> {
            material: "Steel".to_owned(),
            products: vec![BareRenderPlanProduct {
                name: "P1".to_owned(),
                width: "20".to_owned(),
                quantity,
            }],
            waste: "5".to_owned(),
        };
        assert_eq!(
            map_bare_render_cutting_plan(plan, "Steel".to_owned(), vec!["P1".to_owned()])
                .expect("one label per product")
                .products[0]
                .quantity,
            "1234567890123456789012345678901234567890"
        );
    }

    #[test]
    fn plan_mapping_rejects_parallel_label_mismatch() {
        let plan = BareRenderCuttingPlan::<_, f64> {
            material: "Steel".to_owned(),
            products: vec![BareRenderPlanProduct {
                name: "P1".to_owned(),
                width: 20.0,
                quantity: 2.0,
            }],
            waste: 5.0,
        };
        assert!(map_bare_render_cutting_plan(plan, "Steel".to_owned(), Vec::new()).is_none());
    }
}
