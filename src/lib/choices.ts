const NEXT_KEYS = new Set(['ArrowRight', 'ArrowDown']);
const PREV_KEYS = new Set(['ArrowLeft', 'ArrowUp']);

/** 键盘事件的最小结构；Solid 的 onKeyDown 处理器参数可直接传入。 */
export interface ChoiceKeyEvent {
  key: string;
  currentTarget: HTMLElement;
  preventDefault: () => void;
}

/**
 * Roving-focus keyboard support for role="tablist" / role="radiogroup" button groups.
 * Arrow keys move focus and activate the newly focused option, matching native
 * radio behavior. Attach to the group container's onKeyDown.
 */
export function handleChoiceKeyDown(event: ChoiceKeyEvent) {
  if (
    !NEXT_KEYS.has(event.key) &&
    !PREV_KEYS.has(event.key) &&
    event.key !== 'Home' &&
    event.key !== 'End'
  )
    return;

  const buttons = Array.from(
    event.currentTarget.querySelectorAll<HTMLButtonElement>(
      '[role="tab"]:not(:disabled), [role="radio"]:not(:disabled)'
    )
  );
  if (buttons.length === 0) return;

  const current = buttons.indexOf(document.activeElement as HTMLButtonElement);
  if (current < 0) return;

  event.preventDefault();
  let next = current;
  if (event.key === 'Home') next = 0;
  else if (event.key === 'End') next = buttons.length - 1;
  else if (NEXT_KEYS.has(event.key)) next = (current + 1) % buttons.length;
  else next = (current - 1 + buttons.length) % buttons.length;

  const target = buttons[next];
  target.focus();
  const selected =
    target.getAttribute('aria-selected') === 'true' ||
    target.getAttribute('aria-checked') === 'true';
  if (!selected) target.click();
}
