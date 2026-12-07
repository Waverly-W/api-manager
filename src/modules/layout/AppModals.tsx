import { lazy, Suspense } from "react";
import { useT } from "../../i18n";
import {
  openExternal,
  type ExportFormat,
  type MarkdownDoc,
} from "../../commands";
import {
  ApiFile,
  AppSettings,
  EnvStore,
  EnvVariable,
  Environment,
  TreeNode,
  UpdateInfo,
  VersionInfo,
} from "../../types";
import { Modal } from "./Modal";
import { Icon } from "../../components/Icon";
import iconHttp from "../../assets/icon-http.png";
import iconWs from "../../assets/icon-websocket.png";
import iconSocketIo from "../../assets/icon-socketio.png";
import iconGql from "../../assets/icon-graphql.png";
import iconWebdav from "../../../asserts/icon/WebDAV.png";
import iconWebhook from "../../../asserts/icon/webhook.png";
import iconMcp from "../../../asserts/icon/mcp.png";
import iconTcp from "../../../asserts/icon/TCP.png";
import iconUdp from "../../../asserts/icon/UDP.png";
import iconMq from "../../../asserts/icon/MQ.png";

// 弹窗组件按需懒加载：仅在对应弹窗打开时才下载对应 chunk
const MarkdownModal = lazy(() => import("../markdown/MarkdownModal").then((m) => ({ default: m.MarkdownModal })));
const ExportModal = lazy(() => import("../export/ExportModal").then((m) => ({ default: m.ExportModal })));
const SettingsModal = lazy(() => import("../settings/SettingsModal").then((m) => ({ default: m.SettingsModal })));
const StatsModal = lazy(() => import("../stat/StatsModal").then((m) => ({ default: m.StatsModal })));
const VersionModal = lazy(() => import("../version/VersionModal").then((m) => ({ default: m.VersionModal })));
const EnvModal = lazy(() => import("../env/EnvModal").then((m) => ({ default: m.EnvModal })));
const EnvValueModal = lazy(() => import("../env/EnvValueModal").then((m) => ({ default: m.EnvValueModal })));

/** 通用弹窗状态（新建接口/新建分组/重命名/删除/分组信息/演示案例询问） */
export interface ModalState {
  type: "newApi" | "newFolder" | "rename" | "delete" | "info" | "demo";
  parent: string;
  target?: TreeNode;
}

/** 分组信息编辑表单 */
export interface InfoForm {
  name: string;
  description: string;
}

export const emptyInfoForm = (): InfoForm => ({
  name: "",
  description: "",
});

/** 全部弹窗 / 浮层：Toast、通知、右键菜单、版本/统计/更新/文档/导出/设置/环境/通用弹窗、导出遮罩 */
interface AppModalsProps {
  toast: string | null;
  notify: { title: string; body: string } | null;
  emptyMenu: { x: number; y: number } | null;
  versionModal: { api: ApiFile; versions: VersionInfo[] } | null;
  statsNode: TreeNode | null;
  showUpdateModal: boolean;
  updateInfo: UpdateInfo | null;
  mdView: { node: TreeNode; doc: MarkdownDoc } | null;
  exportOpen: boolean;
  exportPreselect: string[] | undefined;
  exporting: boolean;
  tree: TreeNode | null;
  defaultFormat: ExportFormat;
  settings: AppSettings;
  settingsOpen: boolean;
  appVersion: string;
  workspaceName: string;
  envModal: boolean;
  envs: EnvStore;
  envValue: boolean;
  activeEnv: Environment | undefined;
  modal: ModalState | null;
  modalText: string;
  modalPath: string;
  modalProtocol: "http" | "webhook" | "websocket" | "graphql" | "socketio" | "webdav" | "mcp" | "tcp" | "udp" | "mq";
  infoForm: InfoForm;
  demoTypes: Record<string, boolean>;
  workspace: string | null;
  onCloseNotify: () => void;
  onEmptyMenuAction: (action: "newApi" | "newFolder") => void;
  onCloseVersionModal: () => void;
  onVersionRestored: (path: string, version: number) => void;
  onCloseStats: () => void;
  onCloseUpdate: () => void;
  onCloseMarkdown: () => void;
  onExportMarkdown: (format: "md" | "html") => Promise<void>;
  onCloseExport: () => void;
  onExport: (paths: string[], format: ExportFormat) => Promise<void>;
  onCloseSettings: () => void;
  onSaveWorkspaceName: (name: string) => Promise<void>;
  onSaveSettings: (s: AppSettings) => void;
  onCloseEnvModal: () => void;
  onSaveEnv: (data: EnvStore) => void;
  onCloseEnvValue: () => void;
  onSaveEnvValues: (variables: EnvVariable[]) => void;
  onCloseModal: () => void;
  onModalTextChange: (v: string) => void;
  onModalPathChange: (v: string) => void;
  onModalProtocolChange: (v: "http" | "webhook" | "websocket" | "graphql" | "socketio" | "webdav" | "mcp" | "tcp" | "udp" | "mq") => void;
  onInfoFormChange: (f: InfoForm) => void;
  onToggleDemoKind: (kind: string, enabled: boolean) => void;
  onDoNewApi: () => void;
  onDoNewFolder: () => void;
  onDoRename: () => void;
  onDoDelete: () => void;
  onDoSaveInfo: () => void;
  onCloseDemoModal: (types: string[]) => void;
}

export function AppModals({
  toast,
  notify,
  emptyMenu,
  versionModal,
  statsNode,
  showUpdateModal,
  updateInfo,
  mdView,
  exportOpen,
  exportPreselect,
  exporting,
  tree,
  defaultFormat,
  settings,
  settingsOpen,
  appVersion,
  workspaceName,
  envModal,
  envs,
  envValue,
  activeEnv,
  modal,
  modalText,
  modalPath,
  modalProtocol,
  infoForm,
  demoTypes,
  workspace,
  onCloseNotify,
  onEmptyMenuAction,
  onCloseVersionModal,
  onVersionRestored,
  onCloseStats,
  onCloseUpdate,
  onCloseMarkdown,
  onExportMarkdown,
  onCloseExport,
  onExport,
  onCloseSettings,
  onSaveWorkspaceName,
  onSaveSettings,
  onCloseEnvModal,
  onSaveEnv,
  onCloseEnvValue,
  onSaveEnvValues,
  onCloseModal,
  onModalTextChange,
  onModalPathChange,
  onModalProtocolChange,
  onInfoFormChange,
  onToggleDemoKind,
  onDoNewApi,
  onDoNewFolder,
  onDoRename,
  onDoDelete,
  onDoSaveInfo,
  onCloseDemoModal,
}: AppModalsProps) {
  const t = useT();
  /** 空目录演示案例的类型清单（复选框，默认全部勾选，勾选的才会生成） */
  const demoKinds = [
    { kind: "http", label: t("editor.httpType"), icon: iconHttp },
    { kind: "webhook", label: t("editor.webhookType"), icon: iconWebhook },
    { kind: "websocket", label: t("editor.wsType"), icon: iconWs },
    { kind: "socketio", label: t("editor.socketIoType"), icon: iconSocketIo },
    { kind: "graphql", label: t("editor.graphqlType"), icon: iconGql },
    { kind: "webdav", label: t("editor.webdavType"), icon: iconWebdav },
    { kind: "mcp", label: t("editor.mcpType"), icon: iconMcp },
    { kind: "tcp", label: t("editor.tcpType"), icon: iconTcp },
    { kind: "udp", label: t("editor.udpType"), icon: iconUdp },
    { kind: "mq", label: t("editor.mqType"), icon: iconMq },
    { kind: "object", label: t("modal.demoObject"), icon: null },
  ] as const;
  const checkedDemoKinds = demoKinds.filter((k) => demoTypes[k.kind]).map((k) => k.kind);
  return (
    <Suspense fallback={null}>
      {toast && <div className="toast">{toast}</div>}

      {notify && (
        <div className="notify-pop" role="alert">
          <div className="notify-pop-head">
            <span className="notify-pop-title">
              <Icon name="warning" /> {notify.title}
            </span>
            <button
              className="notify-pop-close"
              onClick={onCloseNotify}
              title={t("common.close")}
              aria-label={t("common.close")}
            >
              <Icon name="close" />
            </button>
          </div>
          <pre className="notify-pop-body">{notify.body}</pre>
        </div>
      )}

      {emptyMenu && (
        <div className="node-ctx-menu" style={{ left: emptyMenu.x, top: emptyMenu.y }}>
          <button onClick={() => onEmptyMenuAction("newApi")}>
            <Icon name="api" />
            {t("sidebar.newApi")}
          </button>
          <button onClick={() => onEmptyMenuAction("newFolder")}>
            <Icon name="folderPlus" />
            {t("sidebar.newFolder")}
          </button>
        </div>
      )}

      {versionModal && (
        <VersionModal
          api={versionModal.api}
          versions={versionModal.versions}
          onRestored={onVersionRestored}
          onClose={onCloseVersionModal}
        />
      )}

      {statsNode && <StatsModal node={statsNode} onClose={onCloseStats} />}

      {showUpdateModal && updateInfo && (
        <Modal
          icon="fireworks"
          title={t("update.title")}
          onClose={onCloseUpdate}
          footer={
            <>
              <button className="btn" onClick={onCloseUpdate}>
                {t("update.later")}
              </button>
              <button
                className="btn primary"
                onClick={() => {
                  openExternal(updateInfo.url || "https://github.com/freewu/api-manager/releases");
                }}
              >
                {t("update.download")}
              </button>
            </>
          }
        >
          <div className="update-desc">
            {t("update.desc", {
              current: updateInfo.current,
              latest: updateInfo.latest,
            })}
          </div>
        </Modal>
      )}

      {mdView && (
        <MarkdownModal
          name={mdView.doc.name}
          html={mdView.doc.html}
          md={mdView.doc.md}
          onSave={onExportMarkdown}
          onClose={onCloseMarkdown}
        />
      )}

      {exportOpen && (
        <ExportModal
          tree={tree}
          preselect={exportPreselect}
          defaultFormat={defaultFormat}
          settings={settings}
          onExport={onExport}
          onClose={onCloseExport}
        />
      )}

      {settingsOpen && (
        <SettingsModal
          settings={settings}
          appVersion={appVersion}
          vcs={null} // 同步远程设置暂时隐藏
          workspaceName={workspaceName}
          onSaveWorkspaceName={onSaveWorkspaceName}
          onClose={onCloseSettings}
          onSave={onSaveSettings}
        />
      )}

      {envModal && <EnvModal envs={envs} onClose={onCloseEnvModal} onSave={onSaveEnv} />}

      {envValue && activeEnv && (
        <EnvValueModal
          name={activeEnv.name}
          variables={activeEnv.variables}
          onSave={onSaveEnvValues}
          onClose={onCloseEnvValue}
          maskClassName="modal-mask-top"
        />
      )}

      {modal?.type === "newApi" && (
        <Modal
          icon="api"
          title={t("modal.newApi")}
          className="modal-newapi"
          onClose={onCloseModal}
          footer={
            <>
              <button className="btn" onClick={onCloseModal}>{t("common.cancel")}</button>
              <button className="btn primary" onClick={onDoNewApi}>{t("modal.create")}</button>
            </>
          }
        >
          <label>
            {t("modal.apiName")}
            <input
              autoFocus
              value={modalText}
              onChange={(e) => onModalTextChange(e.target.value)}
              onKeyDown={(e) => e.key === "Enter" && onDoNewApi()}
              placeholder={t("modal.apiNamePlaceholder")}
            />
          </label>
          <label>
            {t("modal.saveTo")}
            <input value={modal.parent || workspace!} disabled style={{ opacity: 0.6 }} />
          </label>
          <div className="protocol-field">
            <span className="protocol-field-label">{t("editor.protocol")}</span>
            <div className="protocol-radios">
              {(
                [
                  { value: "http", label: t("editor.httpType"), icon: iconHttp },
                  { value: "webhook", label: t("editor.webhookType"), icon: iconWebhook },
                  { value: "websocket", label: t("editor.wsType"), icon: iconWs },
                  { value: "socketio", label: t("editor.socketIoType"), icon: iconSocketIo },
                  { value: "graphql", label: t("editor.graphqlType"), icon: iconGql },
                  { value: "webdav", label: t("editor.webdavType"), icon: iconWebdav },
                  { value: "mcp", label: t("editor.mcpType"), icon: iconMcp },
                  { value: "tcp", label: t("editor.tcpType"), icon: iconTcp },
                  { value: "udp", label: t("editor.udpType"), icon: iconUdp },
                  { value: "mq", label: t("editor.mqType"), icon: iconMq },
                ] as const
              ).map((o) => (
                <label
                  key={o.value}
                  className={`protocol-radio${modalProtocol === o.value ? " active" : ""}`}
                  title={o.label}
                >
                  <input
                    type="radio"
                    name="api-protocol"
                    checked={modalProtocol === o.value}
                    onChange={() =>
                      onModalProtocolChange(
                        o.value as
                          | "http"
                          | "webhook"
                          | "websocket"
                          | "graphql"
                          | "socketio"
                          | "webdav"
                          | "mcp"
                          | "tcp"
                          | "udp"
                          | "mq"
                      )
                    }
                  />
                  <img className="protocol-radio-icon" src={o.icon} alt="" />
                  <span className="protocol-radio-name">{o.label}</span>
                </label>
              ))}
            </div>
          </div>
          {modalProtocol === "tcp" || modalProtocol === "udp" || modalProtocol === "mq" ? (
            <div className="modal-tip">{t("modal.netPathTip")}</div>
          ) : (
            <>
              <label>
                {t("modal.apiPath")}
                <input
                  value={modalPath}
                  onChange={(e) => onModalPathChange(e.target.value)}
                  onKeyDown={(e) => e.key === "Enter" && onDoNewApi()}
                  placeholder={modalProtocol === "graphql" ? "/graphql" : modalProtocol === "mcp" ? "/mcp" : "/v1/users"}
                />
              </label>
              <div className="modal-tip">{t("modal.pathTip")}</div>
            </>
          )}
        </Modal>
      )}

      {modal?.type === "newFolder" && (
        <Modal
          icon="folderPlus"
          title={t("modal.newFolder")}
          onClose={onCloseModal}
          footer={
            <>
              <button className="btn" onClick={onCloseModal}>{t("common.cancel")}</button>
              <button className="btn primary" onClick={onDoNewFolder}>{t("modal.create")}</button>
            </>
          }
        >
          <label>
            {t("modal.folderName")}
            <input
              autoFocus
              value={modalText}
              onChange={(e) => onModalTextChange(e.target.value)}
              onKeyDown={(e) => e.key === "Enter" && onDoNewFolder()}
              placeholder={t("modal.folderNamePlaceholder")}
            />
          </label>
          <label>
            {t("modal.saveTo")}
            <input value={modal.parent || workspace!} disabled style={{ opacity: 0.6 }} />
          </label>
        </Modal>
      )}

      {modal?.type === "rename" && modal.target && (
        <Modal
          icon="edit"
          title={t("common.rename")}
          onClose={onCloseModal}
          footer={
            <>
              <button className="btn" onClick={onCloseModal}>{t("common.cancel")}</button>
              <button className="btn primary" onClick={onDoRename}>{t("common.confirm")}</button>
            </>
          }
        >
          <label>
            {t("modal.newName")}
            <input
              autoFocus
              value={modalText}
              onChange={(e) => onModalTextChange(e.target.value)}
              onKeyDown={(e) => e.key === "Enter" && onDoRename()}
            />
          </label>
          {modal.target.kind === "api" && (
            <>
              <label>
                {t("modal.apiPath")}
                <input
                  value={modalPath}
                  onChange={(e) => onModalPathChange(e.target.value)}
                  onKeyDown={(e) => e.key === "Enter" && onDoRename()}
                  placeholder="/v1/users"
                />
              </label>
              <div className="modal-tip">{t("modal.pathTip")}</div>
            </>
          )}
        </Modal>
      )}

      {modal?.type === "delete" && modal.target && (
        <Modal
          icon="delete"
          title={t("modal.confirmDelete")}
          onClose={onCloseModal}
          footer={
            <>
              <button className="btn" onClick={onCloseModal}>{t("common.cancel")}</button>
              <button className="btn danger" onClick={onDoDelete}>{t("common.delete")}</button>
            </>
          }
        >
          <div style={{ fontSize: 13, color: "var(--text-dim)" }}>
            {modal.target.kind === "folder"
              ? t("modal.deleteFolderText", { name: modal.target.name })
              : t("modal.deleteText", { name: modal.target.name })}
            {modal.target.kind === "folder" && (
              <div style={{ marginTop: 6 }}>{t("modal.deleteFolderWarning")}</div>
            )}
          </div>
        </Modal>
      )}
      {modal?.type === "demo" && (
        <Modal
          className="modal-demo"
          title={t("modal.demoTitle")}
          onClose={() => onCloseDemoModal([])}
          footer={
            <>
              <button className="btn" onClick={() => onCloseDemoModal([])}>
                {t("modal.demoSkip")}
              </button>
              <button className="btn primary" onClick={() => onCloseDemoModal(checkedDemoKinds)}>
                {t("common.confirm")}
              </button>
            </>
          }
        >
          <div style={{ fontSize: 13, color: "var(--text-dim)", lineHeight: 1.7 }}>
            {t("modal.demoDesc")}
          </div>
          <div className="demo-types-title">{t("modal.demoPick")}</div>
          <div className="demo-types">
            {demoKinds.map((k) => (
              <label key={k.kind} className="demo-type-row">
                <input
                  type="checkbox"
                  checked={!!demoTypes[k.kind]}
                  onChange={(e) => onToggleDemoKind(k.kind, e.target.checked)}
                />
                {k.icon ? (
                  <img className="demo-type-icon" src={k.icon} alt="" />
                ) : (
                  <span className="demo-type-icon demo-type-icon-obj" aria-hidden="true">
                    <Icon name="cube" />
                  </span>
                )}
                <span className="demo-type-name">{k.label}</span>
              </label>
            ))}
          </div>
          <div style={{ fontSize: 12, color: "var(--text-faint)", marginTop: 8 }}>
            {t("modal.demoPickHint")}
          </div>
        </Modal>
      )}
      {modal?.type === "info" && modal.target && (
        <Modal
          icon="editInfo"
          title={`${t("modal.groupInfo")} - ${modal.target.name}`}
          onClose={onCloseModal}
          footer={
            <>
              <button className="btn" onClick={onCloseModal}>{t("common.cancel")}</button>
              <button className="btn primary" onClick={onDoSaveInfo}>{t("common.save")}</button>
            </>
          }
        >
          <label>
            {t("modal.name")}
            <input
              autoFocus
              value={infoForm.name}
              onChange={(e) => onInfoFormChange({ ...infoForm, name: e.target.value })}
              placeholder={t("modal.namePlaceholder")}
            />
          </label>
          <label>
            {t("modal.description")}
            <textarea
              value={infoForm.description}
              onChange={(e) => onInfoFormChange({ ...infoForm, description: e.target.value })}
              placeholder={t("modal.descPlaceholder")}
            />
          </label>
        </Modal>
      )}
      {exporting && (
        <div className="export-mask">
          <div className="export-mask-box">
            <span className="export-spinner" aria-hidden="true" />
            <span className="export-mask-text">{t("export.busy")}</span>
          </div>
        </div>
      )}
    </Suspense>
  );
}
