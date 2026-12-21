//! The rules a display list follows as a whole frame: the Layer rule of the specification.

use crate::draw::{draw_op, DrawOp};
use crate::wire::Messages;
use crate::DecodeError;

/// Number of layers in this version of the protocol: `0`, the base, `1`, the drawings, and
/// `2`, the overlay.
pub const LAYER_COUNT: u32 = 3;

/// Why a display list is not a valid frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FrameError {
    /// A message is invalid on its own, as [`decode_display_list`](crate::decode_display_list)
    /// reports it.
    Decode(DecodeError),
    /// A message that is not a `Layer` comes before the first `Layer`.
    OperationBeforeLayer,
    /// A `Layer` names another layer than the next one in order: one that does not exist, one
    /// that was already listed, or one that skips a layer.
    LayerOutOfOrder { expected: u32, found: u32 },
    /// A message follows a `Layer` that keeps its picture, before the next `Layer`.
    OperationAfterKeep { layer: u32 },
    /// The frame ends before every layer was listed. `expected` is the first one missing.
    MissingLayer { expected: u32 },
}

impl From<DecodeError> for FrameError {
    fn from(error: DecodeError) -> Self {
        FrameError::Decode(error)
    }
}

/// Checks the rules of a frame that the decoder of single messages cannot see.
///
/// - A buffer of length 0 is a valid frame: nothing to paint.
/// - Otherwise the first message is a `Layer`, the `Layer` messages name the layers
///   `0..`[`LAYER_COUNT`] once each and in increasing order, and nothing follows a `Layer`
///   that keeps its picture but the next `Layer`.
///
/// Every message is also checked on its own, as
/// [`decode_display_list`](crate::decode_display_list) does. A message with a tag this crate
/// does not know is not an operation for these rules: a host skips it wherever it is.
pub fn check_frame(buf: &[u8]) -> Result<(), FrameError> {
    if buf.is_empty() {
        return Ok(());
    }
    // The layer the next `Layer` message must name.
    let mut expected = 0;
    // Whether the current layer keeps its picture, so that no operation may follow.
    let mut keeps = false;
    for message in Messages::new(buf) {
        let (tag, _flags, payload) = message?;
        match draw_op(tag, payload)? {
            Some(DrawOp::Layer { layer, repaint }) => {
                if layer != expected || layer >= LAYER_COUNT {
                    return Err(FrameError::LayerOutOfOrder {
                        expected,
                        found: layer,
                    });
                }
                expected += 1;
                keeps = !repaint;
            }
            // A tag this crate does not know: skipped, as a host skips it.
            None => {}
            _ if expected == 0 => return Err(FrameError::OperationBeforeLayer),
            _ if keeps => {
                return Err(FrameError::OperationAfterKeep {
                    layer: expected - 1,
                })
            }
            _ => {}
        }
    }
    if expected < LAYER_COUNT {
        return Err(FrameError::MissingLayer { expected });
    }
    Ok(())
}
