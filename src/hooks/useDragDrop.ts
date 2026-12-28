import { createSignal, onSettled, type Accessor } from 'solid-js';
import { getCurrentWebview } from '@tauri-apps/api/webview';

export function useDragDrop(onDrop: (paths: string[]) => void): Accessor<boolean> {
  const [dragging, setDragging] = createSignal(false);

  // 拖放监听只在挂载/卸载时各注册/清理一次；onDrop 直接从当前渲染作用域读取最新设置，无需重新订阅。
  onSettled(() => {
    let disposed = false;
    let unlisten: (() => void) | undefined;

    void getCurrentWebview()
      .onDragDropEvent((event) => {
        const payload = event.payload;
        if (payload.type === 'enter' || payload.type === 'over') {
          setDragging(true);
        } else if (payload.type === 'drop') {
          setDragging(false);
          if (payload.paths.length > 0) onDrop(payload.paths);
        } else if (payload.type === 'leave') {
          setDragging(false);
        }
      })
      .then((stop) => {
        if (disposed) stop();
        else unlisten = stop;
      })
      .catch(() => undefined);

    return () => {
      disposed = true;
      unlisten?.();
    };
  });

  return dragging;
}
