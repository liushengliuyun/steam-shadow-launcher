import { useEffect, useState } from "react";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { useI18n } from "../i18n";
import { useApp } from "../state/store";
import {
  api,
  SANDBOXIE_PROGRESS_EVENT,
  type SandboxieDownloadProgress,
} from "../api/tauri";

interface Props {
  open: boolean;
  onClose(): void;
  onInstalled?(): void;
}

const fmtMB = (bytes: number) => (bytes / (1024 * 1024)).toFixed(1);

export function SandboxieInstallModal({ open, onClose, onInstalled }: Props) {
  const { t } = useI18n();
  const downloadAndInstall = useApp((s) => s.downloadAndInstallSandboxie);
  const [stage, setStage] = useState<"confirm" | "running" | "done" | "failed">("confirm");
  const [progress, setProgress] = useState<SandboxieDownloadProgress | null>(null);
  const [errMsg, setErrMsg] = useState<string | null>(null);
  const [source, setSource] = useState<"bundled" | "download" | null>(null);

  useEffect(() => {
    if (!open) return;
    // Installing does NOT require the launcher itself to run elevated: the
    // installer is launched through a UAC prompt (`ShellExecute runas`), so the
    // launcher process stays unelevated. That matters because an elevated
    // launcher makes Sandboxie's Start.exe hang later on.
    setStage("confirm");
    setProgress(null);
    setErrMsg(null);
    (async () => {
      try {
        const src = await api.sandboxieInstallerSource();
        setSource(src.kind);
      } catch {
        setSource(null);
      }
    })();
  }, [open]);

  useEffect(() => {
    if (!open) return;
    let un: UnlistenFn | null = null;
    listen<SandboxieDownloadProgress>(SANDBOXIE_PROGRESS_EVENT, (e) => {
      setProgress(e.payload);
    }).then((fn) => {
      un = fn;
    });
    return () => {
      if (un) un();
    };
  }, [open]);

  if (!open) return null;

  const start = async () => {
    setStage("running");
    setProgress({ phase: "resolving", downloaded: 0, total: null, percent: null, name: null });
    try {
      const ok = await downloadAndInstall();
      if (ok) {
        setStage("done");
        onInstalled?.();
      } else {
        setStage("failed");
        setErrMsg(t("sb.install.failed"));
      }
    } catch (e: any) {
      setStage("failed");
      setErrMsg(String(e));
    }
  };

  const renderProgress = () => {
    if (!progress) return null;
    const phaseLabel =
      progress.phase === "resolving"
        ? t("sb.install.resolving")
        : progress.phase === "downloading"
        ? t("sb.install.downloading")
        : progress.phase === "installing"
        ? t("sb.install.installing")
        : progress.phase === "done"
        ? t("sb.install.done")
        : t("sb.install.failed");
    const pct = progress.percent ?? 0;
    const showBar = progress.phase === "downloading";
    return (
      <div className="install-progress">
        <div className="sub">{phaseLabel}{progress.name ? ` — ${progress.name}` : ""}</div>
        {showBar && (
          <>
            <div className="progress-bar">
              <div className="progress-fill" style={{ width: `${pct}%` }} />
              <div className="progress-text">{pct}%</div>
            </div>
            {progress.total != null && (
              <div className="sub">
                {t("sb.install.downloaded", {
                  mb: fmtMB(progress.downloaded),
                  total: fmtMB(progress.total),
                })}
              </div>
            )}
          </>
        )}
        {progress.phase === "installing" && (
          <div className="progress-bar indeterminate">
            <div className="progress-fill" />
          </div>
        )}
      </div>
    );
  };

  return (
    <div className="modal-overlay">
      <div className="modal">
        <h2>{t("sb.install.confirmTitle")}</h2>
        {stage === "confirm" && (
          <>
            <div className="sub" style={{ marginBottom: 8 }}>
              {t("sb.install.confirmBody")}
            </div>
            <div className="sub" style={{ marginBottom: 8, opacity: 0.8 }}>
              {source === "bundled" ? t("sb.install.bundled") : t("sb.install.remote")}
              {source === "download" && (
                <div style={{ marginTop: 2, fontSize: 10 }}>{t("sb.install.mirrorHint")}</div>
              )}
            </div>
            <div className="buttons">
              <button className="ghost" onClick={onClose}>
                {t("sb.install.no")}
              </button>
              <button className="primary" onClick={start}>
                {t("sb.install.yes")}
              </button>
            </div>
          </>
        )}
        {stage === "running" && renderProgress()}
        {stage === "done" && (
          <>
            <div className="sub" style={{ marginBottom: 8, color: "var(--ok)" }}>
              {t("sb.install.done")}
            </div>
            <div className="sub" style={{ marginBottom: 8, opacity: 0.8 }}>
              {t("sb.install.restartNormally")}
            </div>
            <div className="buttons">
              <button className="primary" onClick={onClose}>
                {t("common.close")}
              </button>
            </div>
          </>
        )}
        {stage === "failed" && (
          <>
            <div className="sub" style={{ marginBottom: 8, color: "var(--danger)" }}>
              {errMsg || t("sb.install.failed")}
            </div>
            <div className="buttons">
              <button className="ghost" onClick={onClose}>
                {t("common.close")}
              </button>
              <button onClick={start}>{t("sb.install.retry")}</button>
            </div>
          </>
        )}
      </div>
    </div>
  );
}
