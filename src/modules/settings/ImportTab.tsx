import { useEffect, useState } from "react";
import { REQUIRED_IMPORT_FORMATS, SyncServerStatus } from "../../types";
import { syncServerStatus } from "../../commands";
import { useT } from "../../i18n";
import { FormatIcon } from "../layout/FormatSelect";
import { IMPORT_FORMATS } from "./constants";
import { SettingsSection } from "./Section";
import { Switch } from "./Switch";
import { SettingsTabProps } from "./types";

/** 导入：总开关、各格式可用性 */
export function ImportTab({ settings, patch }: SettingsTabProps) {
  const t = useT();

  return (
    <SettingsSection id="import" titleKey="settings.nav.import">
      <div className="settings-feature">
        <div className="settings-row settings-toggle-row">
          <span className="settings-label">{t("settings.importEnabled")}</span>
          <Switch
            checked={settings.importEnabled !== false}
            onChange={(v) => patch({ importEnabled: v })}
          />
        </div>
        <div className="settings-desc">{t("settings.importTypesDesc")}</div>
        <div className="settings-format-list">
          {IMPORT_FORMATS.map((f) => {
            const required = REQUIRED_IMPORT_FORMATS.includes(f.value);
            return (
              <div className="settings-format-row" key={f.value}>
                <span className="settings-format-name">
                  <FormatIcon value={f.value} className="settings-format-icon" />
                  {t(f.labelKey)}
                </span>
                {required ? (
                  <span className="settings-required">{t("settings.required")}</span>
                ) : (
                  <Switch
                    checked={settings.importTypes[f.value] !== false}
                    onChange={(v) =>
                      patch({
                        importTypes: { ...settings.importTypes, [f.value]: v },
                      })
                    }
                  />
                )}
              </div>
            );
          })}
        </div>
      </div>

      <IdeSyncFeature settings={settings} patch={patch} />
    </SettingsSection>
  );
}

/** IDE 插件同步服务：开关、端口（失焦 / 回车时保存，避免逐键重启服务）、运行状态 */
function IdeSyncFeature({ settings, patch }: SettingsTabProps) {
  const t = useT();
  const [port, setPort] = useState(String(settings.syncServerPort || 5051));
  const [status, setStatus] = useState<SyncServerStatus | null>(null);

  useEffect(() => setPort(String(settings.syncServerPort || 5051)), [settings.syncServerPort]);

  // 设置保存后后端会重启服务，稍后再取状态
  useEffect(() => {
    const timer = window.setTimeout(() => {
      syncServerStatus().then(setStatus).catch(() => setStatus(null));
    }, 300);
    return () => window.clearTimeout(timer);
  }, [settings.syncServer, settings.syncServerPort]);

  const commitPort = () => {
    const n = Number(port.replace(/\D/g, ""));
    if (n >= 1 && n <= 65535) {
      if (n !== settings.syncServerPort) patch({ syncServerPort: n });
    } else {
      setPort(String(settings.syncServerPort || 5051));
    }
  };

  let statusText = t("settings.ideSyncStopped");
  if (status?.error) statusText = t("settings.ideSyncError", { err: status.error });
  else if (status?.running && status.port)
    statusText = t("settings.ideSyncRunning", { url: `http://127.0.0.1:${status.port}/api/sync/openapi` });

  return (
    <div className="settings-feature">
      <div className="settings-feature-head">
        <span className="settings-feature-name">{t("settings.ideSync")}</span>
        <Switch checked={settings.syncServer} onChange={(v) => patch({ syncServer: v })} />
      </div>
      <div className="settings-feature-desc">{t("settings.ideSyncDesc")}</div>
      <div className="settings-row settings-port-row">
        <span className="settings-label">{t("settings.ideSyncPort")}</span>
        <input
          className="settings-port-input"
          type="number"
          min={1}
          max={65535}
          value={port}
          disabled={!settings.syncServer}
          onChange={(e) => setPort(e.target.value)}
          onBlur={commitPort}
          onKeyDown={(e) => {
            if (e.key === "Enter") commitPort();
          }}
        />
      </div>
      {settings.syncServer && <div className="settings-feature-desc">{statusText}</div>}
    </div>
  );
}
