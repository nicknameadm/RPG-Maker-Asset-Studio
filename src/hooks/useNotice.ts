import { useCallback, useState } from 'react';

export type NoticeTone = 'info' | 'error';

export interface NoticeMessage {
  message: string;
  tone: NoticeTone;
}

export function useNotice() {
  const [notice, setNotice] = useState<NoticeMessage | null>(null);

  const notify = useCallback((message: string, tone: NoticeTone = 'error') => {
    setNotice({ message, tone });
  }, []);

  const clear = useCallback(() => setNotice(null), []);

  return { notice, notify, clear };
}
