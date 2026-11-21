//! 任务编译行名称的任务数推断 / Task-count inference from task compilation row names.

use num_bigint::{BigInt, ParseBigIntError};

/// 名称和后缀的字符串协议 / String protocol for a name and its suffix.
pub trait TaskConstraintName {
    /// 后缀类型 / Suffix type.
    type Suffix;
    /// 解析所得整数类型 / Parsed integer type.
    type Integer;
    /// 协议错误 / Protocol error.
    type Error;

    /// 检查前缀 / Check the prefix.
    fn starts_with(&self, prefix: &str) -> Result<bool, Self::Error>;
    /// 移除前缀 / Remove the prefix.
    fn remove_prefix(&self, prefix: &str) -> Result<Self::Suffix, Self::Error>;
    /// 检查 ASCII / Check for ASCII.
    fn is_ascii(suffix: &Self::Suffix) -> Result<bool, Self::Error>;
    /// 检查十进制数字 / Check for decimal digits.
    fn is_decimal(suffix: &Self::Suffix) -> Result<bool, Self::Error>;
    /// 解析整数 / Parse the integer.
    fn parse_integer(suffix: &Self::Suffix) -> Result<Self::Integer, Self::Error>;
    /// 比较整数的规范表示 / Compare the canonical integer representation.
    fn matches_integer(suffix: &Self::Suffix, value: &Self::Integer) -> Result<bool, Self::Error>;
    /// 转换为任意精度索引 / Convert to an arbitrary-precision index.
    fn into_index(value: Self::Integer) -> Result<BigInt, Self::Error>;
}

/// 依据规范任务行的最大编号推断任务数 / Infer the count from the largest canonical task row.
pub fn task_count_from_constraint_names<N>(
    names: impl IntoIterator<Item = Result<N, N::Error>>,
) -> Result<BigInt, N::Error>
where
    N: TaskConstraintName,
{
    let mut largest: Option<BigInt> = None;
    for name in names {
        let name = name?;
        let prefix = "task_compilation_";
        if !name.starts_with(prefix)? {
            continue;
        }
        let suffix = name.remove_prefix(prefix)?;
        if N::is_ascii(&suffix)?
            && N::is_decimal(&suffix)?
            && N::matches_integer(&suffix, &N::parse_integer(&suffix)?)?
        {
            let index = N::into_index(N::parse_integer(&suffix)?)?;
            largest = Some(match largest {
                Some(current) => current.max(index),
                None => index,
            });
        }
    }
    Ok(largest.unwrap_or_else(|| BigInt::from(-1)) + 1)
}

impl<'a> TaskConstraintName for &'a str {
    type Suffix = &'a str;
    type Integer = BigInt;
    type Error = ParseBigIntError;

    fn starts_with(&self, prefix: &str) -> Result<bool, Self::Error> {
        Ok(str::starts_with(self, prefix))
    }

    fn remove_prefix(&self, prefix: &str) -> Result<Self::Suffix, Self::Error> {
        Ok(self.strip_prefix(prefix).unwrap_or(self))
    }

    fn is_ascii(suffix: &Self::Suffix) -> Result<bool, Self::Error> {
        Ok(str::is_ascii(suffix))
    }

    fn is_decimal(suffix: &Self::Suffix) -> Result<bool, Self::Error> {
        Ok(!suffix.is_empty() && suffix.bytes().all(|byte| byte.is_ascii_digit()))
    }

    fn parse_integer(suffix: &Self::Suffix) -> Result<Self::Integer, Self::Error> {
        suffix.parse()
    }

    fn matches_integer(suffix: &Self::Suffix, value: &Self::Integer) -> Result<bool, Self::Error> {
        Ok(*suffix == value.to_string())
    }

    fn into_index(value: Self::Integer) -> Result<BigInt, Self::Error> {
        Ok(value)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn infers_only_canonical_ascii_rows_with_arbitrary_precision() {
        let names = [
            "task_compilation_2",
            "task_compilation_01",
            "task_compilation_١",
            "task_compilation_340282366920938463463374607431768211456",
            "other",
        ];
        assert_eq!(
            task_count_from_constraint_names(names.into_iter().map(Ok)).unwrap(),
            (BigInt::from(1) << 128) + 1,
        );
        assert_eq!(
            task_count_from_constraint_names(std::iter::empty::<Result<&str, ParseBigIntError>>())
                .unwrap(),
            BigInt::from(0),
        );
    }
}
