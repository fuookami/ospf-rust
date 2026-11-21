//! 简单二维放置几何 / Simple 2D placement geometry
//!
//! 为以裸 `f64` 表达宽高的二维装箱门面提供放置与重叠判定。该模块保持既有公开语义：
//! 坐标检查使用 IEEE-754 比较，贴边不算重叠，圆形结果使用外接正方形。
//! Provides placement and overlap decisions for 2D packing facades whose dimensions are bare `f64`
//! values. The existing public semantics are preserved: coordinate checks use IEEE-754 comparisons,
//! edge contact is not overlap, and circle results use an enclosing square.

/// 一个已放置物品的几何快照 / Geometric snapshot of one placed item
#[derive(Debug, Clone, PartialEq)]
pub struct GeometricPlacement {
    /// 物品身份 / Item identity
    pub item_key: String,
    /// 左下角 x 坐标 / Lower-left x coordinate
    pub x: f64,
    /// 左下角 y 坐标 / Lower-left y coordinate
    pub y: f64,
    /// 放置宽度 / Placed width
    pub placed_width: f64,
    /// 放置高度 / Placed height
    pub placed_height: f64,
    /// 是否旋转 / Whether rotated
    pub rotated: bool,
}

/// 被拒绝的放置 / Rejected placement
#[derive(Debug, Clone, PartialEq)]
pub enum PlacementGeometryError {
    /// 矩形坐标为负 / Rectangle coordinate is negative
    InvalidPosition {
        /// x 坐标 / X coordinate
        x: f64,
        /// y 坐标 / Y coordinate
        y: f64,
    },
    /// 矩形超出右边界 / Rectangle exceeds the right boundary
    RectangleExceedsRight {
        /// x 坐标 / X coordinate
        x: f64,
        /// 放置宽度 / Placed width
        width: f64,
        /// 容器宽度 / Container width
        container_width: f64,
    },
    /// 矩形超出上边界 / Rectangle exceeds the top boundary
    RectangleExceedsTop {
        /// y 坐标 / Y coordinate
        y: f64,
        /// 放置高度 / Placed height
        height: f64,
        /// 容器高度 / Container height
        container_height: f64,
    },
    /// 圆形越过左边界或下边界 / Circle crosses the left or bottom boundary
    CircleExceedsLeftOrBottom {
        /// 圆心 x 坐标 / Centre x coordinate
        x: f64,
        /// 圆心 y 坐标 / Centre y coordinate
        y: f64,
        /// 半径 / Radius
        radius: f64,
    },
    /// 圆形超出右边界 / Circle exceeds the right boundary
    CircleExceedsRight {
        /// 圆心 x 坐标 / Centre x coordinate
        x: f64,
        /// 半径 / Radius
        radius: f64,
        /// 容器宽度 / Container width
        container_width: f64,
    },
    /// 圆形超出上边界 / Circle exceeds the top boundary
    CircleExceedsTop {
        /// 圆心 y 坐标 / Centre y coordinate
        y: f64,
        /// 半径 / Radius
        radius: f64,
        /// 容器高度 / Container height
        container_height: f64,
    },
    /// 两个已放置物品重叠 / Two placed items overlap
    Overlap {
        /// 首件下标 / First item index
        first_index: usize,
        /// 次件下标 / Second item index
        second_index: usize,
    },
}

/// 裸 `f64` 二维放置器 / Bare-`f64` 2D placement helper
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GeometricPacker {
    /// 容器宽度 / Container width
    pub container_width: f64,
    /// 容器高度 / Container height
    pub container_height: f64,
}

impl GeometricPacker {
    /// 创建放置器 / Create a placement helper
    pub fn new(container_width: f64, container_height: f64) -> Self {
        Self {
            container_width,
            container_height,
        }
    }

    /// 容器面积 / Container area
    pub fn container_area(&self) -> f64 {
        self.container_width * self.container_height
    }

    /// 放置矩形并返回几何快照 / Place a rectangle and return its geometric snapshot
    pub fn place_rectangle(
        &self,
        item_key: impl Into<String>,
        width: f64,
        height: f64,
        x: f64,
        y: f64,
        rotate: bool,
    ) -> Result<GeometricPlacement, PlacementGeometryError> {
        let placed_width = if rotate { height } else { width };
        let placed_height = if rotate { width } else { height };

        if x < 0.0 || y < 0.0 {
            return Err(PlacementGeometryError::InvalidPosition { x, y });
        }
        if x + placed_width > self.container_width {
            return Err(PlacementGeometryError::RectangleExceedsRight {
                x,
                width: placed_width,
                container_width: self.container_width,
            });
        }
        if y + placed_height > self.container_height {
            return Err(PlacementGeometryError::RectangleExceedsTop {
                y,
                height: placed_height,
                container_height: self.container_height,
            });
        }

        Ok(GeometricPlacement {
            item_key: item_key.into(),
            x,
            y,
            placed_width,
            placed_height,
            rotated: rotate,
        })
    }

    /// 放置圆形并返回其外接正方形容器快照 / Place a circle and return its enclosing-square snapshot
    pub fn place_circle(
        &self,
        item_key: impl Into<String>,
        radius: f64,
        x: f64,
        y: f64,
    ) -> Result<GeometricPlacement, PlacementGeometryError> {
        if x - radius < 0.0 || y - radius < 0.0 {
            return Err(PlacementGeometryError::CircleExceedsLeftOrBottom { x, y, radius });
        }
        if x + radius > self.container_width {
            return Err(PlacementGeometryError::CircleExceedsRight {
                x,
                radius,
                container_width: self.container_width,
            });
        }
        if y + radius > self.container_height {
            return Err(PlacementGeometryError::CircleExceedsTop {
                y,
                radius,
                container_height: self.container_height,
            });
        }

        Ok(GeometricPlacement {
            item_key: item_key.into(),
            x: x - radius,
            y: y - radius,
            placed_width: 2.0 * radius,
            placed_height: 2.0 * radius,
            rotated: false,
        })
    }

    /// 检查全部放置两两不重叠 / Check that every pair of placements is disjoint
    pub fn check_no_overlap(
        &self,
        placed: &[GeometricPlacement],
    ) -> Result<(), PlacementGeometryError> {
        for first_index in 0..placed.len() {
            for second_index in first_index + 1..placed.len() {
                if placements_overlap(&placed[first_index], &placed[second_index]) {
                    return Err(PlacementGeometryError::Overlap {
                        first_index,
                        second_index,
                    });
                }
            }
        }
        Ok(())
    }
}

/// 按外接正方形判定两个放置是否重叠 / Whether two placements overlap as enclosing rectangles
///
/// 比较顺序与既有 Python 实现一致，以保持 NaN、无穷值及贴边行为。
/// The comparison order matches the existing Python implementation so NaN, infinity and edge-contact
/// behavior remain unchanged.
pub fn placements_overlap(first: &GeometricPlacement, second: &GeometricPlacement) -> bool {
    let first_right = first.x + first.placed_width;
    let first_top = first.y + first.placed_height;
    let second_right = second.x + second.placed_width;
    let second_top = second.y + second.placed_height;
    if first_right <= second.x || second_right <= first.x {
        return false;
    }
    !(first_top <= second.y || second_top <= first.y)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rectangle(item_key: &str, x: f64, y: f64) -> GeometricPlacement {
        GeometricPlacement {
            item_key: item_key.into(),
            x,
            y,
            placed_width: 20.0,
            placed_height: 20.0,
            rotated: false,
        }
    }

    #[test]
    fn rectangle_and_circle_placement_preserve_rotation_and_bounds() {
        let packer = GeometricPacker::new(100.0, 80.0);
        let rotated = packer
            .place_rectangle("r", 20.0, 10.0, 10.0, 20.0, true)
            .unwrap();
        assert_eq!(rotated.placed_width, 10.0);
        assert_eq!(rotated.placed_height, 20.0);
        assert!(rotated.rotated);

        let circle = packer.place_circle("c", 10.0, 20.0, 20.0).unwrap();
        assert_eq!(circle.x, 10.0);
        assert_eq!(circle.y, 10.0);
        assert_eq!(circle.placed_width, 20.0);
        assert_eq!(circle.placed_height, 20.0);
        assert!(!circle.rotated);
        assert_eq!(packer.container_area(), 8000.0);
    }

    #[test]
    fn failures_keep_structured_boundary_identity() {
        let packer = GeometricPacker::new(50.0, 50.0);
        assert_eq!(
            packer
                .place_rectangle("r", 10.0, 10.0, -1.0, 0.0, false)
                .unwrap_err(),
            PlacementGeometryError::InvalidPosition { x: -1.0, y: 0.0 }
        );
        assert_eq!(
            packer
                .place_rectangle("r", 20.0, 10.0, 40.0, 0.0, false)
                .unwrap_err(),
            PlacementGeometryError::RectangleExceedsRight {
                x: 40.0,
                width: 20.0,
                container_width: 50.0
            }
        );
        assert_eq!(
            packer.place_circle("c", 10.0, 5.0, 50.0).unwrap_err(),
            PlacementGeometryError::CircleExceedsLeftOrBottom {
                x: 5.0,
                y: 50.0,
                radius: 10.0
            }
        );
    }

    #[test]
    fn overlap_uses_strict_edges_and_first_input_pair() {
        let packer = GeometricPacker::new(100.0, 100.0);
        packer
            .check_no_overlap(&[rectangle("a", 0.0, 0.0), rectangle("b", 20.0, 0.0)])
            .unwrap();
        assert_eq!(
            packer
                .check_no_overlap(&[
                    rectangle("a", 0.0, 0.0),
                    rectangle("b", 5.0, 5.0),
                    rectangle("c", 10.0, 10.0),
                ])
                .unwrap_err(),
            PlacementGeometryError::Overlap {
                first_index: 0,
                second_index: 1
            }
        );
    }

    #[test]
    fn non_finite_values_follow_existing_comparison_semantics() {
        let packer = GeometricPacker::new(f64::INFINITY, f64::INFINITY);
        let placed = packer
            .place_rectangle("nan", f64::NAN, 10.0, 0.0, 0.0, false)
            .unwrap();
        let other = rectangle("other", 1.0, 1.0);
        assert!(placements_overlap(&placed, &other));
    }
}
