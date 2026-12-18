use super::sys::ffi::{BoolT, Interrupt, U12T, U13T, U32T, U4T, U5T, U8T};
use serde::{Deserialize, Serialize};

/// Size of tamalib's LOW_FOOTPRINT memory buffer with E0C6S48 support enabled
/// (RAM + display 1/2 + I/O, two nibbles per byte). Must match `MEM_BUFFER_SIZE`
/// in `vendor/tamalib/cpu.h`; checked at build time in `src/sys/hal_bridge.c`.
pub const MEM_BUFFER_SIZE: usize = 550;
pub const INT_SLOT_NUM: usize = 6;

/// Error returned when a save file cannot be decoded.
#[derive(Debug)]
pub struct SnapshotDecodeError(String);

impl std::fmt::Display for SnapshotDecodeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "invalid save state: {}", self.0)
    }
}

impl std::error::Error for SnapshotDecodeError {}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct Snapshot {
    pub pc: U13T,
    pub x: U12T,
    pub y: U12T,
    pub a: U4T,
    pub b: U4T,
    pub np: U5T,
    pub sp: U8T,
    pub flags: U4T,
    pub tick_counter: U32T,
    pub clk_timer_2hz_timestamp: U32T,
    pub clk_timer_4hz_timestamp: U32T,
    pub clk_timer_8hz_timestamp: U32T,
    pub clk_timer_16hz_timestamp: U32T,
    pub clk_timer_32hz_timestamp: U32T,
    pub clk_timer_64hz_timestamp: U32T,
    pub clk_timer_128hz_timestamp: U32T,
    pub clk_timer_256hz_timestamp: U32T,
    pub prog_timer_timestamp: U32T,
    pub prog_timer_enabled: BoolT,
    pub prog_timer_data: U8T,
    pub prog_timer_rld: U8T,
    pub call_depth: U32T,
    pub interrupts: Vec<SnapshotInterrupt>,
    pub cpu_halted: BoolT,
    pub memory: Vec<u8>,
}

#[derive(Serialize, Deserialize, Debug, Clone, Copy)]
pub struct SnapshotInterrupt {
    pub factor_flag_reg: U4T,
    pub mask_reg: U4T,
    pub triggered: BoolT,
    pub vector: U8T,
}

impl From<Interrupt> for SnapshotInterrupt {
    fn from(i: Interrupt) -> Self {
        Self {
            factor_flag_reg: i.factor_flag_reg,
            mask_reg: i.mask_reg,
            triggered: i.triggered,
            vector: i.vector,
        }
    }
}

impl From<SnapshotInterrupt> for Interrupt {
    fn from(i: SnapshotInterrupt) -> Self {
        Self {
            factor_flag_reg: i.factor_flag_reg,
            mask_reg: i.mask_reg,
            triggered: i.triggered,
            vector: i.vector,
        }
    }
}

impl Snapshot {
    /// Encodes the snapshot in the `termatama.state` save format.
    pub fn to_bytes(&self) -> Vec<u8> {
        bincode::serialize(self).expect("snapshot serialization cannot fail")
    }

    /// Decodes a `termatama.state` save file, including saves from older
    /// versions whose memory buffer is shorter than `MEM_BUFFER_SIZE`.
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, SnapshotDecodeError> {
        bincode::deserialize(bytes).map_err(|e| SnapshotDecodeError(e.to_string()))
    }
}
