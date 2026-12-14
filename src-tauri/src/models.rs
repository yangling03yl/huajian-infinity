use serde::{Deserialize, Serialize};

/// 全部字段带默认值：box.json 是外部可控数据，缺字段时必须仍能打开整个花匣，
/// 而不是让 `serde_json::from_slice` 整体失败、把这一个花匣里的所有花笺都读不出来。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NoteMeta {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub color: String,
    #[serde(default)]
    pub file: String,
    #[serde(default)]
    pub created_at: String,
    #[serde(default)]
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BoxIndex {
    #[serde(default)]
    pub version: u32,
    /// 打开时无条件被文件名覆盖（见 `BoxStore::open`），因此缺失也不影响功能
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub created_at: String,
    #[serde(default)]
    pub notes: Vec<NoteMeta>,
}

#[derive(Debug, Clone, Serialize)]
pub struct BoxInfo {
    pub id: String,
    pub path: String,
    pub name: String,
    pub note_count: usize,
}

/// 快照元信息（记录在 md 文件目录段中）
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SnapshotMeta {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub version: u32,
    #[serde(default)]
    pub label: String,
    #[serde(default)]
    pub created_at: String,
}
