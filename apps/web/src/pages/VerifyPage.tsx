import { motion, useReducedMotion } from "motion/react";
import { useState } from "react";
import { research } from "../audit/api";
import type { VerifyResult } from "../audit/types";
import { DropZone, Fingerprint, Hash, when } from "../audit/ui";

export function VerifyPage() {
  const still = useReducedMotion();
  const [busy, setBusy] = useState(false);
  const [result, setResult] = useState<VerifyResult>();
  const [error, setError] = useState<string>();

  async function check(f: File) {
    setBusy(true); setError(undefined); setResult(undefined);
    try { setResult(await research.verify(f)); } catch (e) { setError((e as Error).message); } finally { setBusy(false); }
  }

  return (
    <div className="mx-auto max-w-[920px] px-8 pt-12 pb-20">
      <h1 className="display text-[52px]">Verify a document</h1>
      <p className="mt-5 max-w-[64ch] text-[18px] leading-relaxed">
        Drop a research document or a downloaded record.json. Its SHA-256 fingerprint is compared with every registered audit. If a single byte was changed, it will not match.
      </p>
      <div className="mt-8"><DropZone onFile={check} accept="*/*" hint="The file is fingerprinted and compared. Nothing is stored." /></div>
      {busy && <p className="mt-5 text-[15px] text-mute">Comparing fingerprints…</p>}
      {error && <p className="mt-6 border-l-[3px] border-signal bg-wash px-4 py-3 text-[15px]">{error}</p>}
      {result && (
        <motion.div
          initial={still ? false : { opacity: 0, y: 8 }}
          animate={{ opacity: 1, y: 0 }}
          className={`mt-8 border-t-[6px] pt-5 ${result.match ? "border-ink" : "border-signal"}`}
          aria-live="polite"
        >
          <div className="flex items-start gap-5">
            <Fingerprint hash={result.sha256} size={64} />
            <div className="min-w-0 flex-1">
              {result.match && result.project ? (
                <>
                  <p className="display-m text-[30px]">Registered and unchanged</p>
                  <p className="mt-2 text-[16px] leading-relaxed">
                    This exact {result.kind === "record" ? "audit record" : "document"} was audited on {when(result.project.created_at)}.
                    Bitcoin timestamp: {result.project.anchor.status === "pending" ? "submitted, waiting for a block" : result.project.anchor.status}.
                  </p>
                  <a href={`#/project/${result.project.id}`} className="mt-3 inline-block text-[16px] font-semibold underline decoration-[1.5px] underline-offset-4 hover:text-signal">{result.project.title}</a>
                </>
              ) : (
                <>
                  <p className="display-m text-[30px] text-signal">No registered audit matches</p>
                  <p className="mt-2 text-[16px] leading-relaxed">Either this file was never audited here, or it was changed after its audit.</p>
                </>
              )}
              <div className="mt-4 border-t border-line pt-3"><Hash label={`SHA-256 of ${result.filename}`} value={result.sha256} /></div>
            </div>
          </div>
        </motion.div>
      )}
    </div>
  );
}
