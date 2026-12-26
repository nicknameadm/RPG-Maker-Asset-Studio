import { useCallback, useEffect, useState } from 'react';

export type NoticeTone = 'info' | 'error';

export interface NoticeMessage {
  message: string;
  tone: NoticeTone;
}

const INFO_DISMISS_MS = 4200;

export function useNotice() {
  const [notice, setNotice] = useState<NoticeMessage | null>(null);

  const notify = useCallback((message: string, tone: NoticeTone = 'error') => {
    setNotice({ message, tone });
  }, []);

  const clear = useCallback(() => setNotice(null), []);

  // Informational toasts (e.g. "key detected") dismiss themselves; errors stay until closed or replaced.
  useEffect(() => {
    if (!notice || notice.tone !== 'info') return;
    const timer = window.setTimeout(() => {
      setNotice((current) => (current === notice ? null : current));
    }, INFO_DISMISS_MS);
    return () => window.clearTimeout(timer);
  }, [notice]);

  return { notice, notify, clear };
}
