//! 材料排名排序适配 / Material-ranking sort adapter
//!
//! 复用领域级 CPython Timsort 协议，并声明材料总成本的严格小于关系。
//! Reuse the domain-level CPython Timsort protocol and declare strict-less ordering by total cost.

use crate::domain::compat_sort::{PythonSortable, python_list_sort as domain_python_list_sort};

use super::MaterialSelection2;

impl PythonSortable for MaterialSelection2 {
    fn python_less(&self, right: &Self) -> bool {
        self.total_cost < right.total_cost
    }
}

pub(super) fn python_list_sort(values: &mut [MaterialSelection2]) {
    domain_python_list_sort(values);
}
