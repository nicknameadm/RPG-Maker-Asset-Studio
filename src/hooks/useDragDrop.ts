import { useEffect, useRef, useState } from 'react';
import { getCurrentWebview } from '@tauri-apps/api/webview';

export function useDragDrop(onDrop: (paths: string[]) => void): boolean {
  const [dragging, setDragging] = useState(false);
  const onDropRef = useRef(onDrop);
  onDropRef.current = onDrop;

  // 拖放监听只注册一次，通过 ref 读取最新的处理设置，避免输入密钥时反复重订阅。
  useEffect(() => {
    let disposed = false;
    let unlisten: (() => void) | undefined;

    void getCurrentWebview().onDragDropEvent((event) => {
      const payload = event.payload;
      if (payload.type === 'enter' || payload.type === 'over') {
        setDragging(true);
      } else if (payload.type === 'drop') {
        setDragging(false);
        if (payload.paths.length > 0) onDropRef.current(payload.paths);
      } else if (payload.type === 'leave') {
        setDragging(false);
      }
    }).then((stop) => {
      if (disposed) stop();
      else unlisten = stop;
    }).catch(() => undefined);

    return () => {
      disposed = true;
      unlisten?.();
    };
  }, []);

  return dragging;
}
