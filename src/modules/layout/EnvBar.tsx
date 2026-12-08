import { memo } from "react";
import { useT } from "../../i18n";
import { EnvStore } from "../../types";
import { Icon } from "../../components/Icon";

/**
 * 标签页行最右侧：环境切换 / 当前环境变量 / 环境管理 / 刷新。
 */
interface Props {
  envs: EnvStore;
  onSwitchEnv: (name: string) => void;
  onOpenEnvValue: () => void;
  onOpenEnvModal: () => void;
  onRefresh: () => void;
}

export const EnvBar = memo(function EnvBar({ envs, onSwitchEnv, onOpenEnvValue, onOpenEnvModal, onRefresh }: Props) {
  const t = useT();
  const activeEnv = envs.environments.find((e) => e.name === envs.active);
  const valueTip = activeEnv ? t("toolbar.envManageTip", { name: activeEnv.name }) : t("toolbar.envPickTip");
  return (
    <div className="env-bar">
      <select
        className="env-select"
        value={envs.active || ""}
        onChange={(e) => onSwitchEnv(e.target.value)}
        title={t("toolbar.envTip")}
        aria-label={t("toolbar.env")}
      >
        <option value="">{t("toolbar.noEnv")}</option>
        {envs.environments.map((e) => (
          <option key={e.name} value={e.name}>
            {e.name}
          </option>
        ))}
      </select>
      <button className="icon-btn" disabled={!activeEnv} title={valueTip} aria-label={valueTip} onClick={onOpenEnvValue}>
        <Icon name="list" />
      </button>
      <button className="icon-btn" title={t("toolbar.envsTip")} aria-label={t("toolbar.envsTip")} onClick={onOpenEnvModal}>
        <Icon name="earth" />
      </button>
      <span className="env-bar-sep" />
      <button className="icon-btn" title={t("toolbar.refresh")} aria-label={t("toolbar.refresh")} onClick={onRefresh}>
        <Icon name="refresh" />
      </button>
    </div>
  );
});
