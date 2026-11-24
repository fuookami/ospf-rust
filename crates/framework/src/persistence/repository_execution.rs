//! 仓储执行计划 / Repository execution plans
//!
//! 该模块保存 Redis 与 SQLite Python 兼容仓储的权威命令决策。传输客户端、
//! 连接和游标仍由宿主语言提供，但键格式、扫描模式、SQL、参数来源、提交和
//! 关闭时序均由这里决定。
//!
//! This module owns the authoritative command decisions for the Python-compatible
//! Redis and SQLite repositories. Hosts still provide transport clients, connections,
//! and cursors, while key formats, scan patterns, SQL, parameter sources, commit, and
//! close ordering are decided here.

/// Redis 仓储执行计划 / Redis repository execution plan.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RedisRepositoryExecution {
    /// 按键读取 / Read by key.
    FindById {
        /// 完整键 / Complete key.
        key: String,
    },
    /// 保存实体 / Save an entity.
    Save {
        /// 键来源 / Key source.
        key: HostRepositoryValue,
        /// 值来源 / Value source.
        value: HostRepositoryValue,
    },
    /// 按键删除 / Delete by key.
    Delete {
        /// 完整键 / Complete key.
        key: String,
    },
    /// 列出全部键并逐键读取非空值 / List all keys and read non-null values one by one.
    FindAll {
        /// Redis `KEYS` 模式 / Redis `KEYS` pattern.
        key_pattern: String,
    },
}

/// SQLite 参数来源 / SQLite parameter source.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SqliteRepositoryParameter {
    /// 字符串字面量 / String literal.
    Text(String),
    /// 实体调用一次 `str` 后的宿主值 / Host value after one `str` call on the entity.
    StringifiedEntity,
}

/// SQLite 取数方式 / SQLite fetch mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SqliteRepositoryFetch {
    /// 不取数 / Do not fetch.
    None,
    /// 取一行 / Fetch one row.
    One,
    /// 取全部行 / Fetch all rows.
    All,
}

/// SQLite 仓储单次执行计划 / One-shot SQLite repository execution plan.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SqliteRepositoryExecution {
    /// 原样 SQL 文本 / Verbatim SQL text.
    pub sql: String,
    /// 按位置绑定的参数 / Positionally bound parameters.
    pub parameters: Vec<SqliteRepositoryParameter>,
    /// 执行后的取数方式 / Fetch mode after execution.
    pub fetch: SqliteRepositoryFetch,
    /// 是否在成功执行后提交 / Whether to commit after successful execution.
    pub commit: bool,
    /// 是否必须在 `finally` 中关闭连接 / Whether the connection must be closed in `finally`.
    pub close_connection: bool,
}

/// Redis 键与命令计划 / Redis key and command plan.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RedisRepositoryPlan {
    prefix: String,
}

impl RedisRepositoryPlan {
    /// 创建 Redis 计划 / Create a Redis plan.
    ///
    /// # Arguments
    ///
    /// * `prefix` - 原样键前缀 / Verbatim key prefix.
    #[must_use]
    pub fn new(prefix: impl Into<String>) -> Self {
        Self {
            prefix: prefix.into(),
        }
    }

    /// 构造完整键 / Construct a complete key.
    #[must_use]
    pub fn key(&self, identifier: &str) -> String {
        format!("{}:{identifier}", self.prefix)
    }

    /// 构造扫描模式 / Construct the scan pattern.
    #[must_use]
    pub fn key_pattern(&self) -> String {
        format!("{}:*", self.prefix)
    }

    /// 构造按键读取计划 / Build a read-by-key plan.
    #[must_use]
    pub fn find_by_id(&self, identifier: &str) -> RedisRepositoryExecution {
        RedisRepositoryExecution::FindById {
            key: self.key(identifier),
        }
    }

    /// 构造保存计划 / Build a save plan.
    ///
    /// 旧实现分别对实体调用两次 `str`，一次用于键，一次用于值。计划保留这个
    /// 顺序合同，宿主边界不得合并或复用两次结果。
    ///
    /// The legacy implementation called `str` twice, once for the key and once
    /// for the value. The plan preserves that ordering contract; the host
    /// boundary must not merge or reuse the two results.
    #[must_use]
    pub fn save(&self) -> RedisRepositoryExecution {
        RedisRepositoryExecution::Save {
            key: HostRepositoryValue::EntityKey {
                prefix: self.prefix.clone(),
            },
            value: HostRepositoryValue::StringifiedEntity,
        }
    }

    /// 构造删除计划 / Build a delete plan.
    #[must_use]
    pub fn delete(&self, identifier: &str) -> RedisRepositoryExecution {
        RedisRepositoryExecution::Delete {
            key: self.key(identifier),
        }
    }

    /// 构造全量读取计划 / Build a find-all plan.
    #[must_use]
    pub fn find_all(&self) -> RedisRepositoryExecution {
        RedisRepositoryExecution::FindAll {
            key_pattern: self.key_pattern(),
        }
    }
}

/// Redis 宿主值来源 / Redis host-value source.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HostRepositoryValue {
    /// 实体字符串加原样前缀构成的键 / Key made from an entity string and verbatim prefix.
    EntityKey {
        /// 原样键前缀 / Verbatim key prefix.
        prefix: String,
    },
    /// 实体字符串值 / Stringified entity value.
    StringifiedEntity,
}

/// SQLite 语句与生命周期计划 / SQLite statement and lifecycle plan.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SqliteRepositoryPlan {
    table_name: String,
}

impl SqliteRepositoryPlan {
    /// 创建 SQLite 计划 / Create a SQLite plan.
    ///
    /// 表名按历史实现原样插入 SQL，不在这里改变校验或引用规则。
    ///
    /// The table name is inserted verbatim as in the historical implementation;
    /// this layer does not change validation or quoting rules.
    #[must_use]
    pub fn new(table_name: impl Into<String>) -> Self {
        Self {
            table_name: table_name.into(),
        }
    }

    /// 构造按键读取计划 / Build a read-by-key plan.
    #[must_use]
    pub fn find_by_id(&self, identifier: &str) -> SqliteRepositoryExecution {
        SqliteRepositoryExecution {
            sql: format!("SELECT * FROM {} WHERE id = ?", self.table_name),
            parameters: vec![SqliteRepositoryParameter::Text(identifier.to_owned())],
            fetch: SqliteRepositoryFetch::One,
            commit: false,
            close_connection: true,
        }
    }

    /// 构造保存计划 / Build a save plan.
    #[must_use]
    pub fn save(&self) -> SqliteRepositoryExecution {
        SqliteRepositoryExecution {
            sql: format!(
                "INSERT OR REPLACE INTO {} (data) VALUES (?)",
                self.table_name
            ),
            parameters: vec![SqliteRepositoryParameter::StringifiedEntity],
            fetch: SqliteRepositoryFetch::None,
            commit: true,
            close_connection: true,
        }
    }

    /// 构造删除计划 / Build a delete plan.
    #[must_use]
    pub fn delete(&self, identifier: &str) -> SqliteRepositoryExecution {
        SqliteRepositoryExecution {
            sql: format!("DELETE FROM {} WHERE id = ?", self.table_name),
            parameters: vec![SqliteRepositoryParameter::Text(identifier.to_owned())],
            fetch: SqliteRepositoryFetch::None,
            commit: true,
            close_connection: true,
        }
    }

    /// 构造全量读取计划 / Build a find-all plan.
    #[must_use]
    pub fn find_all(&self) -> SqliteRepositoryExecution {
        SqliteRepositoryExecution {
            sql: format!("SELECT * FROM {}", self.table_name),
            parameters: Vec::new(),
            fetch: SqliteRepositoryFetch::All,
            commit: false,
            close_connection: true,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{
        HostRepositoryValue, RedisRepositoryExecution, RedisRepositoryPlan,
        SqliteRepositoryExecution, SqliteRepositoryFetch, SqliteRepositoryParameter,
        SqliteRepositoryPlan,
    };

    #[test]
    fn redis_plan_preserves_historical_key_and_command_semantics() {
        let plan = RedisRepositoryPlan::new("sample");

        assert_eq!(plan.key("item"), "sample:item");
        assert_eq!(plan.key_pattern(), "sample:*");
        assert_eq!(
            plan.find_by_id("item"),
            RedisRepositoryExecution::FindById {
                key: "sample:item".to_owned()
            }
        );
        assert_eq!(
            plan.save(),
            RedisRepositoryExecution::Save {
                key: HostRepositoryValue::EntityKey {
                    prefix: "sample".to_owned()
                },
                value: HostRepositoryValue::StringifiedEntity,
            }
        );
        assert_eq!(
            plan.delete("item"),
            RedisRepositoryExecution::Delete {
                key: "sample:item".to_owned()
            }
        );
        assert_eq!(
            plan.find_all(),
            RedisRepositoryExecution::FindAll {
                key_pattern: "sample:*".to_owned()
            }
        );
    }

    #[test]
    fn sqlite_plan_preserves_historical_statements_and_lifecycle() {
        let plan = SqliteRepositoryPlan::new("test_items");

        assert_eq!(
            plan.find_by_id("item"),
            SqliteRepositoryExecution {
                sql: "SELECT * FROM test_items WHERE id = ?".to_owned(),
                parameters: vec![SqliteRepositoryParameter::Text("item".to_owned())],
                fetch: SqliteRepositoryFetch::One,
                commit: false,
                close_connection: true,
            }
        );
        assert_eq!(
            plan.save(),
            SqliteRepositoryExecution {
                sql: "INSERT OR REPLACE INTO test_items (data) VALUES (?)".to_owned(),
                parameters: vec![SqliteRepositoryParameter::StringifiedEntity],
                fetch: SqliteRepositoryFetch::None,
                commit: true,
                close_connection: true,
            }
        );
        assert_eq!(
            plan.delete("item"),
            SqliteRepositoryExecution {
                sql: "DELETE FROM test_items WHERE id = ?".to_owned(),
                parameters: vec![SqliteRepositoryParameter::Text("item".to_owned())],
                fetch: SqliteRepositoryFetch::None,
                commit: true,
                close_connection: true,
            }
        );
        assert_eq!(
            plan.find_all(),
            SqliteRepositoryExecution {
                sql: "SELECT * FROM test_items".to_owned(),
                parameters: Vec::new(),
                fetch: SqliteRepositoryFetch::All,
                commit: false,
                close_connection: true,
            }
        );
    }

    #[test]
    fn plans_keep_prefix_and_table_text_verbatim() {
        let redis = RedisRepositoryPlan::new("prefix:*");
        let sqlite = SqliteRepositoryPlan::new("schema.from");

        assert_eq!(redis.key("id"), "prefix:*:id");
        assert_eq!(redis.key_pattern(), "prefix:*:*");
        assert_eq!(sqlite.find_all().sql, "SELECT * FROM schema.from");
    }
}
