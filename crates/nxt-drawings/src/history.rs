//! Undo and redo: a bounded list of drawing operations.

use std::collections::VecDeque;

use crate::model::Drawing;

/// Steps kept for undo.
pub const HISTORY_STEPS: usize = 200;

/// One step: what it changed, enough to do it again or take it back.
// Most steps hold whole drawings: boxing them would only add an allocation.
#[allow(clippy::large_enum_variant)]
#[derive(Debug, Clone, PartialEq)]
pub enum Op {
    Create(Drawing),
    Remove(Drawing),
    Change {
        before: Drawing,
        after: Drawing,
    },
    /// Several operations that are one step: a reorder that swaps two drawings, removing
    /// every drawing, an import.
    Batch(Vec<Op>),
}

impl Op {
    /// The operation that takes this one back.
    pub fn inverse(self) -> Op {
        match self {
            Op::Create(d) => Op::Remove(d),
            Op::Remove(d) => Op::Create(d),
            Op::Change { before, after } => Op::Change {
                before: after,
                after: before,
            },
            Op::Batch(ops) => Op::Batch(ops.into_iter().rev().map(Op::inverse).collect()),
        }
    }
}

#[derive(Debug, Default, Clone)]
pub struct History {
    undo: VecDeque<Op>,
    redo: Vec<Op>,
}

impl History {
    /// Records a step done now. Redo is no longer possible.
    pub fn push(&mut self, op: Op) {
        if matches!(&op, Op::Batch(ops) if ops.is_empty()) {
            return;
        }
        self.redo.clear();
        if self.undo.len() == HISTORY_STEPS {
            self.undo.pop_front();
        }
        self.undo.push_back(op);
    }

    /// The operation that undoes the last step; the step moves to redo.
    pub fn undo(&mut self) -> Option<Op> {
        let op = self.undo.pop_back()?;
        self.redo.push(op.clone());
        Some(op.inverse())
    }

    /// The step undone last, to do again.
    pub fn redo(&mut self) -> Option<Op> {
        let op = self.redo.pop()?;
        self.undo.push_back(op.clone());
        Some(op)
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    pub fn len(&self) -> usize {
        self.undo.len()
    }

    pub fn is_empty(&self) -> bool {
        self.undo.is_empty()
    }
}
