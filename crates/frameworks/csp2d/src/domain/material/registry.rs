//! CSP2D 材料注册表兼容合同 / CSP2D material-registry compatibility contract
//!
//! 本模块保存 Python 公共 `Sheet`、`Strip` DTO 的完整值与注册顺序。它不替代
//! 物理量化的 `Material2` 求解模型，而是为现有公开 API 提供单一 Rust 权威状态。
//! This module stores complete Python public `Sheet` and `Strip` DTO values and their
//! registration order. It complements, rather than replaces, the quantified `Material2`
//! solving model, giving the existing public API one authoritative Rust state.

/// 定尺板材兼容记录 / Fixed-sheet compatibility record
#[derive(Debug, Clone, PartialEq)]
pub struct SheetRecord2 {
    /// 板材名称 / Sheet name
    pub name: String,
    /// 宽度 / Width
    pub width: f64,
    /// 高度 / Height
    pub height: f64,
    /// 单价 / Unit cost
    pub cost: f64,
    /// 可选纹理方向 / Optional grain direction
    pub grain_direction: Option<bool>,
}

impl SheetRecord2 {
    /// 板材面积 / Sheet area
    pub fn area(&self) -> f64 {
        self.width * self.height
    }

    /// 宽高比；零高度返回正无穷 / Aspect ratio, positive infinity for zero height
    pub fn aspect_ratio(&self) -> f64 {
        if self.height == 0.0 {
            f64::INFINITY
        } else {
            self.width / self.height
        }
    }

    /// 是否能容纳指定尺寸 / Whether the requested dimensions fit
    pub fn can_fit(&self, width: f64, height: f64) -> bool {
        if width <= 0.0 || height <= 0.0 {
            return false;
        }
        if self.grain_direction == Some(true) {
            return width <= self.width && height <= self.height;
        }
        let fits_normal = width <= self.width && height <= self.height;
        let fits_rotated = width <= self.height && height <= self.width;
        fits_normal || fits_rotated
    }

    /// 旋转板材并翻转已声明的纹理方向 / Rotate and flip a declared grain direction
    pub fn rotate(&self) -> Self {
        Self {
            name: self.name.clone(),
            width: self.height,
            height: self.width,
            cost: self.cost,
            grain_direction: self.grain_direction.map(|direction| !direction),
        }
    }
}

/// 卷材兼容记录 / Roll-material compatibility record
#[derive(Debug, Clone, PartialEq)]
pub struct StripRecord2 {
    /// 卷材名称 / Strip name
    pub name: String,
    /// 宽度 / Width
    pub width: f64,
    /// 长度 / Length
    pub length: f64,
    /// 单价 / Unit cost
    pub cost: f64,
}

impl StripRecord2 {
    /// 卷材面积 / Strip area
    pub fn area(&self) -> f64 {
        self.width * self.length
    }

    /// 是否能容纳指定尺寸 / Whether the requested dimensions fit
    pub fn can_fit(&self, width: f64, length: f64) -> bool {
        if width <= 0.0 || length <= 0.0 {
            return false;
        }
        width <= self.width && length <= self.length
    }
}

/// 材料注册失败 / Material registration failure
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MaterialRegistryError2 {
    /// 板材名称重复 / Duplicate sheet name
    DuplicateSheet(String),
    /// 卷材名称重复 / Duplicate strip name
    DuplicateStrip(String),
}

impl MaterialRegistryError2 {
    /// 稳定错误码 / Stable error code
    pub fn code(&self) -> &'static str {
        match self {
            Self::DuplicateSheet(_) | Self::DuplicateStrip(_) => "ALREADY_EXIST",
        }
    }

    /// 双语错误消息 / Bilingual error message
    pub fn message(&self) -> String {
        match self {
            Self::DuplicateSheet(name) => {
                format!("板材已存在: {name} / Sheet already exists: {name}")
            }
            Self::DuplicateStrip(name) => {
                format!("卷材已存在: {name} / Strip already exists: {name}")
            }
        }
    }
}

/// 材料注册表 / Material registry
#[derive(Debug, Clone, Default, PartialEq)]
pub struct MaterialRegistry2 {
    sheets: Vec<SheetRecord2>,
    strips: Vec<StripRecord2>,
}

impl MaterialRegistry2 {
    /// 创建空注册表 / Create an empty registry
    pub fn new() -> Self {
        Self::default()
    }

    /// 按插入顺序注册板材 / Register a sheet in insertion order
    pub fn register_sheet(&mut self, sheet: SheetRecord2) -> Result<(), MaterialRegistryError2> {
        if self.contains_sheet(&sheet.name) {
            return Err(MaterialRegistryError2::DuplicateSheet(sheet.name));
        }
        self.sheets.push(sheet);
        Ok(())
    }

    /// 按插入顺序注册卷材 / Register a strip in insertion order
    pub fn register_strip(&mut self, strip: StripRecord2) -> Result<(), MaterialRegistryError2> {
        if self.contains_strip(&strip.name) {
            return Err(MaterialRegistryError2::DuplicateStrip(strip.name));
        }
        self.strips.push(strip);
        Ok(())
    }

    /// 按名称查询板材 / Look up a sheet by name
    pub fn get_sheet(&self, name: &str) -> Option<&SheetRecord2> {
        self.sheets.iter().find(|sheet| sheet.name == name)
    }

    /// 按名称查询卷材 / Look up a strip by name
    pub fn get_strip(&self, name: &str) -> Option<&StripRecord2> {
        self.strips.iter().find(|strip| strip.name == name)
    }

    /// 全部板材 / All sheets
    pub fn sheets(&self) -> &[SheetRecord2] {
        &self.sheets
    }

    /// 全部卷材 / All strips
    pub fn strips(&self) -> &[StripRecord2] {
        &self.strips
    }

    /// 插入顺序的板材名称 / Sheet names in insertion order
    pub fn sheet_names(&self) -> Vec<String> {
        self.sheets.iter().map(|sheet| sheet.name.clone()).collect()
    }

    /// 插入顺序的卷材名称 / Strip names in insertion order
    pub fn strip_names(&self) -> Vec<String> {
        self.strips.iter().map(|strip| strip.name.clone()).collect()
    }

    /// 是否包含板材名称 / Whether a sheet name is present
    pub fn contains_sheet(&self, name: &str) -> bool {
        self.sheets.iter().any(|sheet| sheet.name == name)
    }

    /// 是否包含卷材名称 / Whether a strip name is present
    pub fn contains_strip(&self, name: &str) -> bool {
        self.strips.iter().any(|strip| strip.name == name)
    }

    /// 板材数量 / Sheet count
    pub fn sheet_count(&self) -> usize {
        self.sheets.len()
    }

    /// 卷材数量 / Strip count
    pub fn strip_count(&self) -> usize {
        self.strips.len()
    }

    /// 材料总数 / Total material count
    pub fn len(&self) -> usize {
        self.sheet_count() + self.strip_count()
    }

    /// 注册表是否为空 / Whether the registry is empty
    pub fn is_empty(&self) -> bool {
        self.sheets.is_empty() && self.strips.is_empty()
    }

    /// 清空注册表 / Clear the registry
    pub fn clear(&mut self) {
        self.sheets.clear();
        self.strips.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sheet(name: &str) -> SheetRecord2 {
        SheetRecord2 {
            name: name.into(),
            width: 100.0,
            height: 200.0,
            cost: 10.0,
            grain_direction: None,
        }
    }

    fn strip(name: &str) -> StripRecord2 {
        StripRecord2 {
            name: name.into(),
            width: 50.0,
            length: 1_000.0,
            cost: 5.0,
        }
    }

    #[test]
    fn registry_preserves_separate_insertion_orders() {
        let mut registry = MaterialRegistry2::new();
        registry.register_sheet(sheet("sheet-2")).unwrap();
        registry.register_sheet(sheet("sheet-1")).unwrap();
        registry.register_strip(strip("strip-2")).unwrap();
        registry.register_strip(strip("strip-1")).unwrap();

        assert_eq!(registry.sheet_names(), ["sheet-2", "sheet-1"]);
        assert_eq!(registry.strip_names(), ["strip-2", "strip-1"]);
        assert_eq!(registry.len(), 4);
        assert!(!registry.is_empty());
    }

    #[test]
    fn same_name_is_allowed_across_material_kinds() {
        let mut registry = MaterialRegistry2::new();
        registry.register_sheet(sheet("shared")).unwrap();
        registry.register_strip(strip("shared")).unwrap();

        assert!(registry.contains_sheet("shared"));
        assert!(registry.contains_strip("shared"));
        assert_eq!(registry.get_sheet("shared").unwrap().width, 100.0);
        assert_eq!(registry.get_strip("shared").unwrap().width, 50.0);
    }

    #[test]
    fn duplicate_registration_is_rejected_without_mutation() {
        let mut registry = MaterialRegistry2::new();
        registry.register_sheet(sheet("sheet")).unwrap();
        registry.register_strip(strip("strip")).unwrap();
        let before = registry.clone();

        let sheet_error = registry.register_sheet(sheet("sheet")).unwrap_err();
        assert_eq!(sheet_error.code(), "ALREADY_EXIST");
        assert_eq!(
            sheet_error.message(),
            "板材已存在: sheet / Sheet already exists: sheet"
        );
        let strip_error = registry.register_strip(strip("strip")).unwrap_err();
        assert_eq!(strip_error.code(), "ALREADY_EXIST");
        assert_eq!(
            strip_error.message(),
            "卷材已存在: strip / Strip already exists: strip"
        );
        assert_eq!(registry, before);
    }

    #[test]
    fn clear_removes_both_material_kinds() {
        let mut registry = MaterialRegistry2::new();
        registry.register_sheet(sheet("sheet")).unwrap();
        registry.register_strip(strip("strip")).unwrap();
        registry.clear();

        assert!(registry.is_empty());
        assert!(registry.get_sheet("sheet").is_none());
        assert!(registry.get_strip("strip").is_none());
    }

    #[test]
    fn sheet_calculations_preserve_python_boundaries() {
        let unrestricted = sheet("sheet");
        assert_eq!(unrestricted.area(), 20_000.0);
        assert_eq!(unrestricted.aspect_ratio(), 0.5);
        assert!(unrestricted.can_fit(50.0, 100.0));
        assert!(unrestricted.can_fit(150.0, 80.0));
        assert!(!unrestricted.can_fit(0.0, 100.0));
        assert!(!unrestricted.can_fit(50.0, f64::NAN));

        let fixed_grain = SheetRecord2 {
            grain_direction: Some(true),
            ..unrestricted.clone()
        };
        assert!(fixed_grain.can_fit(50.0, 100.0));
        assert!(!fixed_grain.can_fit(150.0, 80.0));

        let reversible_grain = SheetRecord2 {
            grain_direction: Some(false),
            ..unrestricted.clone()
        };
        assert!(reversible_grain.can_fit(150.0, 80.0));

        let rotated = fixed_grain.rotate();
        assert_eq!((rotated.width, rotated.height), (200.0, 100.0));
        assert_eq!(rotated.cost, 10.0);
        assert_eq!(rotated.grain_direction, Some(false));
        assert_eq!(unrestricted.rotate().grain_direction, None);

        let zero_height = SheetRecord2 {
            width: -200.0,
            height: -0.0,
            ..unrestricted
        };
        assert_eq!(zero_height.aspect_ratio(), f64::INFINITY);
    }

    #[test]
    fn strip_calculations_preserve_python_boundaries() {
        let strip = StripRecord2 {
            width: 100.0,
            length: 500.0,
            ..strip("strip")
        };
        assert_eq!(strip.area(), 50_000.0);
        assert!(strip.can_fit(50.0, 200.0));
        assert!(!strip.can_fit(150.0, 200.0));
        assert!(!strip.can_fit(50.0, 600.0));
        assert!(!strip.can_fit(0.0, 200.0));
        assert!(!strip.can_fit(50.0, -1.0));
    }
}
