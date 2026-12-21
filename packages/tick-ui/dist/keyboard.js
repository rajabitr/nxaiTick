import { TOOL_KEYS } from './tools.js';
const typing = (el) => !!el && (el.tagName === 'INPUT' || el.tagName === 'TEXTAREA' || el.tagName === 'SELECT' || el.isContentEditable);
export function installShortcuts(scope, session, options = {}) {
    const onKey = (event) => {
        if (event.defaultPrevented)
            return;
        const origin = (event.composedPath?.()[0] ?? event.target);
        if (typing(origin))
            return;
        const command = event.ctrlKey || event.metaKey;
        const tool = TOOL_KEYS[event.code];
        if (event.altKey && !command && !event.shiftKey && tool)
            session.setTool(tool);
        else if (command && !event.altKey && event.code === 'KeyZ')
            event.shiftKey ? session.redo() : session.undo();
        else if (command && !event.altKey && event.code === 'KeyY')
            session.redo();
        else if (event.key === 'Escape' && !command) {
            if (session.state().tool === 'cursor')
                return;
            session.setTool('cursor');
        }
        else if ((event.key === 'Delete' || event.key === 'Backspace') && !command) {
            if (!session.removeSelected())
                return;
        }
        else
            return;
        event.preventDefault();
    };
    const onDocument = (event) => {
        if (event.target === document.body || event.target === document.documentElement)
            onKey(event);
    };
    scope.addEventListener('keydown', onKey);
    if (options.document)
        document.addEventListener('keydown', onDocument);
    return () => {
        scope.removeEventListener('keydown', onKey);
        document.removeEventListener('keydown', onDocument);
    };
}
