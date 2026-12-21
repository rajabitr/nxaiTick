// Keyboard shortcuts of the chrome. The chart itself already takes Delete, Escape and
// Cmd/Ctrl+Z while it has the focus; these work from anywhere in the terminal and add the tool
// keys and Ctrl+Y.

import type { Session } from './session.js';
import { TOOL_KEYS } from './tools.js';

const typing = (el: Element | undefined): boolean =>
  !!el && (el.tagName === 'INPUT' || el.tagName === 'TEXTAREA' || el.tagName === 'SELECT' || (el as HTMLElement).isContentEditable);

/**
 * Alt+T trend line, Alt+H horizontal line, Alt+J horizontal ray, Alt+V vertical line, Alt+C cross
 * line, Alt+F Fibonacci retracement, Alt+R rectangle, Alt+P pitchfork, Alt+N text, Alt+M measure;
 * Escape disarms the tool; Delete or Backspace removes the selected drawing; Cmd/Ctrl+Z undoes,
 * Cmd/Ctrl+Y and Cmd/Ctrl+Shift+Z redo. Keys typed in a field are left alone.
 *
 * Listens on `scope`; with `document` as well, keys pressed while nothing has the focus count.
 * Returns a function that removes the listeners.
 */
export function installShortcuts(scope: HTMLElement, session: Session, options: { document?: boolean } = {}): () => void {
  const onKey = (event: KeyboardEvent) => {
    if (event.defaultPrevented) return;
    const origin = (event.composedPath?.()[0] ?? event.target) as Element | undefined;
    if (typing(origin)) return;
    const command = event.ctrlKey || event.metaKey;
    const tool = TOOL_KEYS[event.code];
    if (event.altKey && !command && !event.shiftKey && tool) session.setTool(tool);
    else if (command && !event.altKey && event.code === 'KeyZ') event.shiftKey ? session.redo() : session.undo();
    else if (command && !event.altKey && event.code === 'KeyY') session.redo();
    else if (event.key === 'Escape' && !command) {
      if (session.state().tool === 'cursor') return;
      session.setTool('cursor');
    } else if ((event.key === 'Delete' || event.key === 'Backspace') && !command) {
      if (!session.removeSelected()) return;
    } else return;
    event.preventDefault();
  };
  // Keys with the focus on the page itself (nothing focused) reach the document only.
  const onDocument = (event: KeyboardEvent) => {
    if (event.target === document.body || event.target === document.documentElement) onKey(event);
  };
  scope.addEventListener('keydown', onKey);
  if (options.document) document.addEventListener('keydown', onDocument);
  return () => {
    scope.removeEventListener('keydown', onKey);
    document.removeEventListener('keydown', onDocument);
  };
}
