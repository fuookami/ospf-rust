//! 二维物品与放置结果的裸值几何 / Bare-value geometry for 2D items and placement results
//!
//! These operations preserve the existing Python model's observable IEEE-754 behavior while
//! keeping the formulas in the Rust domain.

/// 矩形物品几何 / Rectangle item geometry
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RectangleGeometry {
    /// 宽度 / Width
    pub width: f64,
    /// 高度 / Height
    pub height: f64,
    /// 是否允许旋转 / Whether rotation is allowed
    pub can_rotate: bool,
}

impl RectangleGeometry {
    /// 面积 / Area
    pub fn area(&self) -> f64 {
        self.width * self.height
    }

    /// 周长 / Perimeter
    pub fn perimeter(&self) -> f64 {
        2.0 * (self.width + self.height)
    }

    /// 宽高比 / Aspect ratio
    pub fn aspect_ratio(&self) -> f64 {
        if self.height == 0.0 {
            f64::INFINITY
        } else {
            self.width / self.height
        }
    }

    /// 旋转后的宽高 / Rotated dimensions
    pub fn rotated_dimensions(&self) -> (f64, f64) {
        (self.height, self.width)
    }

    /// 在考虑允许旋转时是否能放入容器 / Whether the item fits, considering allowed rotation
    pub fn fits_in(&self, container_width: f64, container_height: f64) -> bool {
        let fits_normal = self.width <= container_width && self.height <= container_height;
        let fits_rotated =
            self.can_rotate && self.height <= container_width && self.width <= container_height;
        fits_normal || fits_rotated
    }
}

/// 圆形物品几何 / Circle item geometry
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CircleGeometry {
    /// 半径 / Radius
    pub radius: f64,
}

impl CircleGeometry {
    /// 直径 / Diameter
    pub fn diameter(&self) -> f64 {
        2.0 * self.radius
    }

    /// 面积 / Area
    pub fn area(&self) -> f64 {
        std::f64::consts::PI * self.radius * self.radius
    }

    /// 周长 / Circumference
    pub fn circumference(&self) -> f64 {
        2.0 * std::f64::consts::PI * self.radius
    }

    /// 是否能放入容器 / Whether the circle fits in a container
    pub fn fits_in(&self, container_width: f64, container_height: f64) -> bool {
        self.diameter() <= container_width && self.diameter() <= container_height
    }

    /// 两个圆是否重叠 / Whether two circles overlap
    pub fn overlaps_with(
        &self,
        other: &Self,
        self_x: f64,
        self_y: f64,
        other_x: f64,
        other_y: f64,
    ) -> bool {
        let dx = self_x - other_x;
        let dy = self_y - other_y;
        let center_dist_sq = dx * dx + dy * dy;
        let radius_sum = self.radius + other.radius;
        center_dist_sq < radius_sum * radius_sum
    }

    /// 到另一圆的最小距离 / Minimum distance to another circle
    pub fn distance_to(
        &self,
        other: &Self,
        self_x: f64,
        self_y: f64,
        other_x: f64,
        other_y: f64,
    ) -> f64 {
        let dx = self_x - other_x;
        let dy = self_y - other_y;
        let center_dist = (dx * dx + dy * dy).sqrt();
        center_dist - (self.radius + other.radius)
    }
}

/// 单个放置结果的裸值几何 / Bare-value geometry of one placement result
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PlacementResultGeometry {
    /// 左下角 x 坐标 / Lower-left x coordinate
    pub x: f64,
    /// 左下角 y 坐标 / Lower-left y coordinate
    pub y: f64,
    /// 放置宽度 / Placed width
    pub placed_width: f64,
    /// 放置高度 / Placed height
    pub placed_height: f64,
}

impl PlacementResultGeometry {
    /// 右边界 / Right boundary
    pub fn right(&self) -> f64 {
        self.x + self.placed_width
    }

    /// 上边界 / Top boundary
    pub fn top(&self) -> f64 {
        self.y + self.placed_height
    }

    /// 面积 / Area
    pub fn area(&self) -> f64 {
        self.placed_width * self.placed_height
    }

    /// 中心 x 坐标 / Centre x coordinate
    pub fn center_x(&self) -> f64 {
        self.x + self.placed_width / 2.0
    }

    /// 中心 y 坐标 / Centre y coordinate
    pub fn center_y(&self) -> f64 {
        self.y + self.placed_height / 2.0
    }

    /// 两个放置结果是否重叠 / Whether two placement results overlap
    pub fn overlaps_with(&self, other: &Self) -> bool {
        if self.right() <= other.x || other.right() <= self.x {
            return false;
        }
        !(self.top() <= other.y || other.top() <= self.y)
    }

    /// 是否包含一个点，右/上边界不包含 / Whether a point is inside, excluding the right/top edges
    pub fn contains_point(&self, px: f64, py: f64) -> bool {
        self.x <= px && px < self.right() && self.y <= py && py < self.top()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rectangle_geometry_preserves_formulas_rotation_and_fit_rules() {
        let rectangle = RectangleGeometry {
            width: 8.0,
            height: 4.0,
            can_rotate: true,
        };
        assert_eq!(rectangle.area(), 32.0);
        assert_eq!(rectangle.perimeter(), 24.0);
        assert_eq!(rectangle.aspect_ratio(), 2.0);
        assert_eq!(rectangle.rotated_dimensions(), (4.0, 8.0));
        assert!(rectangle.fits_in(4.0, 8.0));
        assert!(!rectangle.fits_in(3.0, 9.0));

        let zero_height = RectangleGeometry {
            height: -0.0,
            ..rectangle
        };
        assert_eq!(zero_height.aspect_ratio(), f64::INFINITY);
    }

    #[test]
    fn circle_geometry_preserves_formulas_tangency_and_distance() {
        let first = CircleGeometry { radius: 3.0 };
        let second = CircleGeometry { radius: 2.0 };
        assert_eq!(first.diameter(), 6.0);
        assert_eq!(first.area(), std::f64::consts::PI * 3.0 * 3.0);
        assert_eq!(first.circumference(), 2.0 * std::f64::consts::PI * 3.0);
        assert!(first.fits_in(6.0, 6.0));
        assert!(!first.overlaps_with(&second, 0.0, 0.0, 5.0, 0.0));
        assert!(first.overlaps_with(&second, 0.0, 0.0, 4.9, 0.0));
        assert_eq!(first.distance_to(&second, 0.0, 0.0, 5.0, 0.0), 0.0);
    }

    #[test]
    fn placement_geometry_preserves_edges_overlap_and_half_open_contains() {
        let first = PlacementResultGeometry {
            x: 10.0,
            y: 20.0,
            placed_width: 10.0,
            placed_height: 4.0,
        };
        let touching = PlacementResultGeometry {
            x: 20.0,
            y: 20.0,
            placed_width: 5.0,
            placed_height: 4.0,
        };
        let overlapping = PlacementResultGeometry {
            x: 19.0,
            y: 21.0,
            placed_width: 5.0,
            placed_height: 4.0,
        };
        assert_eq!(first.right(), 20.0);
        assert_eq!(first.top(), 24.0);
        assert_eq!(first.area(), 40.0);
        assert_eq!(first.center_x(), 15.0);
        assert_eq!(first.center_y(), 22.0);
        assert!(!first.overlaps_with(&touching));
        assert!(first.overlaps_with(&overlapping));
        assert!(first.contains_point(10.0, 20.0));
        assert!(!first.contains_point(20.0, 20.0));
        assert!(!first.contains_point(10.0, 24.0));
    }
}
