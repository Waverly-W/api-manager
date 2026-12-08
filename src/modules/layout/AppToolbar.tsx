import { useT } from "../../i18n";
import { UpdateInfo } from "../../types";
import logoUrl from "../../assets/logo.svg";

/**
 * 落地页（未打开工作目录）的简约顶栏：Logo + 新版本角标 + 标语。
 * 打开工作目录后不再有顶栏：项目切换在侧栏「接口管理」右侧，环境 / 刷新在标签页行最右，
 * Mock 开关与新版本角标在右下角底栏。
 */
interface AppToolbarProps {
  version: string;
  updateInfo: UpdateInfo | null;
  onOpenUpdate: () => void;
}

export function AppToolbar({ version, updateInfo, onOpenUpdate }: AppToolbarProps) {
  const t = useT();
  return (
    <div className="toolbar">
      <div className="logo">
        <img className="logo-img" src={logoUrl} alt="API Manager" />
        <span>API Manager</span>
        {updateInfo?.hasUpdate && (
          <button className="update-badge" title={t("update.badgeTip")} onClick={onOpenUpdate}>
            {t("update.badge")}
          </button>
        )}
      </div>
      <div className="toolbar-spacer" />
      <span className="toolbar-tagline">
        {t("start.tagline")} · v{version}
      </span>
    </div>
  );
}
