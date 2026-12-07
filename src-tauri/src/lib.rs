mod mock;
mod prescript;
mod markdown;
mod export;
mod objects;
mod history;
mod import;
mod update;
mod request;
mod net;
mod tray;
mod demo;
mod sync_server;

// ---------- 应用数据目录（统一收纳在 .api-manager 下） ----------
/// 应用数据根目录（对象 / Mock / 历史 / 版本 / 生成日志 / 示例）
pub const DATA_DIR: &str = ".api-manager";
pub const VERSION_DATA_DIR: &str = ".api-manager/version";
pub const OBJECT_VERSION_DATA_DIR: &str = ".api-manager/object_version";
pub const OBJECT_DATA_DIR: &str = ".api-manager/object";
pub const MOCK_DATA_DIR: &str = ".api-manager/mock";
pub const HISTORY_DATA_DIR: &str = ".api-manager/history";
pub const GEN_LOG_DATA_DIR: &str = ".api-manager/gen_log";
pub const EXAMPLES_DATA_DIR: &str = ".api-manager/examples";

// 供 invoke_handler 与 tests（use super::*）引用的跨模块命令/函数
#[allow(unused_imports)]
use crate::export::*;
#[allow(unused_imports)]
use crate::history::*;
#[allow(unused_imports)]
use crate::import::*;
#[allow(unused_imports)]
use crate::markdown::*;
#[allow(unused_imports)]
use crate::mock::*;
#[allow(unused_imports)]
use crate::prescript::*;
#[allow(unused_imports)]
use crate::objects::*;
#[allow(unused_imports)]
use crate::request::*;
#[allow(unused_imports)]
use crate::net::*;
#[allow(unused_imports)]
use crate::tray::*;
#[allow(unused_imports)]
use crate::update::*;

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use tauri::{AppHandle, Emitter, Manager, State};

pub const INFO_FILE: &str = "__info.json";
pub const ENV_FILE: &str = "__envs.json";

// ==================== 状态 ====================

#[derive(Default)]
pub struct WorkspaceState {
    pub root: Mutex<Option<PathBuf>>,
}

#[derive(Default)]
pub struct MockRunState {
    pub running: Mutex<bool>,
    pub addr: Mutex<Option<String>>,
    pub port: Mutex<Option<u16>>,
    pub route_count: Mutex<usize>,
    pub abort: Mutex<Option<tokio::task::AbortHandle>>,
    pub routes: Mutex<Option<std::sync::Arc<std::sync::RwLock<Vec<crate::mock::MockRoute>>>>>,
    /// 当前生效的全局环境变量（供 reload 时热更新）
    pub envs: Mutex<Option<std::sync::Arc<std::sync::RwLock<HashMap<String, String>>>>>,
    /// 当前工作区根目录（切换工作区后 reload 时同步更新，自定义占位符从这里读取）
    pub root: Mutex<Option<std::sync::Arc<std::sync::RwLock<PathBuf>>>>,
    /// 自定义占位符缓存（start / reload / 保存或删除占位符时刷新，请求处理时不再读盘）
    pub customs: Mutex<Option<std::sync::Arc<std::sync::RwLock<Vec<crate::mock::CustomMock>>>>>,
}

/// 系统托盘相关状态
pub struct TrayState {
    /// 托盘菜单中“启动/停止 Mock”菜单项，用于动态更新文字
    pub mock_item: Mutex<Option<tauri::menu::IconMenuItem<tauri::Wry>>>,
    /// 托盘菜单中“环境变量”菜单项，显示当前环境名，点击可打开编辑器
    pub env_item: Mutex<Option<tauri::menu::IconMenuItem<tauri::Wry>>>,
    /// 显示窗口菜单项（语言切换时更新文字）
    pub show_item: Mutex<Option<tauri::menu::IconMenuItem<tauri::Wry>>>,
    /// GitHub 仓库菜单项
    pub github_item: Mutex<Option<tauri::menu::IconMenuItem<tauri::Wry>>>,
    /// 提交 Issue 菜单项
    pub issue_item: Mutex<Option<tauri::menu::IconMenuItem<tauri::Wry>>>,
    /// 退出菜单项
    pub quit_item: Mutex<Option<tauri::menu::IconMenuItem<tauri::Wry>>>,
    /// 语言子菜单（单行入口，展开后勾选简体中文 / 繁體中文 / English）
    pub lang_submenu: Mutex<Option<tauri::menu::Submenu<tauri::Wry>>>,
    /// 语言子菜单项（CheckMenuItem，勾选态表示当前语言）
    pub lang_zh_item: Mutex<Option<tauri::menu::CheckMenuItem<tauri::Wry>>>,
    pub lang_tw_item: Mutex<Option<tauri::menu::CheckMenuItem<tauri::Wry>>>,
    pub lang_en_item: Mutex<Option<tauri::menu::CheckMenuItem<tauri::Wry>>>,
    /// 显示模式子菜单（展开后勾选深色 / 浅色 / 跟随系统）
    pub theme_submenu: Mutex<Option<tauri::menu::Submenu<tauri::Wry>>>,
    /// 显示模式子菜单项（CheckMenuItem，勾选态表示当前模式）
    pub theme_dark_item: Mutex<Option<tauri::menu::CheckMenuItem<tauri::Wry>>>,
    pub theme_light_item: Mutex<Option<tauri::menu::CheckMenuItem<tauri::Wry>>>,
    pub theme_system_item: Mutex<Option<tauri::menu::CheckMenuItem<tauri::Wry>>>,
    /// 「检查更新」菜单项，发现新版本后文字改为「发现新版本 vX.Y.Z」
    pub update_item: Mutex<Option<tauri::menu::IconMenuItem<tauri::Wry>>>,
    /// 最近一次发现的最新版本号（Some 时点击「检查更新」直接打开发布页）
    pub latest_version: Mutex<Option<String>>,
    /// 是否正在退出（退出时不拦截窗口关闭）
    pub exiting: AtomicBool,
}

// ==================== 数据结构 ====================

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InfoJson {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(default)]
    pub description: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub base_url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mock_port: Option<u16>,
    #[serde(default)]
    pub collapsed: Option<bool>,
    /// 标记该分组是否已废弃
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub deprecated: Option<bool>,
    /// 最近一次选中的接口（相对工作区根目录的路径），重开工作区时默认选中它
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub selected_api: Option<String>,
    /// 收藏的接口 uuid 列表（按显示顺序，仅保存在工作区根目录 __info.json）
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub favorites: Vec<String>,
    /// 子分组顺序（目录名，按显示顺序；不在列表中的排末尾）
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub dirs: Vec<String>,
    /// 子接口顺序（接口文件名，如 xxx.json；不在列表中的排末尾）
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub apis: Vec<String>,
}

fn default_method() -> String {
    "GET".into()
}
fn default_true() -> bool {
    true
}
fn default_status() -> u16 {
    200
}
fn default_body_mode() -> String {
    "none".into()
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct KeyValue {
    pub key: String,
    pub value: String,
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default)]
    pub description: String,
    /// 是否文件字段（表单上传用，value 为文件路径）
    #[serde(default)]
    pub is_file: bool,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BodyData {
    #[serde(default = "default_body_mode")]
    pub mode: String,
    #[serde(default)]
    pub raw: String,
    #[serde(default)]
    pub form: Vec<KeyValue>,
    /// 二进制模式：本地文件路径（发送时读取文件字节）
    #[serde(default)]
    pub binary_path: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MockConfig {
    #[serde(default)]
    pub enabled: bool,
    #[serde(default = "default_status")]
    pub status: u16,
    #[serde(default)]
    pub headers: Vec<KeyValue>,
    #[serde(default)]
    pub delay: u64,
    #[serde(default)]
    pub body: String,
}

impl Default for MockConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            status: 200,
            headers: vec![],
            delay: 0,
            body: String::new(),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ApiFile {
    /// 接口唯一标识（用于版本管理等），旧文件无此字段时自动生成
    #[serde(default)]
    pub uuid: String,
    #[serde(default)]
    pub name: String,
    #[serde(default = "default_method")]
    pub method: String,
    #[serde(default)]
    pub path: String,
    #[serde(default)]
    pub url: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub headers: Vec<KeyValue>,
    #[serde(default)]
    pub query: Vec<KeyValue>,
    #[serde(default)]
    pub params: Vec<KeyValue>,
    #[serde(default)]
    pub body: BodyData,
    #[serde(default)]
    pub mock: MockConfig,
    /// HTTP 接口前置脚本（发送请求前执行的 JS，可读写全局变量 / 计算签名）
    #[serde(default)]
    pub prescript: String,
    #[serde(default)]
    pub examples: Vec<Value>,
    /// 响应页签条目：返回成功 / 返回失败 / 自定义错误返回（名称、状态码、示例体）
    #[serde(default)]
    pub responses: Vec<ResponseItem>,
    /// 入参文档：请求参数的补充说明（类型 / 说明），按 source+key 关联到请求配置
    #[serde(default)]
    pub doc_params: Vec<DocParam>,
    /// 是否已标记废弃
    #[serde(default)]
    pub deprecated: bool,
    /// 接口协议：http / webhook / websocket / socketio / graphql / webdav / mcp / tcp / udp
    #[serde(default = "default_protocol")]
    pub protocol: String,
    /// 封包字段定义（TCP / UDP 接口使用）
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pack: Vec<PacketField>,
    /// 解包字段定义（TCP / UDP 接口使用）
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub unpack: Vec<PacketField>,
    /// TCP / UDP 连接配置（ip:port）
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub net: Option<NetConfig>,
    /// MQ（消息队列）连接与消费配置
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mq: Option<MqConfig>,
    /// 来源标识：IDE 插件同步时写入（如 com.foo.UserController#getUser），重复同步时据此匹配接口
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub source: String,
}

/// 报文字段类型：fixed=固定值 / var=变量 / varlen=不定长变量
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PacketField {
    /// 字段英文标识
    #[serde(default)]
    pub key: String,
    /// 类型：fixed / var / varlen
    #[serde(default = "default_packet_kind")]
    pub kind: String,
    /// 位数（占几个字节）；不定长变量忽略此值，长度由 len_from 指向的字段决定
    #[serde(default)]
    pub bytes: u32,
    /// 值：0x 前缀按 hex 解析，否则按 UTF-8 文本编码
    #[serde(default)]
    pub value: String,
    /// 描述
    #[serde(default)]
    pub description: String,
    /// 不定长变量：长度取自第几个字段（0 基下标），缺省表示取前一个字段
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub len_from: Option<usize>,
}

pub(crate) fn default_packet_kind() -> String {
    "fixed".to_string()
}

/// TCP / UDP 连接配置
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NetConfig {
    #[serde(default)]
    pub host: String,
    #[serde(default)]
    pub port: u16,
    /// 超时（毫秒），缺省 3000
    #[serde(default)]
    pub timeout_ms: u64,
}

/// MQ（消息队列）连接配置
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MqConfig {
    /// 消息队列类型：kafka / rabbitmq / rocketmq / activemq / zeromq / pulsar / nats / mqtt / emqx / hivemq / mosquitto / nanomq / vernemq
    #[serde(default = "default_mq_kind", rename = "type")]
    pub kind: String,
    #[serde(default)]
    pub host: String,
    #[serde(default)]
    pub port: u16,
    /// 主题 / 队列名称
    #[serde(default)]
    pub topic: String,
    /// 消费组（消费者分组）
    #[serde(default)]
    pub group: String,
    /// 消费起始位置：earliest（最早）/ latest（最新）
    #[serde(default = "default_mq_offset")]
    pub offset: String,
    /// 单次消费最多拉取的消息条数
    #[serde(default)]
    pub max_messages: u32,
    /// 超时（毫秒），缺省 3000
    #[serde(default)]
    pub timeout_ms: u64,
}

pub(crate) fn default_mq_kind() -> String {
    "kafka".to_string()
}

fn default_mq_offset() -> String {
    "latest".to_string()
}

impl Default for MqConfig {
    fn default() -> Self {
        Self {
            kind: default_mq_kind(),
            host: "127.0.0.1".into(),
            port: 9092,
            topic: String::new(),
            group: String::new(),
            offset: default_mq_offset(),
            max_messages: 1,
            timeout_ms: 3000,
        }
    }
}

/// TCP / UDP 发送结果（含封包 / 解包所需的原始字节）
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NetResult {
    pub ok: bool,
    /// 接收到的字节（hex，空格分隔）
    pub hex: String,
    /// 接收到的字节（UTF-8 文本，不可打印字符以 . 代替）
    pub text: String,
    /// 接收字节数
    pub size: usize,
    /// 发送的字节（hex，空格分隔）
    pub sent_hex: String,
    /// 发送字节数
    pub sent_size: usize,
    pub time_ms: u64,
    /// UDP 对端地址
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

pub(crate) fn default_protocol() -> String {
    "http".to_string()
}

/// MCP 新建接口时预置的 initialize 请求体（JSON-RPC 2.0 over Streamable HTTP）
const MCP_INIT_BODY: &str = r#"{
  "jsonrpc": "2.0",
  "id": 1,
  "method": "initialize",
  "params": {
    "protocolVersion": "2025-06-18",
    "capabilities": {},
    "clientInfo": { "name": "api-manager", "version": "1.0.0" }
  }
}"#;

/// 把子项追加到父目录 __info.json 的顺序列表（新建时调用）
pub(crate) fn info_append_child(dir: &Path, name: &str, is_dir: bool) {
    let mut info = read_info_file(dir);
    let list = if is_dir { &mut info.dirs } else { &mut info.apis };
    if !list.iter().any(|x| x == name) {
        list.push(name.to_string());
        let _ = write_pretty(&dir.join(INFO_FILE), &info);
    }
}

/// 从父目录 __info.json 的顺序列表中移除子项（移动 / 删除时调用）
fn info_remove_child(dir: &Path, name: &str, is_dir: bool) {
    let mut info = read_info_file(dir);
    let list = if is_dir { &mut info.dirs } else { &mut info.apis };
    let before = list.len();
    list.retain(|x| x != name);
    if list.len() != before {
        let _ = write_pretty(&dir.join(INFO_FILE), &info);
    }
}

/// 把子项名称从顺序列表中替换为新名（重命名时调用，目标父目录 = dir）
fn info_rename_child(dir: &Path, old_name: &str, new_name: &str, is_dir: bool) {
    let mut info = read_info_file(dir);
    let list = if is_dir { &mut info.dirs } else { &mut info.apis };
    let mut changed = false;
    for x in list.iter_mut() {
        if x == old_name {
            *x = new_name.to_string();
            changed = true;
        }
    }
    if changed {
        let _ = write_pretty(&dir.join(INFO_FILE), &info);
    }
}

/// 默认全局快捷键（与前端 src/utils/shortcuts.ts 的 DEFAULT_SHORTCUTS 保持一致）
fn default_shortcuts() -> HashMap<String, String> {
    [
        ("viewApi", "ctrl+a"),
        ("viewObjects", "ctrl+o"),
        ("viewHistory", "ctrl+h"),
        ("viewGenlogs", "ctrl+g"),
        ("viewFavorites", "ctrl+f"),
        ("openExport", "ctrl+e"),
        ("openImport", "ctrl+i"),
        ("openSettings", "ctrl+s"),
        ("openEnv", "ctrl+m"),
    ]
    .into_iter()
    .map(|(k, v)| (k.to_string(), v.to_string()))
    .collect()
}

fn default_folder_state() -> String {
    "expanded".to_string()
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct ResponseItem {
    pub id: String,
    /// 返回名称（返回成功 / 返回失败 / 自定义名称）
    pub name: String,
    /// HTTP 状态码，0 表示未填写
    pub status: u16,
    pub content_type: String,
    /// 响应体示例（JSON / XML / 文本）
    pub body: String,
}

impl Default for ResponseItem {
    fn default() -> Self {
        Self {
            id: String::new(),
            name: String::new(),
            status: 0,
            content_type: "application/json".to_string(),
            body: String::new(),
        }
    }
}

/// 新建接口的默认返回条目（返回成功 + 返回失败）
pub(crate) fn default_responses() -> Vec<ResponseItem> {
    vec![
        ResponseItem {
            id: uuid::Uuid::new_v4().to_string(),
            name: "返回成功".into(),
            status: 200,
            content_type: "application/json".into(),
            body: "{\n  \"code\": 0,\n  \"message\": \"success\"\n}".into(),
        },
        ResponseItem {
            id: uuid::Uuid::new_v4().to_string(),
            name: "返回失败".into(),
            status: 400,
            content_type: "application/json".into(),
            body: "{\n  \"code\": 1,\n  \"message\": \"error\"\n}".into(),
        },
    ]
}

/// 旧文件兼容：无 responses 字段时按旧数据补全默认返回
/// 返回成功取 mock.body（合法 JSON 时），返回失败由 resp_fail 文档条目生成示例；
/// 同时把 docParams 的 resp_success / resp_fail 重键到对应条目 id
pub(crate) fn ensure_responses(api: &mut ApiFile) {
    if !api.responses.is_empty() {
        return;
    }
    let success_id = uuid::Uuid::new_v4().to_string();
    let fail_id = uuid::Uuid::new_v4().to_string();
    let success_body = if serde_json::from_str::<Value>(&api.mock.body).is_ok() {
        api.mock.body.clone()
    } else {
        String::new()
    };
    let fail_docs: Vec<DocParam> = api
        .doc_params
        .iter()
        .filter(|d| d.source == "resp_fail")
        .cloned()
        .collect();
    let mut flat: Vec<(String, String, String)> = Vec::new();
    for d in &fail_docs {
        crate::markdown::flatten_doc(d, "", &mut flat);
    }
    let fail_body = if flat.is_empty() {
        String::new()
    } else {
        crate::markdown::sample_json_from_rows(&flat)
    };
    api.responses = vec![
        ResponseItem {
            id: success_id.clone(),
            name: "返回成功".into(),
            status: 200,
            content_type: "application/json".into(),
            body: success_body,
        },
        ResponseItem {
            id: fail_id.clone(),
            name: "返回失败".into(),
            status: 400,
            content_type: "application/json".into(),
            body: fail_body,
        },
    ];
    for d in &mut api.doc_params {
        if d.source == "resp_success" {
            d.source = format!("resp:{success_id}");
        } else if d.source == "resp_fail" {
            d.source = format!("resp:{fail_id}");
        }
    }
}

/// 入参/出参文档条目：位置（header / query / path / body / resp_success / resp_fail）
/// + 参数名 + 类型 + 说明；List 可带元素类型，Object 可带对象名称与下级字段（树状）
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct DocParam {
    pub source: String,
    pub key: String,
    pub r#type: String,
    pub description: String,
    /// List 类型的元素类型
    #[serde(default)]
    pub item_type: String,
    /// Object 类型的对象名称
    #[serde(default)]
    pub object_name: String,
    /// 下级字段（树状，递归）
    #[serde(default)]
    pub children: Vec<DocParam>,
}

impl Default for DocParam {
    fn default() -> Self {
        Self {
            source: String::new(),
            key: String::new(),
            r#type: String::new(),
            description: String::new(),
            item_type: String::new(),
            object_name: String::new(),
            children: vec![],
        }
    }
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TreeNode {
    pub kind: String, // "folder" | "api"
    pub name: String,
    pub path: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub method: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub endpoint: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mock_enabled: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub collapsed: Option<bool>,
    /// 该分组下接口总数（含子分组），前端用于显示数量角标
    #[serde(skip_serializing_if = "Option::is_none")]
    pub api_count: Option<u32>,
    /// 是否已标记废弃（分组无此字段，接口对应其文件中的 deprecated 字段）
    #[serde(skip_serializing_if = "Option::is_none")]
    pub deprecated: Option<bool>,
    /// 接口协议：http / websocket（分组无此字段）
    #[serde(skip_serializing_if = "Option::is_none")]
    pub protocol: Option<String>,
    /// 接口 uuid（仅接口节点有，用于收藏等按 uuid 关联的场景）
    #[serde(skip_serializing_if = "Option::is_none")]
    pub uuid: Option<String>,
    /// MQ 接口的消息队列类型（kafka / rabbitmq / rocketmq / activemq / zeromq / pulsar / nats / mqtt / emqx / hivemq / mosquitto / nanomq / vernemq，仅 MQ 接口有）
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mq_type: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub children: Option<Vec<TreeNode>>,
}

/// 版本文件信息（.version/<uuid>/<名称>.<n>.json）
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VersionInfo {
    pub version: u32,
    pub name: String,
    pub path: String,
    /// 文件修改时间（Unix 秒）
    pub modified: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub method: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub endpoint: Option<String>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HttpRequestData {
    pub method: String,
    pub url: String,
    #[serde(default)]
    pub headers: Vec<KeyValue>,
    #[serde(default)]
    pub body: Option<String>,
    /// 二进制模式：本地文件路径，存在时按原始字节发送
    #[serde(default)]
    pub body_file: Option<String>,
    /// 表单字段（含文件字段 isFile=true，值为文件路径），存在时按 multipart/form-data 发送
    #[serde(default)]
    pub form: Option<Vec<KeyValue>>,
    #[serde(default = "default_timeout")]
    pub timeout_ms: u64,
}

fn default_timeout() -> u64 {
    30000
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HttpResult {
    pub ok: bool,
    pub status: u16,
    pub status_text: String,
    pub headers: Vec<(String, String)>,
    pub body: String,
    pub time_ms: u64,
    pub size: usize,
    pub url: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MockStatus {
    pub running: bool,
    pub url: Option<String>,
    pub port: Option<u16>,
    pub route_count: usize,
}

// ==================== 环境变量（全局） ====================

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EnvVariable {
    pub key: String,
    pub value: String,
    #[serde(default)]
    pub default_value: String,
    #[serde(default)]
    pub description: String,
    #[serde(default = "default_true")]
    pub enabled: bool,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[serde(default)]
pub struct Environment {
    pub name: String,
    pub variables: Vec<EnvVariable>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[serde(default)]
pub struct EnvStore {
    pub active: String,
    pub environments: Vec<Environment>,
}

/// 从工作区读取环境配置（不存在则返回空）
fn read_env_file(dir: &Path) -> EnvStore {
    let p = dir.join(ENV_FILE);
    fs::read_to_string(&p)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

/// 取当前激活环境的所有已启用变量 -> HashMap
pub fn read_env_map(root: &Path) -> HashMap<String, String> {
    let store = read_env_file(root);
    let active = store.active.clone();
    store
        .environments
        .into_iter()
        .find(|e| e.name == active)
        .map(|e| {
            e.variables
                .into_iter()
                .filter(|v| v.enabled && !v.key.trim().is_empty())
                .map(|v| {
                    let val = if v.value.trim().is_empty() {
                        v.default_value
                    } else {
                        v.value
                    };
                    (v.key.trim().to_string(), val)
                })
                .collect()
        })
        .unwrap_or_default()
}

// ==================== 工具 ====================

fn read_info_file(dir: &Path) -> InfoJson {
    let p = dir.join(INFO_FILE);
    fs::read_to_string(&p)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

/// 是否为真实目录（不跟随符号链接）。遍历工作区时用它代替 `Path::is_dir`：
/// 指向目录的符号链接（如 `loop -> .`、`x -> /`）会导致无限递归栈溢出或遍历整个磁盘
pub(crate) fn is_real_dir(p: &Path) -> bool {
    fs::symlink_metadata(p).map(|m| m.is_dir()).unwrap_or(false)
}

fn write_pretty(path: &Path, value: &impl Serialize) -> Result<(), String> {
    let json = serde_json::to_string_pretty(value).map_err(|e| format!("序列化失败: {e}"))?;
    guard_metadata_overwrite(path)?;
    write_atomic(path, (json + "\n").as_bytes())
}

/// `__info.json` / `__envs.json` 是「读出 → 修改 → 写回」的元数据文件，读取失败时调用方拿到的是默认值。
/// 若磁盘上的文件存在、非空却不是合法 JSON（例如 git pull 留下冲突标记），写回会用默认值把
/// 名称、排序、收藏、环境变量等全部覆盖掉。此时拒绝写入，提示用户先修复文件。
fn guard_metadata_overwrite(path: &Path) -> Result<(), String> {
    let is_meta = path
        .file_name()
        .map(|n| n == INFO_FILE || n == ENV_FILE)
        .unwrap_or(false);
    if !is_meta {
        return Ok(());
    }
    let Ok(existing) = fs::read_to_string(path) else {
        return Ok(());
    };
    if existing.trim().is_empty() {
        return Ok(());
    }
    if let Err(e) = serde_json::from_str::<Value>(&existing) {
        return Err(format!(
            "{} 不是合法的 JSON（{e}），可能存在 Git 合并冲突。为避免覆盖原有内容，已取消写入，请先手动修复该文件",
            path.display()
        ));
    }
    Ok(())
}

/// 原子写入：先写同目录临时文件再 rename，写到一半崩溃 / 断电不会留下被截断的空文件
pub(crate) fn write_atomic(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let file_name = path
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .ok_or_else(|| format!("非法的文件路径: {}", path.display()))?;
    static SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let n = SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let tmp = path.with_file_name(format!(".{file_name}.{}-{n}.tmp", std::process::id()));
    fs::write(&tmp, bytes).map_err(|e| format!("写入失败: {e}"))?;
    fs::rename(&tmp, path).map_err(|e| {
        let _ = fs::remove_file(&tmp);
        format!("写入失败: {e}")
    })
}

/// 文件/目录名单段的最大字节数（多数文件系统上限 255，预留 ` (n)` 与 `.obj.json` 等后缀）
const MAX_FILENAME_BYTES: usize = 180;

/// 把任意名称转成安全的单段文件名：
/// - 路径分隔符与 Windows 非法字符 `\ / : * ? " < > |`、控制字符 → `_`
/// - 去掉首尾空白与结尾的 `.`（Windows 不允许）；开头的 `.` 换成 `_`
///   （杜绝 `.` / `..` 穿越，也避免生成被界面当成隐藏项跳过的文件）
/// - Windows 保留名（CON / NUL / COM1 …）前加 `_`
/// - 超长名称按字符边界截断
/// 结果可能为空串，由调用方决定默认名。
pub(crate) fn sanitize_filename(name: &str) -> String {
    let mut s: String = name
        .chars()
        .map(|c| if "\\/:*?\"<>|".contains(c) || c.is_control() { '_' } else { c })
        .collect();
    s = s.trim().trim_end_matches(['.', ' ']).to_string();
    if s.starts_with('.') {
        s = format!("_{}", &s[1..]);
    }
    let stem = s.split('.').next().unwrap_or("").to_ascii_uppercase();
    let reserved = matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || ((stem.starts_with("COM") || stem.starts_with("LPT"))
            && stem.len() == 4
            && stem.as_bytes()[3].is_ascii_digit());
    if reserved {
        s = format!("_{s}");
    }
    if s.len() > MAX_FILENAME_BYTES {
        let mut end = MAX_FILENAME_BYTES;
        while !s.is_char_boundary(end) {
            end -= 1;
        }
        s.truncate(end);
        s = s.trim_end_matches(['.', ' ']).to_string();
    }
    s
}

/// 生成不冲突的文件路径：xxx.json / xxx (2).json ...
/// base 会经 sanitize_filename 处理，保证结果一定是 dir 的直接子项（不会穿越到 dir 之外）。
fn unique_path(dir: &Path, base: &str, ext: &str) -> PathBuf {
    let base = sanitize_filename(base);
    let base = if base.is_empty() { "未命名".to_string() } else { base };
    let mut candidate = dir.join(format!("{base}{ext}"));
    let mut i = 2;
    while candidate.exists() {
        candidate = dir.join(format!("{base} ({i}){ext}"));
        i += 1;
    }
    candidate
}

fn build_folder_node(dir: &Path) -> Result<TreeNode, String> {
    let info = read_info_file(dir);
    let dir_name = dir
        .file_name()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| dir.to_string_lossy().to_string());

    let mut folders: Vec<(String, TreeNode)> = Vec::new();
    let mut apis: Vec<(String, TreeNode)> = Vec::new();

    for entry in fs::read_dir(dir).map_err(|e| format!("读取目录失败: {e}"))? {
        let entry = entry.map_err(|e| e.to_string())?;
        let path = entry.path();
        let file_name = entry.file_name().to_string_lossy().to_string();
        if file_name.starts_with('.') {
            continue;
        }
        if crate::is_real_dir(&path) {
            if let Ok(node) = build_folder_node(&path) {
                folders.push((file_name.clone(), node));
            }
        } else if path.extension().map(|e| e == "json").unwrap_or(false)
            && file_name != INFO_FILE
            && file_name != ENV_FILE
        {
            let node = build_api_node(&path);
            apis.push((file_name.clone(), node));
        }
    }

    // 排序：分组按 __info.json 的 dirs、接口按 apis（不在列表中的排末尾，按名称）
    let rank = |list: &[String], name: &str| -> usize {
        list.iter().position(|x| x == name).unwrap_or(usize::MAX)
    };
    folders.sort_by(|a, b| rank(&info.dirs, &a.0).cmp(&rank(&info.dirs, &b.0)).then(a.1.name.cmp(&b.1.name)));
    apis.sort_by(|a, b| rank(&info.apis, &a.0).cmp(&rank(&info.apis, &b.0)).then(a.1.name.cmp(&b.1.name)));
    // 分组在前、接口在后
    let children = folders
        .into_iter()
        .map(|(_, n)| n)
        .chain(apis.into_iter().map(|(_, n)| n))
        .collect::<Vec<_>>();
    let mut api_count = children
        .iter()
        .map(|c| c.api_count.unwrap_or(0))
        .sum::<u32>();
    for c in &children {
        if c.kind == "api" {
            api_count += 1;
        }
    }

    Ok(TreeNode {
        kind: "folder".into(),
        name: info.name.clone().unwrap_or(dir_name),
        path: dir.to_string_lossy().to_string(),
        method: None,
        endpoint: None,
        mock_enabled: None,
        description: Some(info.description),
        collapsed: info.collapsed,
        deprecated: info.deprecated,
        protocol: None,
        uuid: None,
        mq_type: None,
        api_count: Some(api_count),
        children: Some(children),
    })
}

// ---------- 接口树：接口文件的轻量解析 ----------
//
// read_tree 只需要接口文件里少数几个字段。用只含这些字段的结构体解析，
// 其余字段（请求体、响应示例、mock 规则等）由 serde 直接跳过、不分配内存。
// 字段取值语义与 `serde_json::Value` 的 `as_str` / `as_bool` / `as_u64` 完全一致：
// 类型不符时视为缺失（而不是让整个文件解析失败）。

/// 宽松标量：只保留字符串 / 布尔 / 非负整数，其它类型（含 null、数组、对象、负数、小数）视为缺失
#[derive(Default)]
enum LooseScalar {
    Str(String),
    Bool(bool),
    U64(u64),
    #[default]
    Other,
}

impl LooseScalar {
    fn as_str(&self) -> Option<&str> {
        match self {
            LooseScalar::Str(s) => Some(s),
            _ => None,
        }
    }
    fn as_bool(&self) -> Option<bool> {
        match self {
            LooseScalar::Bool(b) => Some(*b),
            _ => None,
        }
    }
    fn as_u64(&self) -> Option<u64> {
        match self {
            LooseScalar::U64(n) => Some(*n),
            _ => None,
        }
    }
}

impl<'de> Deserialize<'de> for LooseScalar {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        use serde::de::{IgnoredAny, MapAccess, SeqAccess, Visitor};
        struct V;
        impl<'de> Visitor<'de> for V {
            type Value = LooseScalar;
            fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
                f.write_str("any JSON value")
            }
            fn visit_str<E>(self, v: &str) -> Result<LooseScalar, E> {
                Ok(LooseScalar::Str(v.to_string()))
            }
            fn visit_string<E>(self, v: String) -> Result<LooseScalar, E> {
                Ok(LooseScalar::Str(v))
            }
            fn visit_bool<E>(self, v: bool) -> Result<LooseScalar, E> {
                Ok(LooseScalar::Bool(v))
            }
            fn visit_u64<E>(self, v: u64) -> Result<LooseScalar, E> {
                Ok(LooseScalar::U64(v))
            }
            fn visit_i64<E>(self, v: i64) -> Result<LooseScalar, E> {
                Ok(u64::try_from(v).map(LooseScalar::U64).unwrap_or(LooseScalar::Other))
            }
            fn visit_f64<E>(self, _: f64) -> Result<LooseScalar, E> {
                Ok(LooseScalar::Other)
            }
            fn visit_unit<E>(self) -> Result<LooseScalar, E> {
                Ok(LooseScalar::Other)
            }
            fn visit_none<E>(self) -> Result<LooseScalar, E> {
                Ok(LooseScalar::Other)
            }
            fn visit_seq<A: SeqAccess<'de>>(self, seq: A) -> Result<LooseScalar, A::Error> {
                IgnoredAny.visit_seq(seq)?;
                Ok(LooseScalar::Other)
            }
            fn visit_map<A: MapAccess<'de>>(self, map: A) -> Result<LooseScalar, A::Error> {
                IgnoredAny.visit_map(map)?;
                Ok(LooseScalar::Other)
            }
        }
        d.deserialize_any(V)
    }
}

/// 宽松对象：是 JSON 对象时按 T 解析，其它类型视为缺失（对应 `v.get("x")` 后再 `.get(..)` 取不到值）
struct LooseObj<T>(Option<T>);

impl<T> Default for LooseObj<T> {
    fn default() -> Self {
        LooseObj(None)
    }
}

impl<'de, T: Deserialize<'de>> Deserialize<'de> for LooseObj<T> {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        use serde::de::{IgnoredAny, MapAccess, SeqAccess, Visitor};
        struct V<T>(std::marker::PhantomData<T>);
        impl<'de, T: Deserialize<'de>> Visitor<'de> for V<T> {
            type Value = LooseObj<T>;
            fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
                f.write_str("any JSON value")
            }
            fn visit_map<A: MapAccess<'de>>(self, map: A) -> Result<Self::Value, A::Error> {
                T::deserialize(serde::de::value::MapAccessDeserializer::new(map)).map(|t| LooseObj(Some(t)))
            }
            fn visit_seq<A: SeqAccess<'de>>(self, seq: A) -> Result<Self::Value, A::Error> {
                IgnoredAny.visit_seq(seq)?;
                Ok(LooseObj(None))
            }
            fn visit_str<E>(self, _: &str) -> Result<Self::Value, E> {
                Ok(LooseObj(None))
            }
            fn visit_bool<E>(self, _: bool) -> Result<Self::Value, E> {
                Ok(LooseObj(None))
            }
            fn visit_u64<E>(self, _: u64) -> Result<Self::Value, E> {
                Ok(LooseObj(None))
            }
            fn visit_i64<E>(self, _: i64) -> Result<Self::Value, E> {
                Ok(LooseObj(None))
            }
            fn visit_f64<E>(self, _: f64) -> Result<Self::Value, E> {
                Ok(LooseObj(None))
            }
            fn visit_unit<E>(self) -> Result<Self::Value, E> {
                Ok(LooseObj(None))
            }
            fn visit_none<E>(self) -> Result<Self::Value, E> {
                Ok(LooseObj(None))
            }
        }
        d.deserialize_any(V(std::marker::PhantomData))
    }
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct ApiNodeMockLite {
    enabled: LooseScalar,
}

/// net（TCP/UDP）与 mq 的地址部分；mq 额外有 type / topic
#[derive(Deserialize, Default)]
#[serde(default)]
struct ApiNodeEndpointLite {
    host: LooseScalar,
    port: LooseScalar,
    #[serde(rename = "type")]
    kind: LooseScalar,
    topic: LooseScalar,
}

/// 接口树节点只关心的接口文件字段
#[derive(Deserialize, Default)]
#[serde(default)]
struct ApiNodeLite {
    name: LooseScalar,
    method: LooseScalar,
    path: LooseScalar,
    mock: LooseObj<ApiNodeMockLite>,
    deprecated: LooseScalar,
    protocol: LooseScalar,
    uuid: LooseScalar,
    net: LooseObj<ApiNodeEndpointLite>,
    mq: LooseObj<ApiNodeEndpointLite>,
}

/// 解析接口文件中树节点所需的字段；JSON 非法时返回 None。
/// 键重复时直接解析会报错，此时退回 Value（后出现的键覆盖前面的），与原先按 Value 解析的结果一致。
fn parse_api_node_lite(content: &str) -> Option<ApiNodeLite> {
    serde_json::from_str::<ApiNodeLite>(content).ok().or_else(|| {
        let v = serde_json::from_str::<Value>(content).ok()?;
        serde_json::from_value::<ApiNodeLite>(v).ok()
    })
}

#[cfg(test)]
mod api_node_lite_tests {
    use super::*;

    fn node_of(json: &str) -> TreeNode {
        let dir = std::env::temp_dir().join(format!("api-node-lite-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&dir).unwrap();
        let p = dir.join("接口.json");
        fs::write(&p, json).unwrap();
        let n = build_api_node(&p);
        let _ = fs::remove_dir_all(&dir);
        n
    }

    #[test]
    fn lite_parse_matches_value_semantics() {
        // 类型不符的字段按缺失处理，不影响其它字段
        let n = node_of(r#"{"name":123,"method":"POST","path":["x"],"mock":{"enabled":"yes"},"deprecated":true,"uuid":"  u1 ","body":{"a":[1,2,{"b":null}]}}"#);
        assert_eq!(n.name, "接口");
        assert_eq!(n.method.as_deref(), Some("POST"));
        assert_eq!(n.endpoint, None);
        assert_eq!(n.mock_enabled, None);
        assert_eq!(n.deprecated, Some(true));
        assert_eq!(n.uuid.as_deref(), Some("u1"));
        // TCP：端口为负数 / 小数时视为缺失
        let n = node_of(r#"{"name":"t","method":"GET","protocol":"tcp","net":{"host":"10.0.0.1","port":-1}}"#);
        assert_eq!(n.method, None);
        assert_eq!(n.endpoint.as_deref(), Some("10.0.0.1"));
        let n = node_of(r#"{"protocol":"udp","net":{"port":9000}}"#);
        assert_eq!(n.endpoint.as_deref(), Some("127.0.0.1:9000"));
        let n = node_of(r#"{"protocol":"tcp","net":"bad"}"#);
        assert_eq!(n.endpoint.as_deref(), Some("127.0.0.1"));
        // MQ：type 为空串时默认 kafka；未填主题时展示 broker 地址
        let n = node_of(r#"{"protocol":"mq","mq":{"type":" ","host":"mq.local","port":9092,"topic":""}}"#);
        assert_eq!(n.mq_type.as_deref(), Some("kafka"));
        assert_eq!(n.endpoint.as_deref(), Some("mq.local:9092"));
        let n = node_of(r#"{"protocol":"mq","mq":{"type":"rabbitmq","topic":" orders "}}"#);
        assert_eq!(n.mq_type.as_deref(), Some("rabbitmq"));
        assert_eq!(n.endpoint.as_deref(), Some("orders"));
        // 重复键：后出现的覆盖前面的（与 Value 一致）
        let n = node_of(r#"{"name":"a","name":"b","mock":{"enabled":false,"enabled":true}}"#);
        assert_eq!(n.name, "b");
        assert_eq!(n.mock_enabled, Some(true));
        // 非法 JSON：全部回退默认
        let n = node_of("{bad");
        assert_eq!(n.name, "接口");
        assert_eq!(n.method, None);
    }
}

fn build_api_node(path: &Path) -> TreeNode {
    let stem = path
        .file_stem()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_default();
    let mut name = stem.clone();
    let mut method = None;
    let mut endpoint = None;
    let mut mock_enabled = None;
    let mut deprecated = None;
    let mut protocol = None;
    let mut uuid = None;
    let mut mq_type = None;

    if let Ok(content) = fs::read_to_string(path) {
        if let Some(v) = parse_api_node_lite(&content) {
            if let Some(n) = v.name.as_str() {
                if !n.trim().is_empty() {
                    name = n.to_string();
                }
            }
            method = v.method.as_str().map(String::from);
            endpoint = v.path.as_str().map(String::from);
            mock_enabled = v.mock.0.as_ref().and_then(|m| m.enabled.as_bool());
            deprecated = v.deprecated.as_bool();
            protocol = v.protocol.as_str().map(String::from);
            // TCP / UDP 接口没有 HTTP 方法，列表中把端点展示为 host:port
            if matches!(protocol.as_deref(), Some("tcp") | Some("udp")) {
                method = None;
                let net = v.net.0.as_ref();
                let host = net.and_then(|n| n.host.as_str()).unwrap_or("127.0.0.1");
                let port = net.and_then(|n| n.port.as_u64());
                endpoint = Some(match port {
                    Some(p) => format!("{host}:{p}"),
                    None => host.to_string(),
                });
            }
            uuid = v
                .uuid
                .as_str()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(String::from);
            // MQ 接口：列表展示消息队列类型图标，端点展示主题（未填主题时展示 broker 地址）
            if protocol.as_deref() == Some("mq") {
                method = None;
                let mq = v.mq.0.as_ref();
                let kind = mq
                    .and_then(|m| m.kind.as_str())
                    .filter(|s| !s.trim().is_empty())
                    .unwrap_or("kafka");
                mq_type = Some(kind.to_string());
                let topic = mq.and_then(|m| m.topic.as_str()).unwrap_or("");
                let host = mq.and_then(|m| m.host.as_str()).unwrap_or("127.0.0.1");
                let port = mq.and_then(|m| m.port.as_u64());
                endpoint = Some(if topic.trim().is_empty() {
                    match port {
                        Some(p) => format!("{host}:{p}"),
                        None => host.to_string(),
                    }
                } else {
                    topic.trim().to_string()
                });
            }
        }
    }

    TreeNode {
        kind: "api".into(),
        name,
        path: path.to_string_lossy().to_string(),
        method,
        endpoint,
        mock_enabled,
        description: None,
        collapsed: None,
        deprecated,
        protocol,
        uuid,
        mq_type,
        api_count: None,
        children: None,
    }
}

fn workspace_root(state: &State<'_, WorkspaceState>) -> Result<PathBuf, String> {
    state
        .root
        .lock()
        .map_err(|_| "状态锁错误".to_string())?
        .clone()
        .ok_or_else(|| "尚未选择工作目录".to_string())
}

/// 判断 target 是否位于工作区 root 之内（含 root 本身）。
/// - 拒绝包含 `..` 的路径（`Path::starts_with` 按组件比较、不会解析 `..`，可被 `/ws/../x` 绕过）
/// - 相对路径视为相对 root
/// - 对最近一个已存在的祖先做 canonicalize，防止经符号链接逃出工作区
pub(crate) fn within_workspace(root: &Path, target: &Path) -> bool {
    use std::path::Component;
    if target.components().any(|c| matches!(c, Component::ParentDir)) {
        return false;
    }
    let target = if target.is_absolute() { target.to_path_buf() } else { root.join(target) };
    if !target.starts_with(root) {
        return false;
    }
    let canon_root = match root.canonicalize() {
        Ok(p) => p,
        Err(_) => return false,
    };
    let mut existing: &Path = &target;
    while !existing.exists() {
        match existing.parent() {
            Some(p) => existing = p,
            None => return false,
        }
    }
    match existing.canonicalize() {
        Ok(p) => p.starts_with(&canon_root),
        Err(_) => false,
    }
}

/// 校验并返回工作区内的路径（含 root 本身），不在工作区内时报错
pub(crate) fn resolve_in_workspace(root: &Path, target: &str) -> Result<PathBuf, String> {
    let p = PathBuf::from(target);
    let p = if p.is_absolute() { p } else { root.join(p) };
    if within_workspace(root, &p) {
        Ok(p)
    } else {
        Err("路径不在工作区内".into())
    }
}

fn ensure_inside_workspace(root: &Path, target: &Path) -> Result<(), String> {
    if target == root {
        return Err("不能操作工作区根目录".into());
    }
    if within_workspace(root, target) {
        Ok(())
    } else {
        Err("路径不在工作区内".into())
    }
}

// ==================== 应用设置 ====================

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct AppSettings {
    /// "dark" | "light" | "system"（跟随系统）
    pub display_mode: String,
    /// 是否启用接口版本（主页面显示「保存」与「查看版本信息」）
    pub enable_version: bool,
    /// 是否启用 Mock 功能（主页面显示 Mock 开关）
    pub enable_mock: bool,
    /// Mock 服务默认端口
    pub mock_port: u32,
    /// Mock 服务是否允许局域网访问（false 时仅监听 127.0.0.1）
    pub mock_lan: bool,
    /// 发送请求时是否校验 HTTPS 证书（关闭后可访问自签名证书的服务，但有中间人攻击风险）
    #[serde(default = "default_true")]
    pub verify_ssl: bool,
    /// 是否同步远程（工作目录为 Git/SVN 仓库时显示同步与提交按钮）
    pub sync_remote: bool,
    /// 是否启用代码生成（编辑区显示「代码」页签）
    pub enable_codegen: bool,
    /// 代码生成默认开发语言（bash / python / c / cpp / java / csharp / ...）
    pub codegen_lang: String,
    /// 是否启用默认 Header（新增接口时自动附带）
    pub enable_default_headers: bool,
    /// 默认 Header 列表
    pub default_headers: Vec<KeyValue>,
    /// 主页导入按钮总开关（false 时隐藏「导入」按钮）
    #[serde(default = "default_true")]
    pub import_enabled: bool,
    /// 主页导出按钮总开关（false 时隐藏「导出」按钮）
    #[serde(default = "default_true")]
    pub export_enabled: bool,
    /// 主页导入菜单展示的格式开关（格式 → 是否显示）
    #[serde(default)]
    pub import_types: HashMap<String, bool>,
    /// 导出弹窗格式下拉展示的格式开关（格式 → 是否显示）
    #[serde(default)]
    pub export_types: HashMap<String, bool>,
    /// 全局快捷键（动作 → 归一化按键，如 ctrl+a；空字符串表示未绑定）
    #[serde(default = "default_shortcuts")]
    pub shortcuts: HashMap<String, String>,
    /// 导出默认格式（postman / openapi / docsify）
    pub export_format: String,
    /// HTML 文档悬浮导航栏位置（off / left / right）
    pub html_nav: String,
    /// 界面语言（zh / zh-tw / en，设置页与托盘菜单同步切换）
    pub language: String,
    /// 新建分组默认开合状态（expanded / collapsed，接口管理与对象管理共用）
    #[serde(default = "default_folder_state")]
    pub default_folder_state: String,
    /// 最近打开的工作目录数量上限（最少 3）
    pub recent_limit: usize,
    /// 是否启用 IDE 插件同步服务（仅监听 127.0.0.1，接收插件推送的 OpenAPI 并增量合并）
    #[serde(default = "default_true")]
    pub sync_server: bool,
    /// IDE 插件同步服务端口
    #[serde(default = "default_sync_server_port")]
    pub sync_server_port: u32,
}

fn default_sync_server_port() -> u32 {
    crate::sync_server::DEFAULT_SYNC_PORT
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            display_mode: "system".into(),
            enable_version: true,
            enable_mock: true,
            mock_port: 5050,
            mock_lan: false,
            verify_ssl: true,
            sync_remote: true,
            enable_codegen: true,
            codegen_lang: "bash".into(),
            enable_default_headers: false,
            default_headers: vec![],
            import_enabled: true,
            export_enabled: true,
            import_types: HashMap::new(),
            export_types: HashMap::new(),
            shortcuts: default_shortcuts(),
            export_format: "postman".into(),
            html_nav: "right".into(),
            language: "zh".into(),
            default_folder_state: "expanded".into(),
            recent_limit: 5,
            sync_server: true,
            sync_server_port: default_sync_server_port(),
        }
    }
}

fn settings_path(app: &AppHandle) -> Result<PathBuf, String> {
    let dir = app
        .path()
        .app_config_dir()
        .map_err(|e| format!("获取配置目录失败: {e}"))?;
    Ok(dir.join("settings.json"))
}

/// 语言配置文件：用户目录下 ~/.api-manager/api-manager.config.yaml
fn config_file_path(app: &AppHandle) -> Result<PathBuf, String> {
    let home = app
        .path()
        .home_dir()
        .map_err(|e| format!("获取用户目录失败: {e}"))?;
    Ok(home.join(".api-manager").join("api-manager.config.yaml"))
}

/// 从 yaml 读取 language 字段（保留其他字段，仅读不写时忽略未知键）
fn read_config_language_file(p: &Path) -> Option<String> {
    let content = fs::read_to_string(p).ok()?;
    let v: serde_yaml::Value = serde_yaml::from_str(&content).ok()?;
    let l = v.get("language")?.as_str()?.trim();
    if l.is_empty() {
        None
    } else {
        Some(l.to_string())
    }
}

/// 写入 language 字段到 yaml（保留文件已有其他字段；文件不存在则新建）
fn write_config_language_file(p: &Path, lang: &str) -> Result<(), String> {
    let mut value = fs::read_to_string(p)
        .ok()
        .and_then(|s| serde_yaml::from_str::<serde_yaml::Value>(&s).ok())
        .unwrap_or_else(|| serde_yaml::Value::Mapping(serde_yaml::Mapping::new()));
    if let Some(map) = value.as_mapping_mut() {
        map.insert(
            serde_yaml::Value::String("language".into()),
            serde_yaml::Value::String(lang.into()),
        );
    }
    let out = serde_yaml::to_string(&value).map_err(|e| format!("序列化失败: {e}"))?;
    if let Some(parent) = p.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("创建目录失败: {e}"))?;
    }
    fs::write(p, out).map_err(|e| format!("写入失败: {e}"))
}

/// 保存界面语言到 ~/.api-manager/api-manager.config.yaml（语言切换的主存储）
pub fn save_config_language(app: &AppHandle, lang: &str) -> Result<(), String> {
    write_config_language_file(&config_file_path(app)?, lang)
}

/// 保存显示模式（dark / light / system）到 settings.json（托盘/设置页切换的主存储）
pub fn save_config_display_mode(app: &AppHandle, mode: &str) -> Result<(), String> {
    let p = settings_path(app)?;
    let mut settings = fs::read_to_string(&p)
        .ok()
        .and_then(|s| serde_json::from_str::<AppSettings>(&s).ok())
        .unwrap_or_default();
    settings.display_mode = mode.to_string();
    if let Some(parent) = p.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("创建配置目录失败: {e}"))?;
    }
    let out =
        serde_json::to_string_pretty(&settings).map_err(|e| format!("序列化失败: {e}"))?;
    fs::write(p, out).map_err(|e| format!("写入配置失败: {e}"))
}

/// 读取界面语言：yaml 存在用 yaml，否则回退旧配置 settings.json 的 language，再否则默认中文
fn read_config_language(app: &AppHandle, fallback: &str) -> String {
    config_file_path(app)
        .ok()
        .and_then(|p| read_config_language_file(&p))
        .unwrap_or_else(|| fallback.to_string())
}

/// 切换显示模式：写入 settings.json + 刷新托盘勾选 + 通知前端刷新主题
pub(crate) fn set_display_mode(app: &AppHandle, mode: &str) -> Result<(), String> {
    let normalized = match mode.trim().to_lowercase().as_str() {
        "dark" | "light" => mode.trim().to_lowercase(),
        _ => "system".into(),
    };
    let current = load_settings(app.clone())
        .map(|s| s.display_mode)
        .unwrap_or_default();
    if current == normalized {
        return Ok(());
    }
    save_config_display_mode(app, &normalized)?;
    crate::tray::update_tray_theme_item(app);
    let _ = app.emit("display-mode-changed", normalized);
    Ok(())
}

/// Mock 服务是否允许局域网访问（读取应用设置，读取失败按关闭处理）
pub(crate) fn mock_lan_enabled(app: &AppHandle) -> bool {
    load_settings(app.clone()).map(|s| s.mock_lan).unwrap_or(false)
}

/// 发送请求是否校验 HTTPS 证书（读取应用设置，读取失败按开启处理）
pub(crate) fn verify_ssl_enabled(app: &AppHandle) -> bool {
    load_settings(app.clone()).map(|s| s.verify_ssl).unwrap_or(true)
}

#[tauri::command(async)]
fn load_settings(app: AppHandle) -> Result<AppSettings, String> {
    let p = settings_path(&app)?;
    if let Ok(content) = fs::read_to_string(&p) {
        if let Ok(mut s) = serde_json::from_str::<AppSettings>(&content) {
            // 语言优先取自 ~/.api-manager/api-manager.config.yaml
            s.language = read_config_language(&app, &s.language);
            return Ok(s);
        }
    }
    let mut def = AppSettings::default();
    def.language = read_config_language(&app, &def.language);
    Ok(def)
}

#[tauri::command(async)]
fn save_settings(app: AppHandle, settings: AppSettings) -> Result<(), String> {
    let p = settings_path(&app)?;
    if let Some(parent) = p.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("创建配置目录失败: {e}"))?;
    }
    write_pretty(&p, &settings)?;
    // 同步服务开关 / 端口可能变化：按新设置启动、停止或重启
    crate::sync_server::apply_sync_server(&app);
    Ok(())
}

// ==================== 工作区命令 ====================
//
// 注意：Tauri 中「同步 fn 命令」默认在主线程执行（ExecutionContext::Blocking），
// 读写文件期间会阻塞 WebView，导致主界面（接口列表 / 接口内容）渲染卡顿甚至白屏。
// 因此所有「加载接口」相关的命令统一标注 `#[tauri::command(async)]`，
// 让 Tauri 把命令丢到工作线程执行，返回值照常通过 invoke 的 Promise 回传，
// 前端调用方式不变，但不再阻塞主屏幕渲染。
// 注意：`(async)` 加在同步 fn 上时，函数体是在 `async_runtime::spawn` 出来的任务里直接调用的，
// 即跑在 tokio 工作线程上（不是 spawn_blocking）。普通的小文件读写可以接受；
// git / svn 这类走网络、耗时不可控的命令改为 async fn + spawn_blocking（见 run_blocking）。

/// 工作区版本控制信息（检测 .git / .svn）
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VcsInfo {
    /// "git" | "svn" | null
    pub vcs: Option<String>,
}

/// 检测工作区根目录使用的版本控制系统
fn detect_vcs(root: &Path) -> Option<String> {
    if root.join(".git").exists() {
        Some("git".into())
    } else if root.join(".svn").exists() {
        Some("svn".into())
    } else {
        None
    }
}

#[tauri::command(async)]
fn vcs_info(state: State<'_, WorkspaceState>) -> Result<VcsInfo, String> {
    let root = workspace_root(&state)?;
    Ok(VcsInfo {
        vcs: detect_vcs(&root),
    })
}

/// 执行外部命令，合并 stdout/stderr；退出码非 0 时返回错误信息
/// 只属于本机、不随「提交并 Push」提交的数据目录：
/// 请求历史保存了替换后的请求头（如 Authorization）与完整响应体，生成记录是本地产物
const VCS_LOCAL_ONLY_DIRS: [&str; 2] = [HISTORY_DATA_DIR, GEN_LOG_DATA_DIR];

fn run_cmd(cmd: &str, args: &[&str], cwd: &Path) -> Result<String, String> {
    let out = std::process::Command::new(cmd)
        .args(args)
        .current_dir(cwd)
        .output()
        .map_err(|e| {
            format!("执行 {cmd} 失败（请确认已安装 {cmd} 并加入 PATH）: {e}")
        })?;
    let stdout = String::from_utf8_lossy(&out.stdout).trim().to_string();
    let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
    let combined = match (stdout.is_empty(), stderr.is_empty()) {
        (true, true) => String::new(),
        (false, true) => stdout,
        (true, false) => stderr,
        (false, false) => format!("{stdout}\n{stderr}"),
    };
    if !out.status.success() {
        return Err(if combined.is_empty() {
            format!("{cmd} 执行失败（退出码 {:?}）", out.status.code())
        } else {
            combined
        });
    }
    Ok(combined)
}

fn now_stamp() -> String {
    chrono::Local::now().format("%Y-%m-%d %H:%M:%S").to_string()
}

/// 在阻塞线程池中执行耗时的同步操作（外部进程 / 网络 I/O），避免占住 tokio 工作线程
async fn run_blocking<T, F>(f: F) -> Result<T, String>
where
    F: FnOnce() -> Result<T, String> + Send + 'static,
    T: Send + 'static,
{
    tauri::async_runtime::spawn_blocking(f)
        .await
        .map_err(|e| format!("后台任务执行失败: {e}"))?
}

/// 同步：git pull / svn update；remote=false 时仅 git fetch（不触碰工作区）
///
/// git pull / push 走网络、耗时不可控：命令本身是 async fn，实际的外部进程调用
/// 放到 spawn_blocking 线程池里执行，既不卡主线程也不占 tokio 工作线程。
#[tauri::command]
async fn vcs_sync(state: State<'_, WorkspaceState>, remote: bool) -> Result<String, String> {
    let root = workspace_root(&state)?;
    run_blocking(move || vcs_sync_at(&root, remote)).await
}

fn vcs_sync_at(root: &Path, remote: bool) -> Result<String, String> {
    match detect_vcs(&root).as_deref() {
        Some("git") => {
            if remote {
                run_cmd("git", &["pull"], &root)
            } else {
                run_cmd("git", &["fetch"], &root)
            }
        }
        Some("svn") => run_cmd("svn", &["update"], &root),
        _ => Err("当前工作目录不是 Git / SVN 仓库".into()),
    }
}

/// 提交并推送远程：git add -A + commit + push / svn add + commit；remote=false 时只提交不推送
#[tauri::command]
async fn vcs_commit_push(state: State<'_, WorkspaceState>, remote: bool) -> Result<String, String> {
    let root = workspace_root(&state)?;
    run_blocking(move || vcs_commit_push_at(&root, remote)).await
}

fn vcs_commit_push_at(root: &Path, remote: bool) -> Result<String, String> {
    let msg = format!("接口文档更新 {}", now_stamp());
    match detect_vcs(&root).as_deref() {
        Some("git") => {
            let mut args = vec!["add", "-A", "--", "."];
            let excludes: Vec<String> = VCS_LOCAL_ONLY_DIRS.iter().map(|d| format!(":(exclude){d}")).collect();
            args.extend(excludes.iter().map(String::as_str));
            run_cmd("git", &args, &root)?;
            match run_cmd("git", &["commit", "-m", &msg], &root) {
                Ok(out) => {
                    if remote {
                        let push = run_cmd("git", &["push"], &root)?;
                        Ok(format!("{out}\n{push}"))
                    } else {
                        Ok(format!("{out}\n（未开启同步远程，已跳过 push）"))
                    }
                }
                Err(e) => {
                    // 没有改动时视为成功
                    if e.contains("nothing to commit")
                        || e.contains("no changes added")
                        || e.contains("没有要提交的内容")
                    {
                        Ok("没有需要提交的变更".into())
                    } else {
                        Err(e)
                    }
                }
            }
        }
        Some("svn") => {
            // 记下本机专用目录此前是否已纳入版本控制：未纳入的，add 之后撤销其「待添加」状态
            // （svn revert 对仅处于待添加状态的条目只取消调度，不改动磁盘文件）
            let unversioned: Vec<&str> = VCS_LOCAL_ONLY_DIRS
                .iter()
                .copied()
                .filter(|d| root.join(d).exists() && run_cmd("svn", &["info", d], &root).is_err())
                .collect();
            run_cmd("svn", &["add", "--force", "."], &root)?;
            for d in unversioned {
                let _ = run_cmd("svn", &["revert", "-R", d], &root);
            }
            run_cmd("svn", &["commit", "-m", &msg], &root)
        }
        _ => Err("当前工作目录不是 Git / SVN 仓库".into()),
    }
}

// ==================== 最近打开的工作目录 ====================

fn recent_path(app: &AppHandle) -> Result<PathBuf, String> {
    let dir = app
        .path()
        .app_config_dir()
        .map_err(|e| format!("获取配置目录失败: {e}"))?;
    Ok(dir.join("recent_workspaces.json"))
}

fn read_recent(app: &AppHandle) -> Vec<String> {
    let p = recent_path(app).ok();
    match p.and_then(|p| fs::read_to_string(p).ok()) {
        Some(content) => serde_json::from_str(&content).unwrap_or_default(),
        None => Vec::new(),
    }
}

/// 记录最近打开的工作目录（去重、最新的排最前；保留全部历史，数量只影响前端展示）
fn record_recent(app: &AppHandle, path: &str) {
    let Ok(p) = recent_path(app) else { return };
    let mut list = read_recent(app);
    list.retain(|x| x != path);
    list.insert(0, path.to_string());
    if let Some(parent) = p.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let _ = write_pretty(&p, &list);
}

#[tauri::command(async)]
fn get_recent_workspaces(app: AppHandle) -> Vec<String> {
    // 过滤掉已不存在的目录；返回全部存在的记录，由前端按设置限制展示数量（历史记录不删除）
    read_recent(&app)
        .into_iter()
        .filter(|p| PathBuf::from(p).is_dir())
        .collect()
}

/// 存量项目迁移：根目录下旧数据目录（.version / .object / .mock / .history / .gen_log / .examples）
/// 统一移动到 .api-manager/ 下。判断依据：根目录不存在 .api-manager 时执行；
/// 目标已存在（部分迁移）则跳过该项，避免覆盖。
pub(crate) fn migrate_legacy_data_dirs(root: &Path) -> Result<(), String> {
    if root.join(DATA_DIR).exists() {
        return Ok(());
    }
    let pairs: [(&str, &str); 7] = [
        (".version", VERSION_DATA_DIR),
        (".object", OBJECT_DATA_DIR),
        (".object_version", OBJECT_VERSION_DATA_DIR),
        (".mock", MOCK_DATA_DIR),
        (".history", HISTORY_DATA_DIR),
        (".gen_log", GEN_LOG_DATA_DIR),
        (".examples", EXAMPLES_DATA_DIR),
    ];
    let mut moved = 0;
    for (src, dst) in pairs {
        let s = root.join(src);
        if !s.exists() {
            continue;
        }
        let d = root.join(dst);
        if d.exists() {
            continue;
        }
        if let Some(parent) = d.parent() {
            fs::create_dir_all(parent).map_err(|e| format!("创建目录失败: {e}"))?;
        }
        fs::rename(&s, &d).map_err(|e| format!("迁移 {src} → {dst} 失败: {e}"))?;
        moved += 1;
    }
    if moved > 0 {
        eprintln!("[api-manager] 迁移 {moved} 个旧数据目录 → .api-manager/（{})", root.display());
    }
    Ok(())
}

/// 按路径直接打开工作目录（开始页「最近打开」点击时调用）
#[tauri::command(async)]
fn open_workspace(
    app: AppHandle,
    state: State<'_, WorkspaceState>,
    path: String,
) -> Result<String, String> {
    let p = PathBuf::from(&path);
    if !p.is_dir() {
        return Err(format!("目录不存在: {path}"));
    }
    migrate_legacy_data_dirs(&p)?;
    if let Ok(mut guard) = state.root.lock() {
        *guard = Some(p);
    }
    record_recent(&app, &path);
    // Mock 服务运行中切换工作区：路由、环境变量与自定义占位符都切到新工作区（未运行时不做任何事）
    let _ = crate::mock::reload_mock(&app);
    Ok(path)
}

#[tauri::command(async)]
fn get_workspace(state: State<'_, WorkspaceState>) -> Option<String> {
    state
        .root
        .lock()
        .ok()
        .and_then(|g| g.clone())
        .map(|p| p.to_string_lossy().to_string())
}

#[tauri::command(async)]
fn pick_workspace(app: AppHandle, state: State<'_, WorkspaceState>) -> Result<Option<String>, String> {
    use tauri_plugin_dialog::DialogExt;
    let picked = app.dialog().file().blocking_pick_folder();
    match picked {
        Some(path) => {
            let p = path.into_path().map_err(|e| e.to_string())?;
            migrate_legacy_data_dirs(&p)?;
            let s = p.to_string_lossy().to_string();
            if let Ok(mut guard) = state.root.lock() {
                *guard = Some(p);
            }
            // 记录最近打开
            record_recent(&app, &s);
            Ok(Some(s))
        }
        None => Ok(None),
    }
}

/// 工作区是否为空（仅含自动生成的 __info.json / __envs.json 也算空）
fn is_workspace_empty(root: &Path) -> Result<bool, String> {
    let mut count = 0;
    for entry in fs::read_dir(root).map_err(|e| format!("读取目录失败: {e}"))? {
        let entry = entry.map_err(|e| e.to_string())?;
        let name = entry.file_name().to_string_lossy().to_string();
        if name == INFO_FILE || name == ENV_FILE {
            continue;
        }
        count += 1;
    }
    Ok(count == 0)
}

/// 工作区根目录是否已存在 __info.json（判断是否为全新工作目录）
#[tauri::command(async)]
fn has_workspace_info(state: State<'_, WorkspaceState>) -> Result<bool, String> {
    let root = workspace_root(&state)?;
    Ok(root.join(INFO_FILE).exists())
}

#[tauri::command(async)]
fn workspace_is_empty(state: State<'_, WorkspaceState>) -> Result<bool, String> {
    let root = workspace_root(&state)?;
    is_workspace_empty(&root)
}

#[tauri::command(async)]
fn read_tree(state: State<'_, WorkspaceState>) -> Result<TreeNode, String> {
    let root = workspace_root(&state)?;
    build_folder_node(&root)
}

#[tauri::command(async)]
fn read_api(state: State<'_, WorkspaceState>, path: String) -> Result<ApiFile, String> {
    let root = workspace_root(&state)?;
    let p = resolve_in_workspace(&root, &path)?;
    read_api_file(&p.to_string_lossy())
}

/// 读取接口文件（内部使用，调用方负责保证路径可信）
pub(crate) fn read_api_file(path: &str) -> Result<ApiFile, String> {
    let content = fs::read_to_string(&path).map_err(|e| format!("读取失败: {e}"))?;
    // 仅旧文件（无 responses 字段）需要迁移补全；显式保存过空列表的接口保持原样
    // 只解析一遍文本：先得到 Value 判断 responses 是否存在，再把 Value 转成 ApiFile（字符串按值移动，不再复制）
    let v: Value = serde_json::from_str(&content).map_err(|e| format!("JSON 解析失败: {e}"))?;
    let has_responses = v.get("responses").is_some();
    let mut api: ApiFile = serde_json::from_value(v).map_err(|e| format!("JSON 解析失败: {e}"))?;
    if !has_responses {
        ensure_responses(&mut api);
    }
    Ok(api)
}

#[tauri::command(async)]
fn save_api(state: State<'_, WorkspaceState>, path: String, data: ApiFile) -> Result<String, String> {
    let root = workspace_root(&state)?;
    let p = resolve_in_workspace(&root, &path)?;
    if p == root {
        return Err("不能写入工作区根目录".into());
    }
    save_api_file(p.to_string_lossy().to_string(), data)
}

/// 写入接口文件（内部使用，调用方负责保证路径可信）
pub(crate) fn save_api_file(path: String, data: ApiFile) -> Result<String, String> {
    let mut data = data;
    if data.uuid.trim().is_empty() {
        data.uuid = uuid::Uuid::new_v4().to_string();
    }
    if let Some(parent) = Path::new(&path).parent() {
        fs::create_dir_all(parent).map_err(|e| format!("创建目录失败: {e}"))?;
    }
    write_pretty(Path::new(&path), &data)?;
    Ok(path)
}

/// 保存接口新版本：写入工作区根目录 .version/<uuid>/<名称>.<版本号>.json
#[tauri::command(async)]
fn save_api_version(
    state: State<'_, WorkspaceState>,
    data: ApiFile,
) -> Result<String, String> {
    let root = workspace_root(&state)?;
    save_api_version_at(&root, data)
}

/// 纯函数：把版本写入 root 下的 .version 目录（根目录下，不随接口所在子目录变化）
fn save_api_version_at(root: &Path, data: ApiFile) -> Result<String, String> {
    let mut data = data;
    if !valid_uuid(data.uuid.trim()) {
        data.uuid = uuid::Uuid::new_v4().to_string();
    }
    let uuid = data.uuid.trim().to_string();
    let name = sanitize_filename(&data.name);
    let name = if name.trim().is_empty() {
        "未命名接口".to_string()
    } else {
        name.trim().to_string()
    };

    let ver_dir = root.join(VERSION_DATA_DIR).join(&uuid);
    fs::create_dir_all(&ver_dir).map_err(|e| format!("创建版本目录失败: {e}"))?;

    // 计算下一个版本号：<名称>.1.json / .2.json ...
    let version = next_version(&ver_dir, &name);

    let target = ver_dir.join(format!("{name}.{version}.json"));
    write_pretty(&target, &data)?;
    Ok(format!(".version/{uuid}/{name}.{version}.json"))
}

/// uuid 仅允许十六进制字符与连字符，防止路径穿越
fn valid_uuid(s: &str) -> bool {
    !s.is_empty() && s.chars().all(|c| c.is_ascii_hexdigit() || c == '-')
}

/// 计算下一个版本号：扫描目录下全部 <任意名称>.<n>.json 取最大 n + 1。
/// 不按当前名称过滤：接口改名后版本号要接着递增（与 get_current_version 的口径一致），
/// 否则改名后会从 1 重新开始，版本列表顺序错乱
fn next_version(ver_dir: &Path, _name: &str) -> u32 {
    let mut max: u32 = 0;
    if let Ok(rd) = fs::read_dir(ver_dir) {
        for entry in rd.flatten() {
            let fname = entry.file_name().to_string_lossy().to_string();
            if let Some(stem) = fname.strip_suffix(".json") {
                if let Some((_, num)) = stem.rsplit_once('.') {
                    if let Ok(n) = num.parse::<u32>() {
                        max = max.max(n);
                    }
                }
            }
        }
    }
    max + 1
}

/// 列出某个接口（按 uuid）的所有历史版本，按版本号从大到小排序
#[tauri::command(async)]
fn list_versions(state: State<'_, WorkspaceState>, uuid: String) -> Result<Vec<VersionInfo>, String> {
    let root = workspace_root(&state)?;
    let uuid = uuid.trim().to_string();
    if !valid_uuid(&uuid) {
        return Ok(vec![]);
    }
    let dir = root.join(VERSION_DATA_DIR).join(&uuid);
    if !dir.exists() {
        return Ok(vec![]);
    }
    let mut list: Vec<VersionInfo> = Vec::new();
    for entry in fs::read_dir(&dir).map_err(|e| format!("读取版本目录失败: {e}"))? {
        let entry = entry.map_err(|e| e.to_string())?;
        let path = entry.path();
        if path.extension().map(|e| e != "json").unwrap_or(true) {
            continue;
        }
        let stem = path
            .file_stem()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_default();
        // <名称>.<版本号>
        let (name, version) = match stem.rfind('.') {
            Some(idx) => match stem[idx + 1..].parse::<u32>() {
                Ok(n) => (stem[..idx].to_string(), n),
                Err(_) => continue,
            },
            None => continue,
        };
        let modified = entry
            .metadata()
            .and_then(|m| m.modified())
            .ok()
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let mut method = None;
        let mut endpoint = None;
        if let Ok(content) = fs::read_to_string(&path) {
            if let Ok(v) = serde_json::from_str::<Value>(&content) {
                method = v.get("method").and_then(|x| x.as_str()).map(String::from);
                endpoint = v.get("path").and_then(|x| x.as_str()).map(String::from);
            }
        }
        list.push(VersionInfo {
            version,
            name,
            path: path.to_string_lossy().to_string(),
            modified,
            method,
            endpoint,
        });
    }
    list.sort_by(|a, b| b.version.cmp(&a.version));
    Ok(list)
}

/// 查询接口当前版本号：.version/<uuid> 目录下的最大版本号（未保存过版本返回 0）
#[tauri::command(async)]
fn get_current_version(state: State<'_, WorkspaceState>, uuid: String) -> Result<u32, String> {
    let root = workspace_root(&state)?;
    let uuid = uuid.trim().to_string();
    if !valid_uuid(&uuid) {
        return Ok(0);
    }
    let dir = root.join(VERSION_DATA_DIR).join(&uuid);
    if !dir.exists() {
        return Ok(0);
    }
    let mut max: u32 = 0;
    for entry in fs::read_dir(&dir).map_err(|e| format!("读取版本目录失败: {e}"))? {
        let entry = entry.map_err(|e| e.to_string())?;
        let fname = entry.file_name().to_string_lossy().to_string();
        if let Some(stem) = fname.strip_suffix(".json") {
            if let Some(idx) = stem.rfind('.') {
                if let Ok(n) = stem[idx + 1..].parse::<u32>() {
                    max = max.max(n);
                }
            }
        }
    }
    Ok(max)
}

/// 读取某个历史版本文件的原始内容（用于 diff）
#[tauri::command(async)]
fn read_api_version(state: State<'_, WorkspaceState>, path: String) -> Result<String, String> {
    let root = workspace_root(&state)?;
    let p = resolve_in_workspace(&root, &path)?;
    fs::read_to_string(&p).map_err(|e| format!("读取版本失败: {e}"))
}

/// 保存对象版本快照（.object_version/<uuid>/<版本号>.json）
#[tauri::command(async)]
fn save_object_version(
    state: State<'_, WorkspaceState>,
    uuid: String,
    snapshot: crate::objects::ObjectDef,
) -> Result<String, String> {
    let root = workspace_root(&state)?;
    crate::objects::save_object_version(&root, &uuid, &snapshot)
}

/// 对象版本列表
#[tauri::command(async)]
fn list_object_versions(
    state: State<'_, WorkspaceState>,
    uuid: String,
) -> Result<Vec<crate::objects::ObjectVersionInfo>, String> {
    let root = workspace_root(&state)?;
    crate::objects::list_object_versions(&root, &uuid)
}

/// 读取指定版本的对象快照
#[tauri::command(async)]
fn read_object_version(
    state: State<'_, WorkspaceState>,
    uuid: String,
    version: u32,
) -> Result<crate::objects::ObjectDef, String> {
    let root = workspace_root(&state)?;
    crate::objects::read_object_version(&root, &uuid, version)
}

/// 遍历工作区内的接口 json 文件（跳过 .version / .examples 等点开头目录），返回首个满足条件的路径
fn walk_api_files<F: FnMut(&Path, &Value) -> bool>(root: &Path, mut pred: F) -> Option<PathBuf> {
    let mut stack: Vec<PathBuf> = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let Ok(entries) = fs::read_dir(&dir) else { continue };
        for entry in entries.flatten() {
            let p = entry.path();
            let fname = entry.file_name().to_string_lossy().to_string();
            if fname.starts_with('.') {
                continue;
            }
            if crate::is_real_dir(&p) {
                stack.push(p);
                continue;
            }
            if p.extension().map(|e| e == "json").unwrap_or(false) {
                if let Ok(content) = fs::read_to_string(&p) {
                    if let Ok(v) = serde_json::from_str::<Value>(&content) {
                        if pred(&p, &v) {
                            return Some(p);
                        }
                    }
                }
            }
        }
    }
    None
}

/// 按 uuid 查找接口主文件路径
fn find_api_path_by_uuid(root: &Path, uuid: &str) -> Option<PathBuf> {
    if !valid_uuid(uuid) {
        return None;
    }
    walk_api_files(root, |_, v| v.get("uuid").and_then(|x| x.as_str()) == Some(uuid))
}

/// 按名称查找接口主文件路径（旧文件未持久化 uuid 时的兜底）
fn find_api_path_by_name(root: &Path, name: &str) -> Option<PathBuf> {
    let name = name.trim();
    if name.is_empty() {
        return None;
    }
    walk_api_files(root, |_, v| {
        v.get("name")
            .and_then(|x| x.as_str())
            .map(str::trim)
            == Some(name)
    })
}

/// 恢复到指定历史版本：先把当前状态默认保存为一个新版本（备份），再把版本内容写回接口主文件
#[tauri::command(async)]
fn restore_api_version(
    state: State<'_, WorkspaceState>,
    version_path: String,
    uuid: String,
) -> Result<String, String> {
    let root = workspace_root(&state)?;
    restore_api_version_at(&root, &version_path, &uuid)
}

fn restore_api_version_at(root: &Path, version_path: &str, uuid: &str) -> Result<String, String> {
    let version_path = resolve_in_workspace(root, version_path)?;
    // 1. 读取选中版本内容
    let raw = fs::read_to_string(&version_path).map_err(|e| format!("读取版本失败: {e}"))?;
    let restored: ApiFile =
        serde_json::from_str(&raw).map_err(|e| format!("版本内容解析失败: {e}"))?;
    // 2. 定位主文件：优先 uuid，其次版本文件自带的 uuid，最后按名称兜底
    let main = find_api_path_by_uuid(root, uuid)
        .or_else(|| find_api_path_by_uuid(root, restored.uuid.trim()))
        .or_else(|| find_api_path_by_name(root, &restored.name))
        .ok_or("未找到该接口文件".to_string())?;
    // 3. 先把当前状态保存为新版本（备份），再写回版本内容
    let current = read_api_file(&main.to_string_lossy())?;
    save_api_version_at(root, current)?;
    save_api_file(main.to_string_lossy().to_string(), restored)?;
    Ok(main.to_string_lossy().to_string())
}

#[tauri::command(async)]
fn create_api(
    state: State<'_, WorkspaceState>,
    dir: String,
    name: String,
    protocol: Option<String>,
) -> Result<String, String> {
    let root = workspace_root(&state)?;
    let dir_path = if dir.trim().is_empty() {
        root.clone()
    } else {
        PathBuf::from(&dir)
    };
    if !within_workspace(&root, &dir_path) {
        return Err("保存位置不在工作区内".into());
    }
    fs::create_dir_all(&dir_path).map_err(|e| format!("创建目录失败: {e}"))?;
    // 显示名保留原始输入（支持 /xxx/xxx 路径风格名称），仅文件名做安全化处理
    let display_name = if name.trim().is_empty() {
        "未命名接口".to_string()
    } else {
        name.trim().to_string()
    };
    let file_base = sanitize_filename(&display_name);
    let file_path = unique_path(&dir_path, &file_base, ".json");

    let data = ApiFile {
        source: String::new(),
        uuid: uuid::Uuid::new_v4().to_string(),
        name: display_name,
        // GraphQL 固定 POST + /graphql；MCP（JSON-RPC 2.0 over Streamable HTTP）固定 POST + /mcp；
        // Webhook 默认 POST（仅支持 GET / POST）；WebDAV 接口默认 PROPFIND（方法下拉框可切换）
        method: if matches!(protocol.as_deref(), Some("graphql") | Some("mcp") | Some("webhook")) {
            "POST".into()
        } else if protocol.as_deref() == Some("webdav") {
            "PROPFIND".into()
        } else if protocol.as_deref() == Some("mq") {
            // MQ 接口没有 HTTP 方法
            String::new()
        } else {
            "GET".into()
        },
        path: if protocol.as_deref() == Some("graphql") {
            "/graphql".into()
        } else if protocol.as_deref() == Some("mcp") {
            "/mcp".into()
        } else {
            "/".into()
        },
        url: String::new(),
        description: String::new(),
        // MCP 预置 JSON-RPC 必需请求头（Accept 同时声明 JSON 与 SSE，兼容 Streamable HTTP 传输）
        headers: if protocol.as_deref() == Some("mcp") {
            vec![
                KeyValue {
                    key: "Content-Type".into(),
                    value: "application/json".into(),
                    enabled: true,
                    description: String::new(),
                    is_file: false,
                },
                KeyValue {
                    key: "Accept".into(),
                    value: "application/json, text/event-stream".into(),
                    enabled: true,
                    description: String::new(),
                    is_file: false,
                },
            ]
        } else {
            vec![]
        },
        query: vec![],
        params: vec![],
        body: if protocol.as_deref() == Some("graphql") {
            // GraphQL 固定 JSON body
            BodyData {
                mode: "json".into(),
                raw: String::new(),
                form: vec![],
                binary_path: String::new(),
            }
        } else if protocol.as_deref() == Some("mcp") {
            // MCP 固定 JSON body，预置 initialize 请求（JSON-RPC 2.0）
            BodyData {
                mode: "json".into(),
                raw: MCP_INIT_BODY.into(),
                form: vec![],
                binary_path: String::new(),
            }
        } else {
            BodyData::default()
        },
        mock: MockConfig::default(),
        prescript: String::new(),
        examples: vec![],
        responses: default_responses(),
        doc_params: vec![],
        deprecated: false,
        protocol: match protocol.as_deref() {
            Some("websocket") => "websocket".into(),
            Some("socketio") => "socketio".into(),
            Some("graphql") => "graphql".into(),
            Some("webdav") => "webdav".into(),
            Some("webhook") => "webhook".into(),
            Some("mcp") => "mcp".into(),
            Some("tcp") => "tcp".into(),
            Some("udp") => "udp".into(),
            Some("mq") => "mq".into(),
            _ => "http".into(),
        },
        // TCP / UDP：预置本地回环地址，配合 tests/ 下的 py 回显服务可直接联调
        net: if matches!(protocol.as_deref(), Some("tcp") | Some("udp")) {
            Some(NetConfig {
                host: "127.0.0.1".into(),
                port: if protocol.as_deref() == Some("udp") { 9101 } else { 9100 },
                timeout_ms: 3000,
            })
        } else {
            None
        },
        pack: vec![],
        unpack: vec![],
        // MQ（消息队列）：预置默认类型与本地地址，具体 broker 地址由用户在编辑区填写
        mq: if protocol.as_deref() == Some("mq") {
            Some(MqConfig::default())
        } else {
            None
        },
    };    write_pretty(&file_path, &data)?;
    // 记录到父目录 __info.json 的 apis 顺序列表（新建接口排在最后）
    let fname = file_path.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
    info_append_child(&dir_path, &fname, false);
    Ok(file_path.to_string_lossy().to_string())
}

#[tauri::command(async)]
fn create_folder(
    state: State<'_, WorkspaceState>,
    parent: String,
    name: String,
    collapsed: Option<bool>,
) -> Result<String, String> {
    let root = workspace_root(&state)?;
    let parent_path = if parent.trim().is_empty() {
        root.clone()
    } else {
        PathBuf::from(&parent)
    };
    if !within_workspace(&root, &parent_path) {
        return Err("保存位置不在工作区内".into());
    }
    fs::create_dir_all(&parent_path).map_err(|e| format!("创建目录失败: {e}"))?;
    let base = sanitize_filename(&name);
    let base = if base.is_empty() { "新分组".to_string() } else { base };
    let dir_path = unique_path(&parent_path, &base, "");
    fs::create_dir_all(&dir_path).map_err(|e| format!("创建目录失败: {e}"))?;
    let info = InfoJson {
        name: Some(base),
        description: String::new(),
        base_url: None,
        mock_port: None,
        // 按设置「分组默认状态」设置新建分组开合状态（None = 前端按展开处理）
        collapsed,
        deprecated: None,
        selected_api: None,
        dirs: vec![],
        apis: vec![],
        favorites: vec![],
    };
    write_pretty(&dir_path.join(INFO_FILE), &info)?;
    // 记录到父目录 __info.json 的 dirs 顺序列表（新建分组排在最后）
    let dir_name = dir_path.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
    info_append_child(&parent_path, &dir_name, true);
    Ok(dir_path.to_string_lossy().to_string())
}

/// 拖动排序：按传入的有序子项路径列表，把父分组 __info.json 的 dirs / apis 顺序列表
/// 分别设为对应顺序（分组目录 → dirs，接口 JSON → apis）
#[tauri::command(async)]
fn reorder_children(
    state: State<'_, WorkspaceState>,
    parent: String,
    paths: Vec<String>,
) -> Result<(), String> {
    let root = workspace_root(&state)?;
    let parent_path = PathBuf::from(&parent);
    if !within_workspace(&root, &parent_path) || !parent_path.is_dir() {
        return Err("父目录不在工作区内".into());
    }
    let mut info = read_info_file(&parent_path);
    info.dirs.clear();
    info.apis.clear();
    for p in paths.iter() {
        let item = PathBuf::from(p);
        if !item.starts_with(&parent_path) || !item.exists() {
            return Err(format!("子项不在父目录内: {p}"));
        }
        let name = item
            .file_name()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_default();
        if item.is_dir() {
            info.dirs.push(name);
        } else if item.extension().map(|e| e == "json").unwrap_or(false) {
            info.apis.push(name);
        }
    }
    write_pretty(&parent_path.join(INFO_FILE), &info)?;
    Ok(())
}

/// 拖动排序微调：把单个接口 / 分组的 order 改为指定值（放前面 = 目标 -1，放后面 = 目标 +1）
#[tauri::command(async)]
fn rename_entry(
    state: State<'_, WorkspaceState>,
    path: String,
    new_name: String,
) -> Result<String, String> {
    let root = workspace_root(&state)?;
    let old = PathBuf::from(&path);
    ensure_inside_workspace(&root, &old)?;
    // 显示名保留原始输入（支持 /xxx/xxx），仅用于文件系统的名称做安全化处理
    let display_name = new_name.trim().to_string();
    if display_name.is_empty() {
        return Err("名称不能为空".into());
    }
    let fs_name = sanitize_filename(&display_name);
    if fs_name.is_empty() {
        return Err("名称不能为空".into());
    }
    let parent = old.parent().ok_or("无上级目录")?;
    let is_dir = old.is_dir();
    let old_name = old
        .file_name()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_default();
    let (base, ext) = if is_dir {
        (fs_name, String::new())
    } else {
        let ext = old
            .extension()
            .map(|e| format!(".{}", e.to_string_lossy()))
            .unwrap_or_else(|| ".json".into());
        let base = if fs_name.to_lowercase().ends_with(&ext.to_lowercase()) {
            fs_name.trim_end_matches(&ext).to_string()
        } else {
            fs_name
        };
        (base, ext)
    };
    // 安全化后的文件名与原文件名相同（如显示名 a/b → a_b），或只差大小写（大小写不敏感的文件系统上
    // 二者是同一个文件）时直接用目标名，不能让 unique_path 把文件自身当成冲突而加上 " (2)"
    let wanted = format!("{}{ext}", sanitize_filename(&base));
    let new_path = if wanted.to_lowercase() == old_name.to_lowercase() {
        parent.join(&wanted)
    } else {
        unique_path(parent, &base, &ext)
    };
    if new_path != old {
        fs::rename(&old, &new_path).map_err(|e| format!("重命名失败: {e}"))?;
    }
    // 同步父目录 __info.json 顺序列表（目录名 / 接口文件名）
    let new_name = new_path
        .file_name()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_default();
    info_rename_child(parent, &old_name, &new_name, is_dir);
    if is_dir {
        // 目录重命名时同步更新 __info.json 的 name（显示名，可含 / 路径风格）
        let mut info = read_info_file(&new_path);
        info.name = Some(display_name);
        let _ = write_pretty(&new_path.join(INFO_FILE), &info);
    } else {
        // 接口文件重命名时同步更新 JSON 内的 name 字段（显示名，可含 / 路径风格）
        if let Ok(content) = fs::read_to_string(&new_path) {
            if let Ok(mut v) = serde_json::from_str::<Value>(&content) {
                if let Some(obj) = v.as_object_mut() {
                    obj.insert("name".into(), Value::String(display_name));
                    let _ = write_pretty(&new_path, &v);
                }
            }
        }
    }
    Ok(new_path.to_string_lossy().into_owned())
}

#[tauri::command(async)]
fn delete_entry(state: State<'_, WorkspaceState>, path: String) -> Result<(), String> {
    let root = workspace_root(&state)?;
    let target = PathBuf::from(&path);
    ensure_inside_workspace(&root, &target)?;
    let is_dir = target.is_dir();
    let parent = target.parent().ok_or("无上级目录")?;
    let name = target
        .file_name()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_default();
    // 删除前先收集其中接口的 uuid，用于清理根 __info.json 的收藏列表
    let removed_uuids = collect_api_uuids(&target);
    let res = if is_dir {
        fs::remove_dir_all(&target).map_err(|e| format!("删除失败: {e}"))
    } else {
        fs::remove_file(&target).map_err(|e| format!("删除失败: {e}"))
    };
    res?;
    // 从父目录 __info.json 顺序列表中移除
    info_remove_child(parent, &name, is_dir);
    // 清理收藏：删除接口 / 分组时，把其中接口的 uuid 从根 __info.json 的 favorites 移除
    remove_favorites(&root, &removed_uuids);
    Ok(())
}

/// 复制接口/分组到其所在目录：接口重新生成 uuid（分组则递归复制整棵树，
/// 其中每个接口都重新生成 uuid），名称追加「 副本」，重名自动加序号。
#[tauri::command(async)]
fn copy_entry(state: State<'_, WorkspaceState>, path: String) -> Result<String, String> {
    let root = workspace_root(&state)?;
    let src = PathBuf::from(&path);
    ensure_inside_workspace(&root, &src)?;
    if src == root {
        return Err("不能复制工作区根目录".into());
    }
    let parent = src.parent().ok_or("无上级目录")?;
    let fs_name = src
        .file_name()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_default();
    let copy_base = format!("{fs_name} 副本");
    let (base, ext) = if src.is_dir() {
        (sanitize_filename(&copy_base), String::new())
    } else {
        let ext = src
            .extension()
            .map(|e| format!(".{}", e.to_string_lossy()))
            .unwrap_or_else(|| ".json".into());
        (sanitize_filename(&copy_base), ext)
    };
    let dst = unique_path(parent, &base, &ext);

    if src.is_dir() {
        copy_dir_with_new_uuids(&src, &dst)?;
    } else {
        copy_api_file(&src, &dst)?;
    }
    // 记录到父目录 __info.json 的顺序列表（副本排在同组末尾）
    let dst_name = dst
        .file_name()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_default();
    info_append_child(parent, &dst_name, src.is_dir());
    Ok(dst.to_string_lossy().to_string())
}

/// 复制单个接口文件：重新生成 uuid，显示名追加「 副本」
fn copy_api_file(src: &Path, dst: &Path) -> Result<(), String> {
    let content = fs::read_to_string(src).map_err(|e| format!("读取失败: {e}"))?;
    let mut v: Value = serde_json::from_str(&content).map_err(|e| format!("JSON 解析失败: {e}"))?;
    if let Some(obj) = v.as_object_mut() {
        obj.insert("uuid".into(), Value::String(uuid::Uuid::new_v4().to_string()));
        if let Some(Some(n)) = obj.get("name").map(|x| x.as_str()) {
            if !n.trim().is_empty() {
                obj.insert("name".into(), Value::String(format!("{n} 副本")));
            }
        }
    }
    write_pretty(dst, &v)
}

/// 递归复制目录：所有接口 JSON 重新生成 uuid，分组 __info.json 的 name 追加「 副本」，
/// 跳过 .examples / .version 等点开头目录（内容与旧 uuid 绑定，不随复制携带）
fn copy_dir_with_new_uuids(src: &Path, dst: &Path) -> Result<(), String> {
    fs::create_dir_all(dst).map_err(|e| format!("创建目录失败: {e}"))?;
    for entry in fs::read_dir(src).map_err(|e| format!("读取目录失败: {e}"))? {
        let entry = entry.map_err(|e| e.to_string())?;
        let sp = entry.path();
        let file_name = entry.file_name().to_string_lossy().to_string();
        if file_name.starts_with('.') {
            continue;
        }
        let dp = dst.join(&file_name);
        if crate::is_real_dir(&sp) {
            copy_dir_with_new_uuids(&sp, &dp)?;
        } else if file_name == INFO_FILE {
            // 分组信息：name 追加「 副本」
            if let Ok(content) = fs::read_to_string(&sp) {
                if let Ok(mut v) = serde_json::from_str::<Value>(&content) {
                    if let Some(obj) = v.as_object_mut() {
                        if let Some(Some(n)) = obj.get("name").map(|x| x.as_str()) {
                            obj.insert("name".into(), Value::String(format!("{n} 副本")));
                        }
                        let _ = write_pretty(&dp, &v);
                        continue;
                    }
                }
            }
            fs::copy(&sp, &dp).map_err(|e| format!("复制失败: {e}"))?;
        } else {
            // 接口 JSON：重新生成 uuid 与显示名；其余文件原样复制
            if file_name.ends_with(".json") && file_name != ENV_FILE {
                copy_api_file(&sp, &dp)?;
            } else {
                fs::copy(&sp, &dp).map_err(|e| format!("复制失败: {e}"))?;
            }
        }
    }
    Ok(())
}

/// 移动接口/目录到目标目录（跨目录拖拽）。目录不能移入自身或其子目录。
#[tauri::command(async)]
fn move_entry(
    state: State<'_, WorkspaceState>,
    src: String,
    dst_dir: String,
) -> Result<String, String> {
    let root = workspace_root(&state)?;
    move_entry_inner(&root, &src, &dst_dir)
}

fn move_entry_inner(root: &Path, src: &str, dst_dir: &str) -> Result<String, String> {
    let src_path = PathBuf::from(src);
    let dst_path = if dst_dir.trim().is_empty() {
        root.to_path_buf()
    } else {
        PathBuf::from(dst_dir)
    };
    if !within_workspace(root, &dst_path) {
        return Err("目标位置不在工作区内".into());
    }
    if !within_workspace(root, &src_path) || src_path == root {
        return Err("路径不在工作区内".into());
    }
    if src_path == dst_path {
        return Ok(src_path.to_string_lossy().to_string());
    }
    // 目录不能移入自身或其子目录
    if src_path.is_dir() && dst_path.starts_with(&src_path) {
        return Err("不能将目录移动到自身或其子目录".into());
    }
    fs::create_dir_all(&dst_path).map_err(|e| format!("创建目标目录失败: {e}"))?;
    // 目标位置重名时自动加序号（如 "xxx (2)"），文件内容/显示名保持不变
    let (base, ext) = if src_path.is_dir() {
        let name = src_path
            .file_name()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_default();
        (name, String::new())
    } else {
        let stem = src_path
            .file_stem()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_default();
        let ext = src_path
            .extension()
            .map(|e| format!(".{}", e.to_string_lossy()))
            .unwrap_or_else(|| ".json".into());
        (stem, ext)
    };
    let target = unique_path(&dst_path, &base, &ext);
    let is_dir = src_path.is_dir();
    // 从源父目录 __info.json 顺序列表中移除，追加到目标父目录
    let src_parent = src_path.parent().ok_or("无上级目录")?;
    let src_name = src_path
        .file_name()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_default();
    fs::rename(&src_path, &target).map_err(|e| format!("移动失败: {e}"))?;
    info_remove_child(src_parent, &src_name, is_dir);
    let dst_name = target
        .file_name()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_default();
    info_append_child(&dst_path, &dst_name, is_dir);
    Ok(target.to_string_lossy().to_string())
}

#[tauri::command(async)]
fn read_info(state: State<'_, WorkspaceState>, path: String) -> Result<InfoJson, String> {
    let root = workspace_root(&state)?;
    let p = PathBuf::from(&path);
    if p == root {
        return Ok(read_info_file(&p));
    }
    if !within_workspace(&root, &p) {
        return Err("路径不在工作区内".into());
    }
    Ok(read_info_file(&p))
}

#[tauri::command(async)]
fn save_info(
    state: State<'_, WorkspaceState>,
    path: String,
    data: InfoJson,
) -> Result<(), String> {
    let root = workspace_root(&state)?;
    let p = PathBuf::from(&path);
    if !within_workspace(&root, &p) {
        return Err("路径不在工作区内".into());
    }
    fs::create_dir_all(&p).map_err(|e| format!("创建目录失败: {e}"))?;
    // 与已有信息合并，避免丢失 order / collapsed 等字段
    let mut merged = read_info_file(&p);
    if data.name.is_some() {
        merged.name = data.name;
    }
    merged.description = data.description;
    if data.base_url.is_some() {
        merged.base_url = data.base_url;
    }
    if data.mock_port.is_some() {
        merged.mock_port = data.mock_port;
    }
    if data.deprecated.is_some() {
        merged.deprecated = data.deprecated;
    }
    write_pretty(&p.join(INFO_FILE), &merged)
}

/// 记录分组目录的开闭状态（写入该目录 __info.json 的 collapsed 字段），重开应用后按此状态显示
fn write_folder_collapsed(dir: &Path, collapsed: bool) -> Result<(), String> {
    let mut info = read_info_file(dir);
    info.collapsed = Some(collapsed);
    write_pretty(&dir.join(INFO_FILE), &info)
}

#[tauri::command(async)]
fn set_folder_collapsed(
    state: State<'_, WorkspaceState>,
    path: String,
    collapsed: bool,
) -> Result<(), String> {
    let root = workspace_root(&state)?;
    let p = PathBuf::from(&path);
    if !within_workspace(&root, &p) || !p.is_dir() {
        return Err("路径不是工作区内的目录".into());
    }
    write_folder_collapsed(&p, collapsed)
}

/// 记录工作区最近一次选中的接口：写入根目录 __info.json 的 selectedApi
/// （相对工作区根目录的路径），重开工作区时前端默认选中该接口；传空清除记录
#[tauri::command(async)]
fn set_workspace_selected_api(
    state: State<'_, WorkspaceState>,
    rel: Option<String>,
) -> Result<(), String> {
    let root = workspace_root(&state)?;
    let mut info = read_info_file(&root);
    info.selected_api = if rel.as_deref().map(str::trim).unwrap_or("").is_empty() {
        None
    } else {
        rel
    };
    write_pretty(&root.join(INFO_FILE), &info)
}

// ==================== 收藏 ====================

/// 读取接口主文件中的 uuid（旧文件可能没有，返回 None）
fn read_api_uuid(path: &Path) -> Option<String> {
    let content = fs::read_to_string(path).ok()?;
    let v: Value = serde_json::from_str(&content).ok()?;
    v.get("uuid")
        .and_then(|x| x.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(String::from)
}

/// 收集目录（或单个接口文件）下所有接口的 uuid，用于删除时清理收藏
fn collect_api_uuids(target: &Path) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    if target.is_dir() {
        let mut stack: Vec<PathBuf> = vec![target.to_path_buf()];
        while let Some(dir) = stack.pop() {
            let Ok(entries) = fs::read_dir(&dir) else { continue };
            for entry in entries.flatten() {
                let p = entry.path();
                let fname = entry.file_name().to_string_lossy().to_string();
                if fname.starts_with('.') {
                    continue;
                }
                if crate::is_real_dir(&p) {
                    stack.push(p);
                    continue;
                }
                if p.extension().map(|e| e == "json").unwrap_or(false) {
                    if let Some(u) = read_api_uuid(&p) {
                        if !out.contains(&u) {
                            out.push(u);
                        }
                    }
                }
            }
        }
    } else if let Some(u) = read_api_uuid(target) {
        out.push(u);
    }
    out
}

/// 从工作区根 __info.json 的 favorites 中移除指定 uuid（删除接口 / 分组时调用）
fn remove_favorites(root: &Path, uuids: &[String]) {
    if uuids.is_empty() {
        return;
    }
    let mut info = read_info_file(root);
    let before = info.favorites.len();
    info.favorites.retain(|u| !uuids.iter().any(|x| x == u));
    if info.favorites.len() != before {
        let _ = write_pretty(&root.join(INFO_FILE), &info);
    }
}

/// 校验并去重 uuid 列表（保持顺序）
fn sanitize_favorites(uuids: Vec<String>) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for u in uuids {
        let u = u.trim().to_string();
        if valid_uuid(&u) && !out.contains(&u) {
            out.push(u);
        }
    }
    out
}

/// 覆盖保存收藏列表（用于拖动排序 / 批量更新），返回去重后的列表
#[tauri::command(async)]
fn save_favorites(
    state: State<'_, WorkspaceState>,
    uuids: Vec<String>,
) -> Result<Vec<String>, String> {
    let root = workspace_root(&state)?;
    let list = sanitize_favorites(uuids);
    let mut info = read_info_file(&root);
    info.favorites = list.clone();
    write_pretty(&root.join(INFO_FILE), &info)?;
    Ok(list)
}

/// 收藏 / 取消收藏指定接口，返回操作后是否已收藏
#[tauri::command(async)]
fn toggle_favorite(
    state: State<'_, WorkspaceState>,
    uuid: String,
) -> Result<bool, String> {
    let root = workspace_root(&state)?;
    let uuid = uuid.trim().to_string();
    if !valid_uuid(&uuid) {
        return Err("无效的接口 uuid".into());
    }
    let mut info = read_info_file(&root);
    let now = if info.favorites.iter().any(|u| u == &uuid) {
        info.favorites.retain(|u| u != &uuid);
        false
    } else {
        info.favorites.push(uuid);
        true
    };
    write_pretty(&root.join(INFO_FILE), &info)?;
    Ok(now)
}

/// 标记 / 取消标记“已废弃”：接口写入其 JSON 文件的 deprecated 字段，
/// 分组写入其目录下 __info.json 的 deprecated 字段。返回新的废弃状态。
#[tauri::command(async)]
fn toggle_deprecated(
    state: State<'_, WorkspaceState>,
    path: String,
) -> Result<bool, String> {
    let root = workspace_root(&state)?;
    let target = PathBuf::from(&path);
    ensure_inside_workspace(&root, &target)?;

    if target.is_dir() {
        let mut info = read_info_file(&target);
        let next = !info.deprecated.unwrap_or(false);
        info.deprecated = Some(next);
        write_pretty(&target.join(INFO_FILE), &info)?;
        Ok(next)
    } else {
        let content = fs::read_to_string(&target).map_err(|e| format!("读取失败: {e}"))?;
        let mut v: Value =
            serde_json::from_str(&content).map_err(|e| format!("JSON 解析失败: {e}"))?;
        let cur = v.get("deprecated").and_then(|d| d.as_bool()).unwrap_or(false);
        let next = !cur;
        if let Some(obj) = v.as_object_mut() {
            obj.insert("deprecated".into(), Value::Bool(next));
        }
        write_pretty(&target, &v)?;
        Ok(next)
    }
}

#[tauri::command]
fn get_app_version() -> String {
    env!("CARGO_PKG_VERSION").to_string()
}


// ==================== 全局环境变量命令 ====================

#[tauri::command(async)]
fn read_envs(state: State<'_, WorkspaceState>) -> Result<EnvStore, String> {
    let root = workspace_root(&state)?;
    Ok(read_env_file(&root))
}

#[tauri::command(async)]
fn save_envs(state: State<'_, WorkspaceState>, data: EnvStore) -> Result<(), String> {
    let root = workspace_root(&state)?;
    write_pretty(&root.join(ENV_FILE), &data)
}

// ==================== 入口 ====================

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .manage(WorkspaceState::default())
        .manage(MockRunState::default())
        .manage(crate::sync_server::SyncServerState::default())
        .manage(crate::tray::WindowLifecycle::default())
        .setup(|app| {
            crate::tray::setup_tray(app)?;
            crate::sync_server::apply_sync_server(app.handle());
            // 启动后异步检查 GitHub Releases（延迟 3 秒避免与启动抢资源，失败静默）
            let handle = app.handle().clone();
            tauri::async_runtime::spawn(async move {
                tokio::time::sleep(std::time::Duration::from_secs(3)).await;
                crate::tray::tray_check_update(&handle);
            });
            Ok(())
        })
        .on_window_event(|window, event| {
            if window.label() != crate::tray::MAIN_WINDOW_LABEL {
                return;
            }
            match event {
                // 点击窗口关闭按钮 -> 隐藏到托盘（而非退出），并开始计时：长时间隐藏后销毁 WebView 释放内存
                tauri::WindowEvent::CloseRequested { api, .. } => {
                    let exiting = window
                        .app_handle()
                        .try_state::<TrayState>()
                        .map(|s| s.exiting.load(Ordering::Relaxed))
                        .unwrap_or(false);
                    if !exiting {
                        api.prevent_close();
                        let _ = window.hide();
                        crate::tray::on_main_window_hidden(window.app_handle());
                    }
                }
                tauri::WindowEvent::Destroyed => {
                    crate::tray::on_main_window_destroyed(window.app_handle());
                }
                _ => {}
            }
        })
        .invoke_handler(tauri::generate_handler![
            load_settings,
            crate::sync_server::sync_server_status,
            save_settings,
            crate::tray::set_language,
            crate::tray::set_display_mode,
            get_workspace,
            open_workspace,
            get_recent_workspaces,
            pick_workspace,
            workspace_is_empty,
            has_workspace_info,
            crate::demo::create_demo,
            crate::import::import_postman,
            crate::import::import_openapi,
            crate::import::import_apifox,
            crate::import::import_apipost,
            crate::import::import_raml,
            crate::import::import_wadl,
            crate::import::import_har,
            crate::import::import_yapi,
            crate::import::import_eolink,
            crate::import::import_insomnia,
            crate::import::import_jmeter,
            crate::import::import_apidoc,
            crate::import::import_extra,
            crate::markdown::render_api_markdown,
            crate::markdown::render_group_markdown,
            crate::markdown::render_markdown,
            crate::markdown::export_api_markdown,
            crate::prescript::run_prescript,
            crate::prescript::get_global_vars,
            crate::prescript::set_global_vars,
            crate::import::import_markdown,
            crate::export::export_selection,
            vcs_info,
            vcs_sync,
            vcs_commit_push,
            read_tree,
            read_api,
            save_api,
            save_api_version,
            list_versions,
            get_current_version,
            read_api_version,
            restore_api_version,
            save_object_version,
            list_object_versions,
            read_object_version,
            create_api,
            create_folder,
            rename_entry,
            copy_entry,
            move_entry,
            delete_entry,
            read_info,
            save_info,
            set_folder_collapsed,
            set_workspace_selected_api,
            reorder_children,
            toggle_deprecated,
            net_send,
            save_favorites,
            toggle_favorite,
            read_envs,
            save_envs,
            crate::tray::update_tray_env,
            get_app_version,
            crate::update::check_update,
            crate::request::send_request,
            crate::request::pick_file,
            crate::history::save_history,
            crate::history::history_records,
            crate::history::history_detail,
            crate::history::history_days,
            crate::history::history_clear,
            crate::history::save_example,
            crate::history::list_examples,
            crate::history::read_example,
            crate::history::delete_example,
            crate::history::rename_example,
            crate::history::export_examples_http,
            crate::mock::mock_start,
            crate::mock::mock_stop,
            crate::mock::mock_status,
            crate::mock::list_custom_mocks,
            crate::mock::save_custom_mock,
            crate::mock::delete_custom_mock,
            crate::objects::list_objects,
            crate::objects::save_objects,
            crate::objects::gen_data,
            crate::objects::list_gen_logs,
            crate::objects::import_json_object,
            crate::objects::import_ddl,
            crate::objects::object_usage,
            mock_reload,
            crate::mock::mock_reload_api,
            crate::tray::flush_done,
            crate::tray::take_pending_tray_events
        ])
        .build(tauri::generate_context!())
        .expect("error while running tauri application")
        .run(|app, event| match event {
            // 主窗口长时间隐藏后会被销毁：最后一个窗口关闭时阻止退出，保持托盘与 Mock 服务运行；
            // 托盘「退出」走 app.exit(0)（code 为 Some）且已置 exiting 标志，正常退出
            tauri::RunEvent::ExitRequested { code, api, .. } => {
                let exiting = app
                    .try_state::<TrayState>()
                    .map(|s| s.exiting.load(Ordering::Relaxed))
                    .unwrap_or(false);
                if code.is_none() && !exiting {
                    api.prevent_exit();
                }
            }
            // macOS 点击 Dock 图标：窗口隐藏或已销毁时重新显示（必要时重建）
            #[cfg(target_os = "macos")]
            tauri::RunEvent::Reopen {
                has_visible_windows,
                ..
            } => {
                if !has_visible_windows {
                    crate::tray::show_main_window(app);
                }
            }
            _ => {}
        });
}

#[cfg(test)]
#[path = "lib_test.rs"]
mod tests;
