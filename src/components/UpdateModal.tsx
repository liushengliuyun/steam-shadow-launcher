import { useEffect, useState } from "react";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import {
  api,
  UPDATE_PROGRESS_EVENT,
  type UpdateInfo,
  type UpdateProgress,
} from "../api/tauri";
import { useI18n } from "../i18n";
import { Spinner } from "./Spinner";
import { ErrorBox } from "./ErrorBox";

interface Props {
  info: UpdateInfo;
  onDismiss(): void;
}

const fmtMB = (bytes: number) => (bytes / (1024 * 1024)).toFixed(1);

/// Update prompt. Shows the latest version + release notes and offers an
/// in-place "update now" button. The install flow is:
///
///   1. The backend downloads the new portable exe next to the current one,
///      streaming `update:progress` events ({received, total} bytes).
///   2. The staged download is verified against the release's SHA256SUMS.txt
///      hash when one was found; on mismatch the swap is aborted.
///   3. The live exe is renamed to `*.old` and the fresh build promoted.
///   4. A detached .cmd waits for our PID to die, cleans `*.old`, and
///      relaunches the new build.
///
/// Once the user clicks "Update now" we show progress while Rust does the
/// heavy lifting. Our process is terminated ~300 ms after step 3 finishes.
export function UpdateModal({ info, onDismiss }: Props) {
  const { t } = useI18n();
  const [busy, setBusy] = useState(false);
  const [phase, setPhase] = useState<"prompt" | "installing" | "restarting">(
    "prompt",
  );
  const [error, setError] = useState<string | null>(null);
  const [progress, setProgress] = useState<UpdateProgress | null>(null);

  // Progress events only flow while the backend is inside apply_update, so
  // the listener is scoped to the installing phase: an error that drops us
  // back to the prompt (or unmount) also unsubscribes. The `disposed` flag
  // closes the race where unmount fires before listen() resolves.
  useEffect(() => {
    if (phase !== "installing") return;
    let un: UnlistenFn | null = null;
    let disposed = false;
    listen<UpdateProgress>(UPDATE_PROGRESS_EVENT, (e) =>
      setProgress(e.payload),
    ).then((fn) => {
      if (disposed) fn();
      else un = fn;
    });
    return () => {
      disposed = true;
      if (un) un();
    };
  }, [phase]);

  // Swallow backdrop / Esc closes while busy — we don't want the user to
  // click away while the exe is mid-rename.
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape" && !busy) onDismiss();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [busy, onDismiss]);

  const doUpdate = async () => {
    if (!info.download_url) {
      setError(t("update.noAsset"));
      return;
    }
    setBusy(true);
    setError(null);
    setProgress(null);
    setPhase("installing");
    try {
      await api.applyUpdate(info.download_url, info.sha256 ?? null);
      // If we're still alive past apply_update, Rust spawned the relaunch
      // script and is about to exit. Flip to a "restarting" screen so the
      // last thing the user sees isn't a frozen modal.
      setPhase("restarting");
    } catch (e: any) {
      setError(String(e));
      setPhase("prompt");
      setBusy(false);
    }
  };

  const total = progress?.total ?? null;
  const received = progress?.received ?? 0;
  const percent =
    total !== null && total > 0
      ? Math.min(100, Math.round((received / total) * 100))
      : null;
  const downloadDone = total !== null && received >= total;
  const statusLabel = !progress || percent === null
    ? t("update.downloading")
    : downloadDone
    ? t("update.verifying")
    : t("update.progress", { percent });
  const mbText =
    total !== null
      ? `${fmtMB(received)} / ${fmtMB(total)} MB`
      : `${fmtMB(received)} MB`;

  return (
    <div
      className="modal-backdrop"
      onClick={() => !busy && onDismiss()}
    >
      <div
        className="modal"
        onClick={(e) => e.stopPropagation()}
        style={{ minWidth: 480, maxWidth: 560 }}
      >
        <div className="modal-title">
          ⬆ {t("update.title", { version: info.latest })}
        </div>
        <div className="modal-body">
          {phase === "prompt" && (
            <>
              <div className="hint" style={{ marginBottom: 8 }}>
                {t("update.summary", {
                  current: info.current,
                  latest: info.latest,
                })}
              </div>
              {info.notes && (
                <div
                  style={{
                    fontFamily: "var(--mono)",
                    fontSize: 11,
                    lineHeight: 1.55,
                    color: "var(--fg-dim)",
                    background: "var(--bg-elev)",
                    border: "1px solid var(--border)",
                    padding: 10,
                    maxHeight: 220,
                    overflow: "auto",
                    whiteSpace: "pre-wrap",
                    marginTop: 4,
                  }}
                >
                  {info.notes}
                </div>
              )}
              {!info.download_url && (
                <div className="auth-warn" style={{ marginTop: 12 }}>
                  ⚠ {t("update.noAsset")}
                </div>
              )}
              {error && <ErrorBox message={error} />}
              <div className="modal-actions">
                <button
                  className="xs"
                  onClick={() => api.openUrl(info.release_url)}
                >
                  ↗ {t("update.viewOnGithub")}
                </button>
                <button className="xs ghost" onClick={onDismiss}>
                  {t("update.later")}
                </button>
                <button
                  className="primary"
                  disabled={!info.download_url}
                  onClick={doUpdate}
                >
                  {t("update.install")}
                </button>
              </div>
            </>
          )}

          {phase === "installing" && (
            <div className="auth-loading">
              <Spinner size="md" />
              <div>{statusLabel}</div>
              {progress && (
                <div className="hint">{mbText}</div>
              )}
              {percent !== null && (
                <div
                  style={{
                    width: "100%",
                    maxWidth: 320,
                    height: 3,
                    background: "var(--bg-elev)",
                    border: "1px solid var(--border)",
                    overflow: "hidden",
                  }}
                >
                  <div
                    style={{
                      height: "100%",
                      width: `${percent}%`,
                      background: "var(--accent)",
                    }}
                  />
                </div>
              )}
              <div className="hint">{info.asset_name}</div>
            </div>
          )}

          {phase === "restarting" && (
            <div className="auth-loading">
              <Spinner size="md" />
              <div>{t("update.restarting")}</div>
            </div>
          )}
        </div>
      </div>
    </div>
  );
}
