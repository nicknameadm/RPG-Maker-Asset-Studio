import { createEffect, createSignal } from 'solid-js';

export type NoticeTone = 'info' | 'error';

export interface NoticeMessage {
  message: string;
  tone: NoticeTone;
}

const INFO_DISMISS_MS = 4200;

export function useNotice() {
  const [notice, setNotice] = createSignal<NoticeMessage | null>(null);

  const notify = (message: string, tone: NoticeTone = 'error') => {
    setNotice({ message, tone });
  };

  const clear = () => setNotice(null);

  // Informational toasts (e.g. "key detected") dismiss themselves; errors stay until closed or replaced.
  createEffect(
    () => {
      const current = notice();
      return current && current.tone === 'info' ? current : null;
    },
    (current) => {
      if (!current) return;
      const timer = window.setTimeout(() => {
        setNotice((prev) => (prev === current ? null : prev));
      }, INFO_DISMISS_MS);
      return () => window.clearTimeout(timer);
    },
  );

  return { notice, notify, clear };
}
