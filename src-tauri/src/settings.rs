use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// 花笺自己的用户设置。
///
/// 存放位置由调用方传入（见 `crate::paths::note_settings_path`）；
/// 正常是 `<config_dir>/huajian/花笺/settings.json`。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppSettings {
    #[serde(default = "default_theme")]
    pub theme: String,
    #[serde(default)]
    pub dark: bool,
    #[serde(default = "default_sidebar_width")]
    pub sidebar_width: u32,
    /// 正文宽度模式：left75（靠左 75%，默认）/ full（铺满）
    /// 用 Option 以区分「老配置里没写过」与「写过具体值」，供迁移判断
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub width_mode: Option<String>,
    /// 旧版字段：正文是否铺满。仅用于读取老配置并迁移到 width_mode，不再写出
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub full_width: Option<bool>,
    /// 字数统计规则：char（每个字符记 1 字，默认）/ word2（字母数字每 2 个记 1 字）
    #[serde(default = "default_word_count_rule")]
    pub word_count_rule: String,
    /// 已打开花匣的有序路径（启动时按此顺序自动打开）
    #[serde(default)]
    pub boxes: Vec<String>,
}

/// 正文宽度模式：靠左 75%（默认）
pub const WIDTH_MODE_LEFT75: &str = "left75";
/// 正文宽度模式：铺满窗口
pub const WIDTH_MODE_FULL: &str = "full";

/// 字数统计规则：汉字、字母、数字、标点各记 1 字（默认）
pub const WORD_COUNT_CHAR: &str = "char";
/// 字数统计规则：汉字与标点各记 1 字，字母数字每 2 个记 1 字
pub const WORD_COUNT_WORD2: &str = "word2";

fn default_theme() -> String {
    "warm-paper".into()
}

fn default_sidebar_width() -> u32 {
    300
}

fn default_width_mode() -> String {
    WIDTH_MODE_LEFT75.into()
}

fn default_word_count_rule() -> String {
    WORD_COUNT_CHAR.into()
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            theme: default_theme(),
            dark: false,
            sidebar_width: default_sidebar_width(),
            width_mode: Some(default_width_mode()),
            full_width: None,
            word_count_rule: default_word_count_rule(),
            boxes: Vec::new(),
        }
    }
}

/// 内存中的用户状态
pub struct AppState {
    pub settings: AppSettings,
}

impl AppSettings {
    /// 归一化：未知宽度模式（含已删除的 narrow）回落到默认；老配置的 full_width 迁移到 width_mode
    ///
    /// 迁移规则：老配置里显式写了 full_width 的（true→铺满）尊重原选择；
    /// false（旧的「专注阅读」档）与完全没写过的都回落到「靠左 75%」，
    /// 因为专注阅读模式已删除，靠左 75% 是新的默认布局。
    pub fn sanitized(mut self) -> Self {
        let valid = matches!(
            self.width_mode.as_deref(),
            Some(WIDTH_MODE_LEFT75) | Some(WIDTH_MODE_FULL)
        );
        if !valid {
            self.width_mode = Some(match self.full_width {
                Some(true) => WIDTH_MODE_FULL.into(),
                _ => default_width_mode(),
            });
        }
        // 迁移完成后不再保留旧字段
        self.full_width = None;
        // 未知字数规则（含老配置缺字段）一律回落到默认
        if !matches!(
            self.word_count_rule.as_str(),
            WORD_COUNT_CHAR | WORD_COUNT_WORD2
        ) {
            self.word_count_rule = default_word_count_rule();
        }
        self
    }

    /// 取当前宽度模式（字段缺失时按默认）
    #[allow(dead_code)] // 仅测试与调试使用；生产代码直接读字段
    pub fn width_mode(&self) -> &str {
        self.width_mode.as_deref().unwrap_or(WIDTH_MODE_LEFT75)
    }
}

/// 读取设置文件；缺失返回默认值，**损坏时先备份再回落默认值**。
///
/// 不能只是静默回落：下一次 `save` 会把默认值写回去，用户原配置就此永久消失。
/// 生产路径用 `load_with_notice`（要把失败告诉用户），这里只给测试用。
#[cfg(test)]
pub fn load(path: &Path) -> AppSettings {
    load_with_notice(path).0
}

/// 同 `load`，但解析失败时额外返回一条必须让用户看见的中文提示。
///
/// 修复前解析失败是纯静默的：花匣列表清空、主题回到默认，用户毫无感知，
/// 而下一次保存就把原文件覆盖掉了（备份成功时原文件已归档，失败时连归档都没有）。
pub fn load_with_notice(path: &Path) -> (AppSettings, Option<String>) {
    let Ok(bytes) = fs::read(path) else {
        return (AppSettings::default(), None);
    };
    match serde_json::from_slice::<AppSettings>(&bytes) {
        Ok(s) => (s.sanitized(), None),
        Err(e) => {
            let notice = match backup_broken(path) {
                Some(archived) => format!(
                    "设置文件解析失败（{e}），本次使用默认设置；原文件已备份为 {}",
                    archived.display()
                ),
                None => format!(
                    "设置文件解析失败（{e}），本次使用默认设置；原文件 {} 未能备份，下次保存会覆盖它",
                    path.display()
                ),
            };
            (AppSettings::default(), Some(notice))
        }
    }
}

/// 把损坏的设置文件改名归档为 `settings.json.broken-YYYYMMDD`，重名再追加 `-2`、`-3`…
fn backup_broken(path: &Path) -> Option<PathBuf> {
    let name = path.file_name()?.to_string_lossy().to_string();
    let stamp = chrono::Local::now().format("%Y%m%d").to_string();
    for i in 1..=100u32 {
        let candidate = path.with_file_name(if i == 1 {
            format!("{name}.broken-{stamp}")
        } else {
            format!("{name}.broken-{stamp}-{i}")
        });
        if !candidate.exists() {
            return fs::rename(path, &candidate).ok().map(|()| candidate);
        }
    }
    None
}

/// 原子保存设置文件（临时文件 → fsync → rename → 同步目录项），自动创建父目录。
///
/// 少了 `sync_all`，rename 之后断电仍可能留下一个长度为 0 的 settings.json，
/// 而 `load` 会把解析失败当成损坏并回落默认值——用户的花匣列表就此清空。
pub fn save(path: &Path, settings: &AppSettings) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("创建配置目录失败: {e}"))?;
    }
    let json = serde_json::to_vec_pretty(settings).map_err(|e| e.to_string())?;
    let tmp = tmp_path(path);
    let written = (|| -> std::io::Result<()> {
        let mut file = fs::File::create(&tmp)?;
        file.write_all(&json)?;
        file.sync_all()
    })();
    if let Err(e) = written {
        let _ = fs::remove_file(&tmp);
        return Err(format!("写入配置文件失败: {e}"));
    }
    if let Err(e) = fs::rename(&tmp, path) {
        let _ = fs::remove_file(&tmp);
        return Err(format!("保存配置文件失败: {e}"));
    }
    if let Some(parent) = path.parent() {
        crate::box_store::sync_dir(parent);
    }
    Ok(())
}

/// `settings.json` → 同目录下的 `.<uuid>.tmp`
///
/// 修复前是固定的 `settings.json.tmp`：同目录下真有这个文件时会被截断并被 rename 搬走
/// （与 `box_store::repack` 修过的撞名问题是同一类），失败后还会残留临时文件。
fn tmp_path(path: &Path) -> PathBuf {
    path.with_file_name(format!(".settings-{}.tmp", Uuid::new_v4()))
}

/// 把有序路径列表里的 `old` **原位替换**为 `new`（保持顺序），并顺手去重。
///
/// 花匣改名后必须用它：`open_box` 的 push 会让顺序错乱，`close_box` 的 retain 会直接丢条目。
pub fn replace_box_path(list: &mut Vec<String>, old: &str, new: &str) {
    for p in list.iter_mut() {
        if p == old {
            *p = new.to_string();
        }
    }
    let mut seen = std::collections::HashSet::new();
    list.retain(|p| seen.insert(p.clone()));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::paths;

    /// 测试里把 `<dir>` 当作数据根目录
    fn settings_path(dir: &Path) -> PathBuf {
        paths::note_settings_path(dir)
    }

    #[test]
    fn settings_roundtrip() {
        let dir = std::env::temp_dir().join("huajian_settings_test");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();

        // 缺失时返回默认值
        let s = load(&settings_path(&dir));
        assert_eq!(s.theme, "warm-paper");
        assert!(!s.dark);
        assert_eq!(s.sidebar_width, 300);
        assert_eq!(s.width_mode(), WIDTH_MODE_LEFT75, "默认应为靠左 75%");
        assert!(s.boxes.is_empty());

        // 保存并重新读取
        let mut s2 = AppSettings::default();
        s2.theme = "ink".into();
        s2.dark = true;
        s2.sidebar_width = 420;
        s2.width_mode = Some(WIDTH_MODE_FULL.into());
        s2.boxes = vec!["/a/one.hxl".into(), "/b/two.hxl".into()];
        save(&settings_path(&dir), &s2).unwrap();

        let s3 = load(&settings_path(&dir));
        assert_eq!(s3.theme, "ink");
        assert!(s3.dark);
        assert_eq!(s3.sidebar_width, 420);
        assert_eq!(s3.width_mode(), WIDTH_MODE_FULL);
        assert_eq!(s3.boxes, vec!["/a/one.hxl", "/b/two.hxl"]);

        // 落在 花笺/settings.json 里
        assert!(paths::note_settings_path(&dir).exists());

        let _ = fs::remove_dir_all(&dir);
    }

    /// 旧版 settings.json 里的未知字段必须能读，多余字段直接忽略
    #[test]
    fn legacy_settings_with_unknown_field() {
        let dir = std::env::temp_dir().join("huajian_settings_legacy_test");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(paths::note_dir(&dir)).unwrap();

        fs::write(
            settings_path(&dir),
            br#"{"theme":"bamboo","dark":true,"sidebar_width":360,"boxes":["/x.hxl"],
                 "unknown_field":{"mode":"forward","focus_minutes":50}}"#,
        )
        .unwrap();

        let s = load(&settings_path(&dir));
        assert_eq!(s.theme, "bamboo");
        assert!(s.dark);
        assert_eq!(s.sidebar_width, 360);
        assert_eq!(s.boxes, vec!["/x.hxl"]);

        // 保存后不再写出未知字段
        save(&settings_path(&dir), &s).unwrap();
        let raw = fs::read_to_string(settings_path(&dir)).unwrap();
        assert!(!raw.contains("unknown_field"), "{raw}");

        let _ = fs::remove_dir_all(&dir);
    }

    /// 全新配置（既无 width_mode 也无 full_width）→ 靠左 75%
    #[test]
    fn legacy_settings_without_width_mode() {
        let dir = std::env::temp_dir().join("huajian_settings_legacy_width_test");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(paths::note_dir(&dir)).unwrap();

        fs::write(
            settings_path(&dir),
            br#"{"theme":"bamboo","dark":true,"sidebar_width":360,"boxes":["/x.hxl"]}"#,
        )
        .unwrap();

        let s = load(&settings_path(&dir));
        assert_eq!(s.width_mode(), WIDTH_MODE_LEFT75, "缺字段时应用新默认靠左 75%");

        let _ = fs::remove_dir_all(&dir);
    }

    /// 老配置里显式选过铺满/专注阅读的，升级后要尊重原选择
    #[test]
    fn legacy_full_width_migrates_to_mode() {
        let dir = std::env::temp_dir().join("huajian_settings_migrate_test");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(paths::note_dir(&dir)).unwrap();

        // full_width: true → 铺满
        fs::write(settings_path(&dir), br#"{"full_width":true}"#).unwrap();
        assert_eq!(load(&settings_path(&dir)).width_mode(), WIDTH_MODE_FULL);

        // full_width: false（旧的「专注阅读」档）→ 模式已删除，回落到靠左 75%
        fs::write(settings_path(&dir), br#"{"full_width":false}"#).unwrap();
        assert_eq!(load(&settings_path(&dir)).width_mode(), WIDTH_MODE_LEFT75);

        // 老配置里已保存的 narrow 同样回落到靠左 75%
        fs::write(settings_path(&dir), br#"{"width_mode":"narrow"}"#).unwrap();
        assert_eq!(load(&settings_path(&dir)).width_mode(), WIDTH_MODE_LEFT75);

        // 已写 width_mode 的优先，不受遗留 full_width 影响
        fs::write(
            settings_path(&dir),
            br#"{"width_mode":"left75","full_width":true}"#,
        )
        .unwrap();
        assert_eq!(load(&settings_path(&dir)).width_mode(), WIDTH_MODE_LEFT75);

        // 未知模式回落到默认
        fs::write(settings_path(&dir), br#"{"width_mode":"wat"}"#).unwrap();
        assert_eq!(load(&settings_path(&dir)).width_mode(), WIDTH_MODE_LEFT75);

        let _ = fs::remove_dir_all(&dir);
    }

    /// 字数统计规则：老配置缺字段或写了未知值都回落到默认，选过的值能读回来
    #[test]
    fn word_count_rule_defaults_and_roundtrips() {
        let dir = std::env::temp_dir().join("huajian_settings_word_count_test");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(paths::note_dir(&dir)).unwrap();

        fs::write(settings_path(&dir), br#"{"theme":"bamboo"}"#).unwrap();
        assert_eq!(load(&settings_path(&dir)).word_count_rule, WORD_COUNT_CHAR);

        fs::write(settings_path(&dir), br#"{"word_count_rule":"wat"}"#).unwrap();
        assert_eq!(load(&settings_path(&dir)).word_count_rule, WORD_COUNT_CHAR);

        let mut s = AppSettings::default();
        s.word_count_rule = WORD_COUNT_WORD2.into();
        save(&settings_path(&dir), &s).unwrap();
        assert_eq!(load(&settings_path(&dir)).word_count_rule, WORD_COUNT_WORD2);

        let _ = fs::remove_dir_all(&dir);
    }

    /// 保存时不再写出旧字段 full_width
    #[test]
    fn save_drops_legacy_full_width() {
        let dir = std::env::temp_dir().join("huajian_settings_drop_test");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(paths::note_dir(&dir)).unwrap();

        save(&settings_path(&dir), &AppSettings::default()).unwrap();
        let raw = fs::read_to_string(settings_path(&dir)).unwrap();
        assert!(!raw.contains("full_width"), "不应再写出 full_width: {raw}");
        assert!(raw.contains("width_mode"));

        let _ = fs::remove_dir_all(&dir);
    }

    /// 保存到还存在的多级目录时自动建目录
    #[test]
    fn save_creates_parent_directory() {
        let dir = std::env::temp_dir().join("huajian_settings_mkdir_test");
        let _ = fs::remove_dir_all(&dir);

        save(&settings_path(&dir), &AppSettings::default()).unwrap();
        assert!(paths::note_settings_path(&dir).exists());

        let _ = fs::remove_dir_all(&dir);
    }

    /// 花匣改名：旧路径原位替换为新路径，顺序不变，重复项被去掉
    #[test]
    fn replace_box_path_keeps_order_and_dedupes() {
        let mut list = vec![
            "/a.hxl".to_string(),
            "/b.hxl".to_string(),
            "/c.hxl".to_string(),
        ];
        replace_box_path(&mut list, "/b.hxl", "/B.hxl");
        assert_eq!(list, vec!["/a.hxl", "/B.hxl", "/c.hxl"]);

        // 替换后与已有条目重名 → 只保留第一个，顺序仍不乱
        let mut dup = vec![
            "/a.hxl".to_string(),
            "/b.hxl".to_string(),
            "/c.hxl".to_string(),
        ];
        replace_box_path(&mut dup, "/c.hxl", "/a.hxl");
        assert_eq!(dup, vec!["/a.hxl", "/b.hxl"]);

        // 旧路径不在列表里：只去重，不改内容顺序
        let mut missing = vec!["/a.hxl".to_string(), "/a.hxl".to_string(), "/b.hxl".to_string()];
        replace_box_path(&mut missing, "/nope.hxl", "/new.hxl");
        assert_eq!(missing, vec!["/a.hxl", "/b.hxl"]);
    }

    /// 设置文件解析失败必须给出提示并归档原文件：静默回落默认会让花匣列表无声清空，
    /// 下一次保存还会把原文件覆盖掉
    #[test]
    fn broken_settings_emit_notice_and_archive_original() {
        let dir = std::env::temp_dir().join("huajian_settings_broken_test");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(paths::note_dir(&dir)).unwrap();
        let p = settings_path(&dir);
        // 合法 JSON 但字段类型不符：#[serde(default)] 只兜「字段缺失」，不兜类型错误
        fs::write(
            &p,
            r#"{"theme":"bamboo","sidebar_width":"三百","boxes":["/x.hxl"]}"#,
        )
        .unwrap();

        let (s, notice) = load_with_notice(&p);
        let notice = notice.expect("解析失败必须给出提示");
        assert!(notice.contains("解析失败"), "{notice}");
        assert_eq!(s.theme, "warm-paper", "回落默认");
        assert!(s.boxes.is_empty());
        assert!(!p.exists(), "损坏的原文件应被改名归档");

        let archived: Vec<String> = fs::read_dir(paths::note_dir(&dir))
            .unwrap()
            .filter_map(|e| e.ok())
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .filter(|n| n.starts_with("settings.json.broken-"))
            .collect();
        assert_eq!(archived.len(), 1, "应有一个归档文件: {archived:?}");
        let _ = fs::remove_dir_all(&dir);
    }

    /// 正常的设置文件不产生任何提示
    #[test]
    fn healthy_settings_emit_no_notice() {
        let dir = std::env::temp_dir().join("huajian_settings_notice_ok_test");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(paths::note_dir(&dir)).unwrap();
        let p = settings_path(&dir);

        // 文件不存在：默认设置，无提示
        assert!(load_with_notice(&p).1.is_none());
        save(&p, &AppSettings::default()).unwrap();
        // 文件正常：无提示
        assert!(load_with_notice(&p).1.is_none());
        let _ = fs::remove_dir_all(&dir);
    }
}