//! Prints every tool of the core as one JSON array on standard output: `[number, name, screen]`,
//! the cursor tools first, then the drawing tools, ordered by number. The web host's table of
//! tools (`TOOLS`, `SCREEN_TOOLS` in `packages/tick/src/drawing-protocol.ts`) is generated from
//! it (see `tools/tool-table.mjs`).

use nxt_drawings::tools::{all, CURSOR_TOOLS};

fn main() {
    let mut rows: Vec<(u32, String, bool)> = CURSOR_TOOLS
        .iter()
        .map(|(id, name)| (*id, name.to_string(), false))
        .collect();
    rows.extend(all().map(|tool| (tool.id, tool.name.to_string(), tool.screen)));
    rows.sort_by_key(|row| row.0);
    let items: Vec<String> = rows
        .iter()
        .map(|(id, name, screen)| format!("[{id},{name:?},{screen}]"))
        .collect();
    println!("[{}]", items.join(",\n"));
}
