const BAR_CSS = 'display:flex;align-items:center;gap:4px;padding:4px 6px;box-sizing:border-box;' +
    'background:var(--nxt-replay-bg,#1e222d);color:var(--nxt-replay-fg,#d1d4dc);' +
    'border:1px solid var(--nxt-replay-border,#363a45);border-radius:var(--nxt-replay-radius,4px);' +
    'font:var(--nxt-replay-font,12px system-ui,sans-serif);outline:none';
const CONTROL_CSS = 'font:inherit;color:inherit;background:transparent;border:1px solid transparent;' +
    'border-radius:var(--nxt-replay-radius,4px);padding:2px 8px;cursor:pointer;min-width:28px';
const utcTime = (time) => new Date(time).toISOString().slice(0, 16).replace('T', ' ');
export function mountReplayBar(container, chart, options = {}) {
    const replay = chart.replay;
    const speeds = options.speeds ?? [0.5, 1, 2, 5, 10, 25, 100];
    const format = options.formatTime ?? utcTime;
    const sub = options.subInterval;
    let range;
    const element = document.createElement('div');
    element.className = 'nxt-replay-bar';
    element.setAttribute('role', 'toolbar');
    element.setAttribute('aria-label', 'Replay');
    element.tabIndex = 0;
    element.style.cssText = BAR_CSS;
    const button = (text, label, action) => {
        const b = document.createElement('button');
        b.type = 'button';
        b.textContent = text;
        b.title = label;
        b.setAttribute('aria-label', label);
        b.style.cssText = CONTROL_CSS;
        b.addEventListener('mousedown', (event) => {
            event.preventDefault();
            element.focus({ preventScroll: true });
        });
        b.addEventListener('click', action);
        element.appendChild(b);
        return b;
    };
    const startOptions = (at) => ({ at, subInterval: subToggle?.checked ? sub : undefined, subBars: options.subBars });
    const pick = button('⌖ Pick', 'Pick the start bar', () => replay.pick(!replay.state.picking));
    const start = button('Start', 'Start at the middle of the visible bars', () => {
        if (range)
            replay.start(startOptions(Math.round((range.from + range.to) / 2)));
        else
            replay.pick();
    });
    const back = button('⏴', 'Step back', () => replay.back());
    const play = button('▶', 'Play', () => toggle());
    const forward = button('⏵', 'Step forward', () => replay.step());
    const speed = document.createElement('select');
    speed.title = 'Speed, bars per second';
    speed.setAttribute('aria-label', 'Speed');
    speed.style.cssText = CONTROL_CSS + ';border-color:var(--nxt-replay-border,#363a45);background:var(--nxt-replay-bg,#1e222d)';
    for (const value of speeds) {
        const option = document.createElement('option');
        option.value = String(value);
        option.textContent = `${value}×`;
        speed.appendChild(option);
    }
    speed.value = String(options.speed ?? (speeds.includes(1) ? 1 : speeds[0]));
    speed.addEventListener('change', () => {
        if (replay.state.mode === 'playing')
            replay.play({ speed: +speed.value });
    });
    element.appendChild(speed);
    let subToggle;
    if (sub !== undefined) {
        const label = document.createElement('label');
        label.style.cssText = 'display:flex;align-items:center;gap:3px;padding:0 4px;cursor:pointer';
        subToggle = document.createElement('input');
        subToggle.type = 'checkbox';
        label.append(subToggle, `sub-bars ${typeof sub === 'string' ? sub : `${sub} ms`}`);
        subToggle.addEventListener('change', () => {
            const { mode, cursor } = replay.state;
            if (mode !== 'off' && cursor !== null)
                replay.start(startOptions(cursor));
        });
        element.appendChild(label);
    }
    const stop = button('■ Exit', 'Leave the replay', () => replay.stop());
    const time = document.createElement('span');
    time.style.cssText = 'padding:0 6px;font-variant-numeric:tabular-nums;opacity:.8;white-space:nowrap';
    element.appendChild(time);
    const toggle = () => {
        const { mode } = replay.state;
        if (mode === 'playing')
            replay.pause();
        else if (mode !== 'off')
            replay.play({ speed: +speed.value });
    };
    const accent = (b, on) => {
        b.setAttribute('aria-pressed', String(on));
        b.style.borderColor = on ? 'var(--nxt-replay-accent,#2962ff)' : 'transparent';
        b.style.color = on ? 'var(--nxt-replay-accent,#2962ff)' : 'inherit';
    };
    const update = (state) => {
        const on = state.mode !== 'off';
        accent(pick, state.picking);
        for (const b of [back, play, forward, stop]) {
            b.disabled = !on;
            b.style.opacity = on ? '1' : '.4';
        }
        play.textContent = state.mode === 'playing' ? '❚❚' : '▶';
        play.title = state.mode === 'playing' ? 'Pause' : 'Play';
        play.setAttribute('aria-label', play.title);
        accent(play, state.mode === 'playing');
        time.textContent = on && state.cursor !== null ? `${format(state.cursor)}${state.mode === 'ended' ? ' · end' : ''}` : '';
        if (subToggle?.checked && on && !state.subBars && state.cursor !== null && state.mode !== 'playing')
            replay.start(startOptions(state.cursor));
    };
    const keys = (event) => {
        if (event.target?.tagName === 'SELECT' || event.altKey || event.ctrlKey || event.metaKey)
            return;
        const n = event.shiftKey ? 10 : 1;
        if (event.key === ' ')
            toggle();
        else if (event.key === 'ArrowRight')
            replay.step(n);
        else if (event.key === 'ArrowLeft')
            replay.back(n);
        else if (event.key === 'Escape') {
            if (replay.state.mode !== 'off')
                replay.stop();
            else
                replay.pick(false);
        }
        else
            return;
        event.preventDefault();
    };
    element.addEventListener('keydown', keys);
    const offs = [
        chart.on('replay', update),
        chart.on('range', (value) => {
            range = value;
        }),
    ];
    update(replay.state);
    container.appendChild(element);
    return {
        element,
        destroy() {
            for (const off of offs)
                off();
            element.removeEventListener('keydown', keys);
            element.remove();
        },
    };
}
