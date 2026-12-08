import { memo } from "react";
import { useT } from "../../i18n";
import { MockStatus, UpdateInfo } from "../../types";
import { Icon } from "../../components/Icon";

/**
 * 右侧内容区底栏（与侧栏底部工具条同高、连成一条）：右下角放新版本角标与 Mock 开关。
 * 两者都不显示时不渲染。
 */
interface Props {
  updateInfo: UpdateInfo | null;
  enableMock: boolean;
  mockPort: number;
  mock: MockStatus;
  onToggleMock: () => void;
  onOpenUpdate: () => void;
  onToast: (msg: string) => void;
}

export const AppFooter = memo(function AppFooter({
  updateInfo,
  enableMock,
  mockPort,
  mock,
  onToggleMock,
  onOpenUpdate,
  onToast,
}: Props) {
  const t = useT();
  const hasUpdate = !!updateInfo?.hasUpdate;
  if (!enableMock && !hasUpdate) return null;
  return (
    <div className="app-footer" onContextMenu={(e) => e.preventDefault()}>
      <div className="app-footer-spacer" />
      {hasUpdate && (
        <button className="update-badge" title={t("update.badgeTip")} onClick={onOpenUpdate}>
          {t("update.badge")}
        </button>
      )}
      {enableMock && (
        <div className="footer-mock">
          <span className="footer-mock-label">{t("toolbar.mockLabel", { port: mockPort })}</span>
          <button
            className={`switch small ${mock.running ? "on" : ""}`}
            onClick={onToggleMock}
            title={t("toolbar.mockToggleTip", { port: mockPort })}
            aria-label={t("toolbar.mockToggleTip", { port: mockPort })}
          />
          <span className={`footer-mock-status${mock.running ? " on" : ""}`}>
            {mock.running ? t("toolbar.mockRunning", { count: mock.routeCount }) : t("toolbar.mockStopped")}
          </span>
          {mock.running && mock.url && (
            <button
              className="icon-btn"
              onClick={() => {
                // 默认复制 /mock-list 接口地址（列出所有 mock 路由）
                void navigator.clipboard
                  .writeText(`${mock.url}/mock-list`)
                  .then(() => onToast(t("toolbar.mockAddrCopied")))
                  .catch(() => onToast(t("toolbar.mockAddrCopyFailed")));
              }}
              title={t("toolbar.mockAddrTip", { url: mock.url })}
              aria-label={t("toolbar.mockAddrTip", { url: mock.url })}
            >
              <Icon name="copy" />
            </button>
          )}
        </div>
      )}
    </div>
  );
});
