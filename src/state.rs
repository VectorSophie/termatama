use super::sys::ffi::{BoolT, Interrupt, U12T, U13T, U32T, U4T, U5T, U8T};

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

/// Emulator state as stored in `termatama.state`. See `Snapshot::to_bytes`
/// for the on-disk layout.
#[derive(Debug, Clone)]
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

#[derive(Debug, Clone, Copy)]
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
    ///
    /// The layout is the one bincode 1.x's default (legacy) configuration
    /// produced for this struct, which every existing save file uses: fields
    /// in declaration order, integers little-endian at their natural width,
    /// and each `Vec` prefixed by its element count as a little-endian `u64`.
    /// It is written by hand so the format does not depend on an external
    /// serialization crate; `tests/save_compat.rs` pins it against files
    /// produced by bincode 1.3.3.
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(64 + 4 * self.interrupts.len() + self.memory.len());
        out.extend_from_slice(&self.pc.to_le_bytes());
        out.extend_from_slice(&self.x.to_le_bytes());
        out.extend_from_slice(&self.y.to_le_bytes());
        out.extend_from_slice(&[self.a, self.b, self.np, self.sp, self.flags]);
        for v in [
            self.tick_counter,
            self.clk_timer_2hz_timestamp,
            self.clk_timer_4hz_timestamp,
            self.clk_timer_8hz_timestamp,
            self.clk_timer_16hz_timestamp,
            self.clk_timer_32hz_timestamp,
            self.clk_timer_64hz_timestamp,
            self.clk_timer_128hz_timestamp,
            self.clk_timer_256hz_timestamp,
            self.prog_timer_timestamp,
        ] {
            out.extend_from_slice(&v.to_le_bytes());
        }
        out.extend_from_slice(&[self.prog_timer_enabled, self.prog_timer_data, self.prog_timer_rld]);
        out.extend_from_slice(&self.call_depth.to_le_bytes());
        out.extend_from_slice(&(self.interrupts.len() as u64).to_le_bytes());
        for i in &self.interrupts {
            out.extend_from_slice(&[i.factor_flag_reg, i.mask_reg, i.triggered, i.vector]);
        }
        out.push(self.cpu_halted);
        out.extend_from_slice(&(self.memory.len() as u64).to_le_bytes());
        out.extend_from_slice(&self.memory);
        out
    }

    /// Decodes a `termatama.state` save file, including saves from older
    /// versions whose memory buffer is shorter than `MEM_BUFFER_SIZE`.
    /// As with the bincode 1.x reader it replaces, bytes after the encoded
    /// snapshot are ignored.
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, SnapshotDecodeError> {
        let mut r = Reader { bytes };
        let pc = r.u16()?;
        let x = r.u16()?;
        let y = r.u16()?;
        let [a, b, np, sp, flags] = r.array()?;
        let tick_counter = r.u32()?;
        let clk_timer_2hz_timestamp = r.u32()?;
        let clk_timer_4hz_timestamp = r.u32()?;
        let clk_timer_8hz_timestamp = r.u32()?;
        let clk_timer_16hz_timestamp = r.u32()?;
        let clk_timer_32hz_timestamp = r.u32()?;
        let clk_timer_64hz_timestamp = r.u32()?;
        let clk_timer_128hz_timestamp = r.u32()?;
        let clk_timer_256hz_timestamp = r.u32()?;
        let prog_timer_timestamp = r.u32()?;
        let [prog_timer_enabled, prog_timer_data, prog_timer_rld] = r.array()?;
        let call_depth = r.u32()?;
        let interrupts = r
            .take_vec(4, "interrupts")?
            .chunks_exact(4)
            .map(|c| SnapshotInterrupt {
                factor_flag_reg: c[0],
                mask_reg: c[1],
                triggered: c[2],
                vector: c[3],
            })
            .collect();
        let [cpu_halted] = r.array()?;
        let memory = r.take_vec(1, "memory")?.to_vec();
        Ok(Self {
            pc,
            x,
            y,
            a,
            b,
            np,
            sp,
            flags,
            tick_counter,
            clk_timer_2hz_timestamp,
            clk_timer_4hz_timestamp,
            clk_timer_8hz_timestamp,
            clk_timer_16hz_timestamp,
            clk_timer_32hz_timestamp,
            clk_timer_64hz_timestamp,
            clk_timer_128hz_timestamp,
            clk_timer_256hz_timestamp,
            prog_timer_timestamp,
            prog_timer_enabled,
            prog_timer_data,
            prog_timer_rld,
            call_depth,
            interrupts,
            cpu_halted,
            memory,
        })
    }
}

struct Reader<'a> {
    bytes: &'a [u8],
}

impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8], SnapshotDecodeError> {
        if self.bytes.len() < n {
            return Err(SnapshotDecodeError("unexpected end of file".into()));
        }
        let (head, tail) = self.bytes.split_at(n);
        self.bytes = tail;
        Ok(head)
    }

    fn array<const N: usize>(&mut self) -> Result<[u8; N], SnapshotDecodeError> {
        Ok(self.take(N)?.try_into().expect("take returned N bytes"))
    }

    fn u16(&mut self) -> Result<u16, SnapshotDecodeError> {
        Ok(u16::from_le_bytes(self.array()?))
    }

    fn u32(&mut self) -> Result<u32, SnapshotDecodeError> {
        Ok(u32::from_le_bytes(self.array()?))
    }

    /// Reads a u64 element count followed by `count * elem_size` bytes.
    fn take_vec(&mut self, elem_size: usize, what: &str) -> Result<&'a [u8], SnapshotDecodeError> {
        let count = u64::from_le_bytes(self.array()?);
        let len = usize::try_from(count)
            .ok()
            .and_then(|c| c.checked_mul(elem_size))
            .filter(|&len| len <= self.bytes.len())
            .ok_or_else(|| SnapshotDecodeError(format!("{what} length {count} exceeds file size")))?;
        self.take(len)
    }
}
