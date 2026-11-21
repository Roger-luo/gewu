import { useEffect, useState } from "react";

import type { Receipt } from "../publication";
import type { WorkbenchBackend } from "./backend";
import { Dialog } from "./Dialog";
import type { FailureReport } from "./protocol";

/**
 * Shows a failed review's report to Gewu exactly as it would be filed, and
 * files it only when the reviewer presses Send.
 */
export function FailureReportDialog({
  backend,
  taskId,
  onClose,
}: {
  backend: WorkbenchBackend;
  taskId: string;
  onClose: () => void;
}) {
  const [report, setReport] = useState<FailureReport | null>(null);
  const [sending, setSending] = useState(false);
  const [receipt, setReceipt] = useState<Receipt | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    let live = true;
    backend
      .failureReport(taskId)
      .then((drafted) => live && setReport(drafted))
      .catch((err: unknown) => live && setError(err instanceof Error ? err.message : String(err)));
    return () => {
      live = false;
    };
  }, [backend, taskId]);

  const send = async () => {
    if (!report) return;
    setSending(true);
    setError(null);
    try {
      setReceipt(await backend.sendFailureReport(taskId, report));
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err));
    }
    setSending(false);
  };

  const sent = receipt && !receipt.failure;

  return (
    <Dialog title="Report this failure to Gewu" onClose={onClose} className="failure-report">
      {report ? (
        <>
          <p className="muted">
            Sending opens a public issue on <code>{report.repository}</code> with your GitHub account. This is
            everything it says.{" "}
            {report.public
              ? "Your repository is public, so it is named and the agent's last steps are included."
              : "Your repository is private, or Gewu could not confirm it is public, so its name, the review's title, and the agent's output are left out."}
          </p>
          <p className="failure-report-title">{report.title}</p>
          <pre className="failure-report-body" tabIndex={0} aria-label="Report">
            {report.body}
          </pre>
        </>
      ) : (
        !error && <p className="muted">Preparing the report…</p>
      )}
      {error && (
        <p className="warning" role="alert">
          {report ? "Not sent: " : ""}
          {error}
        </p>
      )}
      {receipt && (
        <p className={receipt.failure ? "warning" : "muted"} role="status">
          {receipt.failure
            ? `Not sent: ${receipt.failure}`
            : receipt.posted.map((posted) => (
                <span key={posted.url}>
                  {receipt.rehearsed ? "Rehearsed, nothing sent: " : "Sent: "}
                  <a href={posted.url} target="_blank" rel="noreferrer">
                    {posted.label}
                  </a>
                </span>
              ))}
        </p>
      )}
      <div className="dialog-actions">
        <button type="button" className="btn" onClick={onClose}>
          {sent ? "Close" : "Cancel"}
        </button>
        {!sent && (
          <button type="button" className="btn primary" disabled={!report || sending} onClick={() => void send()}>
            {sending ? "Sending…" : "Send report"}
          </button>
        )}
      </div>
    </Dialog>
  );
}
