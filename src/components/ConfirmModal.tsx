import * as Dialog from "@radix-ui/react-dialog";
import { AlertTriangle, ShieldCheck, X } from "lucide-react";
import { AnimatePresence, motion } from "motion/react";
import { useTranslation } from "react-i18next";

interface ConfirmModalProps {
  open: boolean;
  title: string;
  body: string;
  danger?: boolean;
  onConfirm: () => void;
  onCancel: () => void;
}

export default function ConfirmModal({
  open,
  title,
  body,
  danger,
  onConfirm,
  onCancel,
}: ConfirmModalProps) {
  const { t } = useTranslation();

  return (
    <Dialog.Root
      open={open}
      onOpenChange={(nextOpen) => {
        if (!nextOpen) onCancel();
      }}
    >
      <AnimatePresence>
        {open && (
          <Dialog.Portal forceMount>
            <Dialog.Overlay asChild>
              <motion.div
                initial={{ opacity: 0 }}
                animate={{ opacity: 1 }}
                exit={{ opacity: 0 }}
                transition={{ duration: 0.18, ease: [0.16, 1, 0.3, 1] }}
                className="fixed inset-0 z-50 bg-black/65 backdrop-blur-sm"
              />
            </Dialog.Overlay>

            <Dialog.Content asChild>
              <div className="fixed inset-0 z-50 flex items-center justify-center p-4 pointer-events-none">
                <motion.div
                  initial={{ opacity: 0, scale: 0.96, y: 6 }}
                  animate={{ opacity: 1, scale: 1, y: 0 }}
                  exit={{ opacity: 0, scale: 0.96, y: 4 }}
                  transition={{ duration: 0.22, ease: [0.16, 1, 0.3, 1] }}
                  className="fluent-acrylic pointer-events-auto relative w-full max-w-md rounded-xl p-6 focus:outline-none"
                >
                  <Dialog.Close asChild>
                    <button
                      type="button"
                      aria-label={t("common.cancel")}
                      className="absolute right-4 top-4 flex h-7 w-7 items-center justify-center rounded-md text-[var(--text-muted)] transition-colors hover:bg-white/[0.08] hover:text-[var(--text-primary)]"
                    >
                      <X className="h-4 w-4" />
                    </button>
                  </Dialog.Close>

                  <div className="flex items-start gap-3.5 pr-6">
                    <div
                      className={`mt-0.5 flex h-9 w-9 shrink-0 items-center justify-center rounded-lg border ${
                        danger
                          ? "border-[var(--danger-border)] bg-[var(--danger-bg)] text-[var(--danger-text)]"
                          : "border-[var(--accent-border)] bg-[var(--accent-subtle)] text-[var(--accent)]"
                      }`}
                    >
                      {danger ? (
                        <AlertTriangle className="h-5 w-5" />
                      ) : (
                        <ShieldCheck className="h-5 w-5" />
                      )}
                    </div>
                    <div className="space-y-1.5">
                      <Dialog.Title className="text-base font-semibold text-[var(--text-primary)]">
                        {title}
                      </Dialog.Title>
                      <Dialog.Description className="text-[13px] leading-relaxed text-[var(--text-secondary)]">
                        {body}
                      </Dialog.Description>
                    </div>
                  </div>

                  <div className="mt-6 flex justify-end gap-2.5">
                    <Dialog.Close asChild>
                      <button
                        type="button"
                        className="fluent-btn-secondary px-4 py-2 text-xs"
                      >
                        {t("common.cancel")}
                      </button>
                    </Dialog.Close>
                    <button
                      type="button"
                      onClick={onConfirm}
                      className={
                        danger
                          ? "fluent-btn-danger px-4 py-2 text-xs"
                          : "fluent-btn-primary px-4 py-2 text-xs"
                      }
                    >
                      {t("common.confirm")}
                    </button>
                  </div>
                </motion.div>
              </div>
            </Dialog.Content>
          </Dialog.Portal>
        )}
      </AnimatePresence>
    </Dialog.Root>
  );
}
